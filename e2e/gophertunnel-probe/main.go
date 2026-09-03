// Command gophertunnel-probe is an unattended, protocol-equivalent Bedrock client for
// diagnosing Geyserite join failures.
//
// It replaces a phone-driven debugging loop with a deterministic Bedrock
// protocol implementation that an agent can run from a shell.
//
// What makes it a useful protocol proof rather than another mock:
//
//   - It is gophertunnel, the production Go Bedrock library, pinned to a version
//     whose protocol.CurrentProtocol is 2168 - the exact protocol the real
//     phone negotiates. It is not a reimplementation; its codec is the same one
//     real proxies use against real clients.
//   - When a separately provisioned test identity exists, it can authenticate
//     against Xbox Live and exercise Geyserite's validated login path.
//   - Every packet in both directions is decoded field-by-field, checked for
//     leftover bytes, and re-encoded and compared. The first packet Geyserite
//     emits that this codec cannot parse shows up as an explicit metadata-only
//     verdict. Payload bytes and decoded fields are never persisted.
//
// Usage:
//
//	go run . -addr 127.0.0.1:19133              # offline (default); needs
//	                                            # validate-bedrock-login: false
//	go run . -addr 127.0.0.1:19132 -xbox        # real Xbox-authenticated join
//	go run . -jsonl /tmp/probe.jsonl            # safe metadata-only trace-v2 log
//
// Xbox provisioning is intentionally separate: this command never prints a
// device code or authentication URL into its test artifacts.
//
// Exit codes: 0 spawn succeeded and no wire-format violations; 1 the join
// failed; 2 the join succeeded but malformed packets were observed.
package main

import (
	"context"
	"errors"
	"flag"
	"fmt"
	"io"
	"log/slog"
	"os"
	"time"

	"github.com/google/uuid"
	"github.com/sandertv/gophertunnel/minecraft"
	"github.com/sandertv/gophertunnel/minecraft/protocol"
	"github.com/sandertv/gophertunnel/minecraft/protocol/login"
	"github.com/sandertv/gophertunnel/minecraft/protocol/packet"
)

func main() {
	var (
		addr = flag.String("addr", "127.0.0.1:19132", "Geyserite Bedrock address (host:port)")
		// Offline is the default per e2e/AGENTS.md: ordinary automated testing
		// must not involve Xbox/Microsoft auth unless explicitly authorised.
		xbox = flag.Bool("xbox", false, "authenticate against Xbox Live with the cached device-code identity "+
			"(requires validate-bedrock-login: true and a separately provisioned token cache)")
		dialTimeout = flag.Duration("dial-timeout", 60*time.Second, "timeout for login + resource pack handshake")
		spawnTO     = flag.Duration("spawn-timeout", 45*time.Second, "timeout for the post-StartGame spawn sequence")
		hold        = flag.Duration("hold", 10*time.Second, "after spawn, keep reading packets this long to catch late disconnects")
		verbose     = flag.Bool("v", false, "deprecated compatibility flag; trace-v2 never emits fields or bytes")
		jsonlPath   = flag.String("jsonl", "", "write a secret-scanned metadata-only trace-v2 JSONL")
		maxFields   = flag.Int("max-fields", 0, "deprecated compatibility flag; decoded fields are never persisted")
		hexBytes    = flag.Int("hex-bytes", 0, "deprecated compatibility flag; payload bytes are never persisted")
		tailN       = flag.Int("tail", 30, "how many trailing packets to replay in the summary")
		clientCache = flag.Bool("client-cache", false, "advertise chunk cache support (real clients do; changes chunk encoding)")
		scenario    = flag.String("scenario", "join", "bounded scenario: join or basic-actions")
		resultPath  = flag.String("result", "", "write a metadata-only scenario result JSON")
		nonce       = flag.String("nonce", "", "optional bounded per-run marker nonce (not persisted)")
		// gophertunnel's modern offline login sends an empty certificate chain and
		// carries identity in the Token field instead. Geyserite parses identity
		// only from the chain, so offline runs must use the legacy shape, which
		// sends a real self-signed 3-part chain. Xbox logins already send a real
		// chain, so this only affects -offline.
		legacyAuth = flag.Bool("legacy-auth", true, "send a self-signed certificate chain rather than a Token-only login")
		name       = flag.String("name", "GeyseriteProbe", "offline display name")
		xuid       = flag.String("xuid", "2535000000000001", "offline xuid (must be non-empty; Geyser rejects empty identity claims)")
	)
	flag.Parse()
	_ = verbose
	_ = maxFields
	_ = hexBytes

	if err := run(*addr, !*xbox, *dialTimeout, *spawnTO, *hold, *jsonlPath, *tailN, *clientCache, *legacyAuth, *name, *xuid, *scenario, *resultPath, *nonce); err != nil {
		fmt.Fprintf(os.Stderr, "\nPROBE RESULT: FAIL\n%v\n", err)
		os.Exit(1)
	}
}

