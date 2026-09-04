package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net"
	"os"
	"reflect"
	"sync"
	"time"

	"github.com/sandertv/gophertunnel/minecraft"
	"github.com/sandertv/gophertunnel/minecraft/protocol"
	"github.com/sandertv/gophertunnel/minecraft/protocol/packet"
)

// Verdict is the result of round-tripping a captured packet payload through
// gophertunnel's authoritative protocol-2169 codec.
type Verdict string

const (
	// VerdictOK means the payload decoded fully, consumed every byte, and
	// re-encoded to a byte-identical payload.
	VerdictOK Verdict = "OK"
	// VerdictUnknownID means no packet of this ID exists in this direction's
	// pool for protocol 2169. A server sending one is either using a stale
	// packet ID or sending a client-only packet.
	VerdictUnknownID Verdict = "UNKNOWN_ID"
	// VerdictDecodeError means the codec failed or panicked mid-decode. This is
	// a hard wire-format violation: a real client would fail here too.
	VerdictDecodeError Verdict = "DECODE_ERROR"
	// VerdictTrailing means decode succeeded but left unread bytes. The sender
	// wrote more (or differently-shaped) data than the format defines.
	VerdictTrailing Verdict = "TRAILING_BYTES"
	// VerdictReencodeDiff means decode consumed everything but re-encoding
	// produced different bytes. Usually a non-canonical encoding (NBT ordering,
	// padded varints); occasionally a real field-shape bug. Treat as a ranked
	// hint, not proof.
	VerdictReencodeDiff Verdict = "REENCODE_DIFF"
)

// bad reports whether a verdict is a hard wire-format violation.
func (v Verdict) bad() bool {
	return v == VerdictDecodeError || v == VerdictTrailing || v == VerdictUnknownID
}

// Direction of a captured packet.
const (
	dirS2C = "P→C" // server (Geyserite) -> client (this probe)
	dirC2S = "C→P" // client (this probe) -> server (Geyserite)

	traceSchema         = "geyserite.trace-v2"
	traceVersion        = 2
	payloadClass        = "payload-redacted"
	payloadRemoved      = "payload-removed"
	bedrockProtocolName = "Bedrock"
	connectionState     = "Connection"
)

// RedactedData is the only payload representation trace-v2 permits.
type RedactedData struct {
	Kind       string `json:"kind"`
	ByteLength int    `json:"byte_length"`
}

// Record is one metadata-only packet observation with its decode verdict.
type Record struct {
	Schema          string       `json:"schema"`
	Version         int          `json:"v"`
	Seq             int          `json:"seq"`
	TimestampUs     int64        `json:"ts"`
	Dir             string       `json:"dir"`
	Protocol        string       `json:"proto"`
	BedrockProtocol int          `json:"bedrock_protocol"`
	ID              uint32       `json:"id"`
	Name            string       `json:"name"`
	State           string       `json:"state"`
	Size            int          `json:"size"`
	Classification  string       `json:"classification"`
	Data            RedactedData `json:"data"`
	Verdict         Verdict      `json:"verdict"`
	Detail          string       `json:"detail,omitempty"`
}

func (r Record) offsetMs() float64 { return float64(r.TimestampUs) / 1000.0 }

// Recorder captures every packet crossing the connection in both directions,
// decodes it against gophertunnel's protocol-2169 definitions, and validates it
// round-trips cleanly.
//
// Packet bytes exist only for the in-memory round-trip check. Trace-v2 removes
// them, decoded fields, and panic text before stdout or JSONL persistence.
type Recorder struct {
	mu sync.Mutex

	start time.Time
	// remote is the dialled server address. Direction is keyed off it because
	// it is known before the dial starts, whereas the local ephemeral address
	// only exists once Dial returns - and the login exchange being classified
	// happens before that.
	remote string
	seq    int

	out   io.Writer
	jsonl io.WriteCloser

	clientPool packet.Pool
	serverPool packet.Pool

	// shieldID is learned from StartGame's item registry. Item encoding depends
	// on it, so decoding inventory packets before StartGame arrives is
	// approximate; after StartGame it is exact.
	shieldID int32

	records  []Record
	findings []Record
	internal []minecraft.InternalPacket
	err      error
}

// DiagnosticSnapshot is the strictly bounded recorder view that a probe
// diagnostic may persist. It deliberately contains neither packet metadata
// (names, IDs, sizes or timings) nor any decoded value. The milestone bits are
// fixed protocol-state observations from the pinned observer fork.
type DiagnosticSnapshot struct {
	PacketsTotal      int
	PacketsClientToSV int
	PacketsServerToCL int
	InternalTotal     int
	WireViolations    int

	NetworkSettingsSeen    uint8
	ServerHandshakeSeen    uint8
	PlayStatusLoginSeen    uint8
	ResourcePacksInfoSeen  uint8
	ResourcePackStackSeen  uint8
	StartGameSeen          uint8
	ChunkRadiusUpdatedSeen uint8
	LevelChunkSeen         uint8
}

