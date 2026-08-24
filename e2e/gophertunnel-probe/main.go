// Command gophertunnel-probe is an unattended, real-protocol Bedrock client for
// diagnosing Geyserite join failures.
//
// It exists because the previous debugging loop - "change Rust, ask a human to
// tap connect on their phone, guess from an on-screen error string" - cannot
// converge. This replaces the phone with a real Bedrock client that Sonnet can
// run from Bash and read the output of.
//
// What makes it ground truth rather than another mock:
//
//   - It is gophertunnel, the production Go Bedrock library, pinned to a version
//     whose protocol.CurrentProtocol is 2168 - the exact protocol the real
//     phone negotiates. It is not a reimplementation; its codec is the same one
//     real proxies use against real clients.
//   - It authenticates against Xbox Live with a real device-code identity, so
//     Geyserite's validate-bedrock-login path is exercised for real.
//   - Every packet in both directions is decoded field-by-field, checked for
//     leftover bytes, and re-encoded and compared. The first packet Geyserite
//     emits that a real client cannot parse shows up as an explicit verdict at
//     an exact millisecond offset, with the offending bytes attached.
//
// Usage:
//
//	go run . -addr 127.0.0.1:19133              # offline (default); needs
//	                                            # validate-bedrock-login: false
//	go run . -addr 127.0.0.1:19132 -xbox        # real Xbox-authenticated join
//	go run . -v                                 # dump every packet's fields
//	go run . -jsonl /tmp/probe.jsonl            # machine-readable log
//
// The first Xbox run prints a device code to authorise once. The resulting
// token is cached under ~/.geyserite-probe (never inside the repo) and reused
// silently forever after, so every later run is fully unattended.
//
// Exit codes: 0 spawn succeeded and no wire-format violations; 1 the join
// failed; 2 the join succeeded but malformed packets were observed.
package main

import (
	"context"
	"flag"
	"fmt"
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
			"(requires validate-bedrock-login: true; one-time human login on first use)")
		dialTimeout = flag.Duration("dial-timeout", 60*time.Second, "timeout for login + resource pack handshake")
		spawnTO     = flag.Duration("spawn-timeout", 45*time.Second, "timeout for the post-StartGame spawn sequence")
		hold        = flag.Duration("hold", 10*time.Second, "after spawn, keep reading packets this long to catch late disconnects")
		verbose     = flag.Bool("v", false, "dump decoded fields and hex for every packet, not just violations")
		jsonlPath   = flag.String("jsonl", "", "also write one JSON object per packet to this path")
		maxFields   = flag.Int("max-fields", 2000, "truncate decoded field dumps to this many characters (0 = unlimited)")
		hexBytes    = flag.Int("hex-bytes", 256, "how many leading payload bytes to hex-dump for flagged packets")
		tailN       = flag.Int("tail", 30, "how many trailing packets to replay in the summary")
		clientCache = flag.Bool("client-cache", false, "advertise chunk cache support (real clients do; changes chunk encoding)")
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

	if err := run(*addr, !*xbox, *dialTimeout, *spawnTO, *hold, *verbose, *jsonlPath, *maxFields, *hexBytes, *tailN, *clientCache, *legacyAuth, *name, *xuid); err != nil {
		fmt.Fprintf(os.Stderr, "\nPROBE RESULT: FAIL\n%v\n", err)
		os.Exit(1)
	}
}

func run(addr string, offline bool, dialTimeout, spawnTO, hold time.Duration,
	verbose bool, jsonlPath string, maxFields, hexBytes, tailN int, clientCache, legacyAuth bool, offlineName, offlineXUID string) error {

	rec, err := NewRecorder(os.Stdout, jsonlPath, maxFields, hexBytes, verbose)
	if err != nil {
		return err
	}
	defer rec.Close()

	fmt.Printf("gophertunnel-probe: protocol %d (%s) -> %s\n",
		protocol.CurrentProtocol, protocol.CurrentVersion, addr)

	d := minecraft.Dialer{
		ErrorLog: slog.New(slog.NewTextHandler(os.Stderr, &slog.HandlerOptions{Level: slog.LevelDebug})),
		// PacketFunc sees every packet after decompression and decryption, in
		// both directions - the same bytes the codec consumes.
		PacketFunc:        rec.PacketFunc,
		EnableClientCache: clientCache,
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
		fmt.Printf("auth: OFFLINE as %q xuid=%s (server needs validate-bedrock-login: false)\n",
			offlineName, offlineXUID)
	} else {
		src, err := cachedTokenSource(os.Stderr)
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
		return fmt.Errorf("dial/login failed: %w", err)
	}
	defer conn.Close()

	gd := conn.GameData()
	fmt.Printf("--- login OK: world=%q gamemode=%d dim=%d entityID=%d items=%d baseGameVersion=%q ---\n",
		gd.WorldName, gd.PlayerGameMode, gd.Dimension, gd.EntityUniqueID, len(gd.Items), gd.BaseGameVersion)

	// This is the exact window the real phone dies in: it acknowledges
	// StartGame, sends RequestChunkRadius, then self-disconnects ~300ms later.
	// DoSpawn drives that same sequence.
	fmt.Printf("--- spawn sequence (RequestChunkRadius -> SetLocalPlayerAsInitialized) ---\n")
	spawnCtx, spawnCancel := context.WithTimeout(context.Background(), spawnTO)
	defer spawnCancel()

	spawnErr := conn.DoSpawnContext(spawnCtx)
	if spawnErr != nil {
		rec.Summary(tailN)
		return fmt.Errorf("spawn failed after login (this is the real-client symptom): %w", spawnErr)
	}
	fmt.Printf("--- SPAWNED OK at %s ---\n", time.Now().Format(time.RFC3339Nano))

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
				return fmt.Errorf("connection dropped %s into the post-spawn hold: %w", hold, err)
			}
			if dc, ok := pk.(*packet.Disconnect); ok {
				rec.Summary(tailN)
				return fmt.Errorf("server disconnected after spawn: reason=%d message=%q filtered=%q",
					dc.Reason, dc.Message, dc.FilteredMessage)
			}
		}
	}

	rec.Summary(tailN)
	if n := len(rec.Findings()); n > 0 {
		fmt.Printf("\nPROBE RESULT: JOINED, but %d wire-format violation(s) observed (see above)\n", n)
		os.Exit(2)
	}
	fmt.Printf("\nPROBE RESULT: PASS - real protocol-%d client joined cleanly\n", protocol.CurrentProtocol)
	return nil
}

// offlineUUID derives a stable identity UUID from the display name so that
// repeated offline runs present the same player rather than a new one each time.
func offlineUUID(name string) string {
	return uuid.NewSHA1(uuid.NameSpaceOID, []byte("geyserite-probe:"+name)).String()
}