func run(addr string, offline bool, dialTimeout, spawnTO, hold time.Duration,
	jsonlPath string, tailN int, clientCache, legacyAuth bool, offlineName, offlineXUID, scenario, resultPath, nonce string) error {

	rec, err := NewRecorder(os.Stdout, jsonlPath)
	if err != nil {
		return err
	}
	defer func() { _ = rec.Close() }()

	fmt.Printf("gophertunnel-probe: protocol %d (%s); target address redacted\n",
		protocol.CurrentProtocol, protocol.CurrentVersion)

	d := minecraft.Dialer{
		// Library diagnostics can contain endpoint, identity, or server-controlled
		// text. The safe packet recorder supplies bounded diagnostics instead.
		ErrorLog: slog.New(slog.NewTextHandler(io.Discard, nil)),
		// PacketFunc sees every packet after decompression and decryption, in
		// both directions - the same bytes the codec consumes.
		PacketFunc:         rec.PacketFunc,
		InternalPacketFunc: rec.InternalPacketFunc,
		EnableClientCache:  clientCache,
		// Do not silently tolerate a packet the protocol does not define: an
		// unknown or invalid packet is exactly the class of bug being hunted,
		// so make it loud instead of swallowing it.
		DisconnectOnUnknownPackets: false,
		DisconnectOnInvalidPackets: false,
		EnableLegacyAuth:           legacyAuth,
	}

	if offline {
		// Geyser rejects a login whose identity claims carry no xuid or display
		// name (LoginEncryptionUtils.encryptConnectionWithCert), and that check
		// is not gated by validate-bedrock-login. gophertunnel strips XBL
		// identity data from offline logins unless KeepXBLIdentityData is set,
		// which would make every offline probe fail as invalid_xbox_account
		// before reaching a single gameplay packet.
		d.IdentityData = login.IdentityData{
			XUID:        offlineXUID,
			DisplayName: offlineName,
			Identity:    offlineUUID(offlineName),
		}
		d.KeepXBLIdentityData = true
		fmt.Println("auth: OFFLINE synthetic identity (values redacted; server needs validate-bedrock-login: false)")
	} else {
		src, err := cachedTokenSource()
		if err != nil {
			return err
		}
		d.TokenSource = src
		fmt.Println("auth: XBOX (cached device-code identity)")
	}

	ctx, cancel := context.WithTimeout(context.Background(), dialTimeout)
	defer cancel()

	fmt.Printf("--- dialing (login + resource packs) ---\n")
	rec.SetRemote(addr)
	rec.Reset()
	conn, err := d.DialContext(ctx, "raknet", addr)
	if err != nil {
		rec.Summary(tailN)
		if traceErr := rec.Err(); traceErr != nil {
			return fmt.Errorf("safe packet trace failed: %w", traceErr)
		}
		return errors.New("dial/login failed; transport error redacted")
	}
	defer conn.Close()

	gd := conn.GameData()
	fmt.Printf("--- login OK: gamemode=%d dim=%d items=%d; identity/world/version redacted ---\n",
		gd.PlayerGameMode, gd.Dimension, len(gd.Items))

	// This is the exact window the real phone dies in: it acknowledges
	// StartGame, sends RequestChunkRadius, then self-disconnects ~300ms later.
	// DoSpawn drives that same sequence.
	fmt.Printf("--- spawn sequence (RequestChunkRadius -> SetLocalPlayerAsInitialized) ---\n")
	spawnCtx, spawnCancel := context.WithTimeout(context.Background(), spawnTO)
	defer spawnCancel()

	spawnErr := conn.DoSpawnContext(spawnCtx)
	if spawnErr != nil {
		rec.Summary(tailN)
		if traceErr := rec.Err(); traceErr != nil {
			return fmt.Errorf("safe packet trace failed: %w", traceErr)
		}
		return errors.New("spawn failed after login; transport error redacted")
	}
	fmt.Printf("--- SPAWNED OK at %s ---\n", time.Now().Format(time.RFC3339Nano))

	result := NewScenarioResult(scenario)
	// DoSpawnContext returns as soon as the library's spawn state is reached;
	// current Paper can flush the initial chunk/radius in the immediately
	// following batch. Drain that bounded window before asserting the observable
	// spawn contract rather than racing an otherwise valid join.
	if err := drainSpawnPackets(conn, rec, 5*time.Second); err != nil {
		result.Fail("spawn_packets")
		_ = result.Write(resultPath)
		return err
	}
	if err := assertSpawnContract(rec); err != nil {
		result.Fail("spawn_contract")
		_ = result.Write(resultPath)
		return err
	}
	result.Pass("spawn_contract")
	if scenario == scenarioBasicActions {
		if err := runBasicActions(conn, nonce); err != nil {
			result.Fail("basic_actions")
			_ = result.Write(resultPath)
			return err
		}
		result.Action("player_auth_input_x3")
		result.Action("animate")
		result.Action("interact")
		result.Action("marker_command")
		result.Pass("basic_actions")
	} else if scenario != scenarioJoin {
		result.Fail("scenario")
		_ = result.Write(resultPath)
		return errors.New("unsupported scenario")
	}

	// A real client that spawns can still be kicked moments later. Keep reading
	// so a late Disconnect lands in the log rather than being missed.
	if hold > 0 {
		fmt.Printf("--- holding %s to catch late disconnects ---\n", hold)
		deadline := time.Now().Add(hold)
		for time.Now().Before(deadline) {
			_ = conn.SetReadDeadline(deadline)
			pk, err := conn.ReadPacket()
			if err != nil {
				// The hold elapsing is the success case, not a failure. Test
				// the clock rather than the error: gophertunnel wraps the read
				// deadline in a *net.OpError, so neither os.ErrDeadlineExceeded
				// nor context.DeadlineExceeded reliably unwraps out of it.
				if !time.Now().Before(deadline) {
					break
				}
				rec.Summary(tailN)
				if traceErr := rec.Err(); traceErr != nil {
					return fmt.Errorf("safe packet trace failed: %w", traceErr)
				}
				return fmt.Errorf("connection dropped during the %s post-spawn hold; error redacted", hold)
			}
			if dc, ok := pk.(*packet.Disconnect); ok {
				rec.Summary(tailN)
				return fmt.Errorf("server disconnected after spawn: reason=%d; messages redacted", dc.Reason)
			}
		}
	}

	rec.Summary(tailN)
	if traceErr := rec.Err(); traceErr != nil {
		return fmt.Errorf("safe packet trace failed: %w", traceErr)
	}
	if n := len(rec.Findings()); n > 0 {
		fmt.Printf("\nPROBE RESULT: JOINED, but %d wire-format violation(s) observed (see above)\n", n)
		os.Exit(2)
	}
	result.Pass("clean_hold_disconnect")
	if err := result.Write(resultPath); err != nil {
		return err
	}
	fmt.Printf("\nPROBE RESULT: PASS - protocol-equivalent client %d joined cleanly\n", protocol.CurrentProtocol)
	return nil
}

// offlineUUID derives a stable identity UUID from the display name so that
// repeated offline runs present the same player rather than a new one each time.
func offlineUUID(name string) string {
	return uuid.NewSHA1(uuid.NameSpaceOID, []byte("geyserite-probe:"+name)).String()
}