// InternalPacketFunc records only the fork's metadata-only observation of
// packets consumed inside gophertunnel's login/spawn state machine.
func (r *Recorder) InternalPacketFunc(event minecraft.InternalPacket) {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.internal = append(r.internal, event)
}

// NewRecorder builds a Recorder writing human-readable lines to out.
func NewRecorder(out io.Writer, jsonlPath string) (*Recorder, error) {
	r := &Recorder{
		start:      time.Now(),
		out:        out,
		clientPool: packet.NewClientPool(),
		serverPool: packet.NewServerPool(),
	}
	if jsonlPath != "" {
		f, err := os.OpenFile(jsonlPath, os.O_CREATE|os.O_WRONLY|os.O_TRUNC, 0o600)
		if err != nil {
			return nil, errors.New("create safe JSONL trace failed; path redacted")
		}
		r.jsonl = f
	}
	return r, nil
}

// SetRemote records the dialled server address so directions can be resolved
// from the first packet onwards.
func (r *Recorder) SetRemote(addr string) {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.remote = addr
}

// Reset restarts the clock, so offsets are relative to a meaningful moment.
func (r *Recorder) Reset() {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.start = time.Now()
}

func (r *Recorder) Close() error {
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.jsonl != nil {
		if err := r.jsonl.Close(); err != nil && r.err == nil {
			r.err = errors.New("close safe JSONL trace failed; path redacted")
		}
	}
	return r.err
}

// PacketFunc is installed as minecraft.Dialer.PacketFunc. gophertunnel calls it
// for every packet in both directions with the fully decompressed, decrypted
// payload - i.e. exactly the bytes the codec sees.
func (r *Recorder) PacketFunc(header packet.Header, payload []byte, src, dst net.Addr) {
	r.mu.Lock()
	remote := r.remote
	r.mu.Unlock()

	// gophertunnel passes (src=local, dst=remote) for packets it sends and
	// (src=remote, dst=local) for packets it receives.
	dir, pool := dirC2S, r.clientPool
	if src.String() == remote {
		dir, pool = dirS2C, r.serverPool
	}
	r.record(dir, pool, header, payload)
}

func (r *Recorder) record(dir string, pool packet.Pool, header packet.Header, payload []byte) {
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.err != nil {
		return
	}

	r.seq++
	rec := Record{
		Schema:          traceSchema,
		Version:         traceVersion,
		Seq:             r.seq,
		TimestampUs:     time.Since(r.start).Microseconds(),
		Dir:             dir,
		Protocol:        bedrockProtocolName,
		BedrockProtocol: protocol.CurrentProtocol,
		ID:              header.PacketID,
		State:           connectionState,
		Size:            len(payload),
		Classification:  payloadClass,
		Data: RedactedData{
			Kind:       payloadRemoved,
			ByteLength: len(payload),
		},
	}

	pk, verdict, detail := r.roundTrip(pool, header.PacketID, payload)
	rec.Verdict = verdict
	rec.Detail = detail
	if pk != nil {
		rec.Name = reflect.TypeOf(pk).Elem().Name()
		r.learn(pk)
	} else {
		rec.Name = fmt.Sprintf("Unknown(0x%02X)", header.PacketID)
	}

	if err := r.emit(rec); err != nil {
		r.err = err
		return
	}

	r.records = append(r.records, rec)
	if verdict.bad() {
		r.findings = append(r.findings, rec)
	}

}

// emit validates complete output strings before writing either representation.
func (r *Recorder) emit(rec Record) error {
	if err := validateTraceRecord(rec); err != nil {
		return fmt.Errorf("safe trace rejected packet metadata name=%s id=%d", rec.Name, rec.ID)
	}

	marker := "  "
	if rec.Verdict.bad() {
		marker = ">>"
	} else if rec.Verdict == VerdictReencodeDiff {
		marker = " ~"
	}
	var human bytes.Buffer
	fmt.Fprintf(&human, "%s [%9.3fms] %s #%-4d id=0x%02X(%-3d) size=%-7d %-40s %s",
		marker, rec.offsetMs(), rec.Dir, rec.Seq, rec.ID, rec.ID, rec.Size, rec.Name, rec.Verdict)
	if rec.Detail != "" {
		fmt.Fprintf(&human, " | %s", rec.Detail)
	}
	fmt.Fprintln(&human)
	if err := scanForSecrets(human.Bytes()); err != nil {
		return fmt.Errorf("safe text trace rejected packet metadata name=%s id=%d", rec.Name, rec.ID)
	}
	if _, err := r.out.Write(human.Bytes()); err != nil {
		return errors.New("write safe text trace failed; destination redacted")
	}

	if r.jsonl != nil {
		line, err := json.Marshal(rec)
		if err != nil {
			return errors.New("marshal safe JSONL trace failed")
		}
		if err := scanForSecrets(line); err != nil {
			return fmt.Errorf("safe JSONL trace rejected packet metadata name=%s id=%d", rec.Name, rec.ID)
		}
		if _, err := r.jsonl.Write(append(line, '\n')); err != nil {
			return errors.New("write safe JSONL trace failed; path redacted")
		}
	}
	return nil
}

