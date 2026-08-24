package main

import (
	"bytes"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"os"
	"reflect"
	"strings"
	"sync"
	"time"

	"github.com/sandertv/gophertunnel/minecraft/protocol"
	"github.com/sandertv/gophertunnel/minecraft/protocol/packet"
)

// Verdict is the result of round-tripping a captured packet payload through
// gophertunnel's authoritative protocol-2168 codec.
type Verdict string

const (
	// VerdictOK means the payload decoded fully, consumed every byte, and
	// re-encoded to a byte-identical payload.
	VerdictOK Verdict = "OK"
	// VerdictUnknownID means no packet of this ID exists in this direction's
	// pool for protocol 2168. A server sending one is either using a stale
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
	dirS2C = "S2C" // server (Geyserite) -> client (this probe)
	dirC2S = "C2S" // client (this probe) -> server (Geyserite)
)

// Record is one captured packet with its decode verdict.
type Record struct {
	Seq      int     `json:"seq"`
	OffsetMs float64 `json:"offset_ms"`
	Dir      string  `json:"dir"`
	ID       uint32  `json:"id"`
	Name     string  `json:"name"`
	Len      int     `json:"len"`
	Verdict  Verdict `json:"verdict"`
	Detail   string  `json:"detail,omitempty"`
	Fields   string  `json:"fields,omitempty"`
	HexHead  string  `json:"hex_head,omitempty"`
}

// Recorder captures every packet crossing the connection in both directions,
// decodes it against gophertunnel's protocol-2168 definitions, and validates it
// round-trips cleanly.
//
// This is the ground-truth instrument: a packet Geyserite emits that a real
// Bedrock client cannot parse shows up here as a non-OK verdict at an exact
// millisecond offset, with the offending bytes attached.
type Recorder struct {
	mu sync.Mutex

	start time.Time
	// remote is the dialled server address. Direction is keyed off it because
	// it is known before the dial starts, whereas the local ephemeral address
	// only exists once Dial returns - and the login exchange being classified
	// happens before that.
	remote    string
	seq       int
	maxFields int
	hexBytes  int
	verbose   bool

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
}