// roundTrip decodes payload with the authoritative protocol-2169 codec, checks
// that every byte was consumed, then re-encodes and compares.
//
// gophertunnel's protocol.Reader signals malformed input by panicking, which is
// why the recover is load-bearing rather than defensive.
func (r *Recorder) roundTrip(pool packet.Pool, id uint32, payload []byte) (pk packet.Packet, verdict Verdict, detail string) {
	factory, ok := pool[id]
	if !ok {
		return nil, VerdictUnknownID, "no packet with this ID is valid in this direction at protocol 2169"
	}
	pk = factory()

	// Must be a bytes.Buffer, not a bytes.Reader: gophertunnel's own Conn
	// decodes from a bytes.Buffer, and the two differ on zero-length reads at
	// end-of-input. bytes.Reader returns io.EOF there, so a trailing empty
	// string (very common - FilteredMessage, and many optional fields) would be
	// reported as a decode failure that a real client never sees.
	br := bytes.NewBuffer(payload)
	func() {
		defer func() {
			if recover() != nil {
				consumed := len(payload) - br.Len()
				verdict = VerdictDecodeError
				detail = fmt.Sprintf("decode failed after %d/%d bytes", consumed, len(payload))
			}
		}()
		pk.Marshal(protocol.NewReader(br, r.shieldID, false))
	}()
	if verdict == VerdictDecodeError {
		return pk, verdict, detail
	}

	if br.Len() != 0 {
		return pk, VerdictTrailing, fmt.Sprintf("%d of %d bytes left unread after decode", br.Len(), len(payload))
	}

	var buf bytes.Buffer
	var reencodeErr string
	func() {
		defer func() {
			if recover() != nil {
				reencodeErr = "re-encode failed"
			}
		}()
		pk.Marshal(protocol.NewWriter(&buf, r.shieldID))
	}()
	if reencodeErr != "" {
		return pk, VerdictReencodeDiff, reencodeErr
	}
	if !bytes.Equal(buf.Bytes(), payload) {
		return pk, VerdictReencodeDiff, fmt.Sprintf("re-encoded %d bytes vs %d received first diff at offset %d",
			buf.Len(), len(payload), firstDiff(buf.Bytes(), payload))
	}
	return pk, VerdictOK, ""
}

// learn picks up state that later decodes depend on. Item encoding needs the
// shield's runtime ID, which the server announces in ItemRegistry.
func (r *Recorder) learn(pk packet.Packet) {
	reg, ok := pk.(*packet.ItemRegistry)
	if !ok {
		return
	}
	for _, item := range reg.Items {
		if item.Name == "minecraft:shield" {
			r.shieldID = int32(item.RuntimeID)
		}
	}
}

// Summary prints the verdict roll-up that makes a failing run diagnosable at a
// glance: which packets were malformed, and what the last exchange looked like.
func (r *Recorder) Summary(tailN int) {
	r.mu.Lock()
	defer r.mu.Unlock()

	w := r.out
	fmt.Fprintf(w, "\n================ PACKET SUMMARY ================\n")
	fmt.Fprintf(w, "total packets: %d over %.3fms\n", len(r.records), lastOffset(r.records))

	counts := map[Verdict]int{}
	for _, rec := range r.records {
		counts[rec.Verdict]++
	}
	for _, v := range []Verdict{VerdictOK, VerdictReencodeDiff, VerdictTrailing, VerdictDecodeError, VerdictUnknownID} {
		if counts[v] > 0 {
			fmt.Fprintf(w, "  %-14s %d\n", v, counts[v])
		}
	}

	fmt.Fprintf(w, "\n---- WIRE-FORMAT VIOLATIONS (%d) ----\n", len(r.findings))
	if len(r.findings) == 0 {
		fmt.Fprintf(w, "none: every packet decoded cleanly against protocol 2169.\n")
		fmt.Fprintf(w, "If the client still disconnects, the fault is semantic (bad values in\n")
		fmt.Fprintf(w, "well-formed packets) or ordering, not wire format.\n")
	}
	for _, rec := range r.findings {
		fmt.Fprintf(w, "[%9.3fms] %s #%d id=0x%02X %s size=%d\n    %s: %s\n",
			rec.offsetMs(), rec.Dir, rec.Seq, rec.ID, rec.Name, rec.Size, rec.Verdict, rec.Detail)
	}

	if tailN > 0 && len(r.records) > 0 {
		fmt.Fprintf(w, "\n---- LAST %d PACKETS BEFORE END OF CAPTURE ----\n", tailN)
		start := max(0, len(r.records)-tailN)
		for _, rec := range r.records[start:] {
			fmt.Fprintf(w, "[%9.3fms] %s #%-4d id=0x%02X %-40s size=%-7d %s\n",
				rec.offsetMs(), rec.Dir, rec.Seq, rec.ID, rec.Name, rec.Size, rec.Verdict)
		}
	}
	fmt.Fprintf(w, "================================================\n")
}

// Findings exposes hard wire-format violations for the exit code.
func (r *Recorder) Findings() []Record {
	r.mu.Lock()
	defer r.mu.Unlock()
	return append([]Record(nil), r.findings...)
}

// DiagnosticSnapshot returns only fixed counters and allowlisted 0/1
// milestones. The concrete packet names below are constants owned by this
// probe; names observed from the wire are never serialised into diagnostics.
func (r *Recorder) DiagnosticSnapshot() DiagnosticSnapshot {
	r.mu.Lock()
	defer r.mu.Unlock()

	snapshot := DiagnosticSnapshot{
		PacketsTotal:   len(r.records),
		InternalTotal:  len(r.internal),
		WireViolations: len(r.findings),
	}
	for _, record := range r.records {
		switch record.Dir {
		case dirC2S:
			snapshot.PacketsClientToSV++
		case dirS2C:
			snapshot.PacketsServerToCL++
		}
	}
	for _, event := range r.internal {
		switch event.Name {
		case "NetworkSettings":
			snapshot.NetworkSettingsSeen = 1
		case "ServerToClientHandshake":
			snapshot.ServerHandshakeSeen = 1
		case "PlayStatus":
			// Do not inspect the status value: it is deliberately unavailable to
			// this contract. A completed DialContext is the separate fixed signal
			// that the pinned client reached its initial spawn transition.
			snapshot.PlayStatusLoginSeen = 1
		case "ResourcePacksInfo":
			snapshot.ResourcePacksInfoSeen = 1
		case "ResourcePackStack":
			snapshot.ResourcePackStackSeen = 1
		case "StartGame":
			snapshot.StartGameSeen = 1
		case "ChunkRadiusUpdated":
			snapshot.ChunkRadiusUpdatedSeen = 1
		case "LevelChunk":
			snapshot.LevelChunkSeen = 1
		}
	}
	return snapshot
}

// Count returns the number of recorded packets with the supplied direction and
// protocol packet name.  It exposes only bounded protocol metadata, never a
// decoded field or payload, so scenarios can assert their spawn contract
// without weakening trace-v2's redaction boundary.
func (r *Recorder) Count(direction, name string) int {
	r.mu.Lock()
	defer r.mu.Unlock()
	n := 0
	for _, record := range r.records {
		if record.Dir == direction && record.Name == name {
			n++
		}
	}
	return n
}

// InternalCount is limited to concrete packet names emitted by the pinned
// gophertunnel observer fork. No payload, address, identity or error text is
// retained.
func (r *Recorder) InternalCount(name string) int {
	r.mu.Lock()
	defer r.mu.Unlock()
	n := 0
	for _, event := range r.internal {
		if event.Name == name {
			n++
		}
	}
	return n
}

// InternalPackets returns a copy of the metadata-only packet sequence from
// the pinned observer fork. The packet values themselves, their payloads and
// decoded fields never leave gophertunnel.
func (r *Recorder) InternalPackets() []minecraft.InternalPacket {
	r.mu.Lock()
	defer r.mu.Unlock()
	return append([]minecraft.InternalPacket(nil), r.internal...)
}

// Err returns a persistence-policy or writer error without exposing captured data.
func (r *Recorder) Err() error {
	r.mu.Lock()
	defer r.mu.Unlock()
	return r.err
}

func lastOffset(recs []Record) float64 {
	if len(recs) == 0 {
		return 0
	}
	return recs[len(recs)-1].offsetMs()
}

func firstDiff(a, b []byte) int {
	n := min(len(a), len(b))
	for i := 0; i < n; i++ {
		if a[i] != b[i] {
			return i
		}
	}
	return n
}