// NewRecorder builds a Recorder writing human-readable lines to out.
func NewRecorder(out io.Writer, jsonlPath string, maxFields, hexBytes int, verbose bool) (*Recorder, error) {
	r := &Recorder{
		start:      time.Now(),
		out:        out,
		maxFields:  maxFields,
		hexBytes:   hexBytes,
		verbose:    verbose,
		clientPool: packet.NewClientPool(),
		serverPool: packet.NewServerPool(),
	}
	if jsonlPath != "" {
		f, err := os.Create(jsonlPath)
		if err != nil {
			return nil, fmt.Errorf("create jsonl log: %w", err)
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

func (r *Recorder) Close() {
	if r.jsonl != nil {
		_ = r.jsonl.Close()
	}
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

	r.seq++
	rec := Record{
		Seq:      r.seq,
		OffsetMs: float64(time.Since(r.start).Microseconds()) / 1000.0,
		Dir:      dir,
		ID:       header.PacketID,
		Len:      len(payload),
	}

	pk, verdict, detail := r.roundTrip(pool, header.PacketID, payload)
	rec.Verdict = verdict
	rec.Detail = detail
	if pk != nil {
		rec.Name = reflect.TypeOf(pk).Elem().Name()
		r.learn(pk)
		rec.Fields = truncate(fmt.Sprintf("%+v", pk), r.maxFields)
	} else {
		rec.Name = fmt.Sprintf("Unknown(0x%02X)", header.PacketID)
	}
	if verdict.bad() || r.verbose {
		n := min(len(payload), r.hexBytes)
		rec.HexHead = hex.EncodeToString(payload[:n])
	}

	r.records = append(r.records, rec)
	if verdict.bad() {
		r.findings = append(r.findings, rec)
	}

	r.emit(rec)
}

// emit writes one greppable line per packet, plus detail for findings.
func (r *Recorder) emit(rec Record) {
	marker := "  "
	if rec.Verdict.bad() {
		marker = ">>"
	} else if rec.Verdict == VerdictReencodeDiff {
		marker = " ~"
	}
	fmt.Fprintf(r.out, "%s [%9.3fms] %s #%-4d id=0x%02X(%-3d) len=%-7d %-40s %s",
		marker, rec.OffsetMs, rec.Dir, rec.Seq, rec.ID, rec.ID, rec.Len, rec.Name, rec.Verdict)
	if rec.Detail != "" {
		fmt.Fprintf(r.out, " | %s", rec.Detail)
	}
	fmt.Fprintln(r.out)
	if rec.Fields != "" && (r.verbose || rec.Verdict.bad()) {
		fmt.Fprintf(r.out, "        fields: %s\n", rec.Fields)
	}
	if rec.HexHead != "" {
		fmt.Fprintf(r.out, "        bytes : %s\n", rec.HexHead)
	}

	if r.jsonl != nil {
		if b, err := json.Marshal(rec); err == nil {
			_, _ = r.jsonl.Write(append(b, '\n'))
		}
	}
}

// roundTrip decodes payload with the authoritative protocol-2168 codec, checks
// that every byte was consumed, then re-encodes and compares.
//
// gophertunnel's protocol.Reader signals malformed input by panicking, which is
// why the recover is load-bearing rather than defensive.
func (r *Recorder) roundTrip(pool packet.Pool, id uint32, payload []byte) (pk packet.Packet, verdict Verdict, detail string) {
	factory, ok := pool[id]
	if !ok {
		return nil, VerdictUnknownID, "no packet with this ID is valid in this direction at protocol 2168"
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
			if p := recover(); p != nil {
				consumed := len(payload) - br.Len()
				verdict = VerdictDecodeError
				detail = fmt.Sprintf("decode failed after %d/%d bytes: %v", consumed, len(payload), p)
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
			if p := recover(); p != nil {
				reencodeErr = fmt.Sprint(p)
			}
		}()
		pk.Marshal(protocol.NewWriter(&buf, r.shieldID))
	}()
	if reencodeErr != "" {
		return pk, VerdictReencodeDiff, "re-encode panicked: " + reencodeErr
	}
	if !bytes.Equal(buf.Bytes(), payload) {
		return pk, VerdictReencodeDiff, fmt.Sprintf("re-encoded %d bytes vs %d received, first diff at offset %d",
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
		fmt.Fprintf(w, "none: every packet decoded cleanly against protocol 2168.\n")
		fmt.Fprintf(w, "If the client still disconnects, the fault is semantic (bad values in\n")
		fmt.Fprintf(w, "well-formed packets) or ordering, not wire format.\n")
	}
	for _, rec := range r.findings {
		fmt.Fprintf(w, "[%9.3fms] %s #%d id=0x%02X %s len=%d\n    %s: %s\n    bytes: %s\n",
			rec.OffsetMs, rec.Dir, rec.Seq, rec.ID, rec.Name, rec.Len, rec.Verdict, rec.Detail, rec.HexHead)
	}

	if tailN > 0 && len(r.records) > 0 {
		fmt.Fprintf(w, "\n---- LAST %d PACKETS BEFORE END OF CAPTURE ----\n", tailN)
		start := max(0, len(r.records)-tailN)
		for _, rec := range r.records[start:] {
			fmt.Fprintf(w, "[%9.3fms] %s #%-4d id=0x%02X %-40s len=%-7d %s\n",
				rec.OffsetMs, rec.Dir, rec.Seq, rec.ID, rec.Name, rec.Len, rec.Verdict)
		}
	}

	// Surface any Disconnect the server sent, with its reason string: this is
	// the server-side counterpart of the message shown on a real client.
	for _, rec := range r.records {
		if rec.ID == packet.IDDisconnect {
			fmt.Fprintf(w, "\n---- SERVER SENT Disconnect AT %.3fms ----\n%s\n", rec.OffsetMs, rec.Fields)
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

func lastOffset(recs []Record) float64 {
	if len(recs) == 0 {
		return 0
	}
	return recs[len(recs)-1].OffsetMs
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

func truncate(s string, n int) string {
	s = strings.ReplaceAll(s, "\n", " ")
	if n > 0 && len(s) > n {
		return s[:n] + fmt.Sprintf("...(+%d bytes truncated)", len(s)-n)
	}
	return s
}
