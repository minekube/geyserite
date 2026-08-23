# Real-client wire-level debugging (no sudo required)

Use this when a real Xbox-authenticated Bedrock client stalls, disconnects, or
silently stops receiving packets against Geyserite, and the mock convergence
harness (`e2e/auto-client/converge.sh --mock`) does not reproduce it. Mock
clients are synthetic and can miss RakNet-level conditions (MTU negotiation,
fragment reassembly, ACK/sequencing edge cases) that only a real client's
stricter implementation trips on.

This does not need `tcpdump`/root. All artifacts below are throwaway and
belong in the session scratchpad, never in the repo.

## 1. Get a real, dedicated Xbox identity

Never reuse the shared production credential for local debugging. Do a fresh
device-code login into a brand-new local identity instead:

- A small Go program calling `auth.RequestLiveTokenWriter(os.Stdout)`
  (gophertunnel) performs the Microsoft OAuth device-code flow and saves the
  resulting token as JSON.
- The join-proof client's own device-identity/XSTS-caching machinery
  (`obtainDeviceTokenFresh`, `ensureXSTSCache`) mints a dedicated local
  identity/XSTS cache on first run and reuses it after - only one
  `device/authenticate` call total, not one per run.
- Never write live tokens/identity/XSTS files anywhere inside the git working
  directory, even temporarily. Keep them only in the session-specific
  scratchpad path, and delete them once the debugging session ends.

## 2. Get wire-level visibility without root

Two complementary, reusable tools:

- **A transparent UDP proxy** (~100 lines of dependency-free Go): listens on a
  local port, remembers the last client address, and bidirectionally
  forwards + logs every datagram (timestamp, direction, length, hex dump).
  Insert it between the real client and Geyserite (`client -> proxy ->
  Geyserite`) to see every raw datagram crossing the wire.
- **Locally patched `go-raknet`**: copy the vendored client-side RakNet
  package into the scratchpad, add `fmt.Fprintf(os.Stderr, ...)`
  instrumentation directly into its frame reader (`packet.go`'s `read()`) and
  reassembly logic (`conn.go`'s `receiveSplitPacket()`), then point the test
  client at it via a `replace` directive in its own `go.mod`
  (`replace github.com/sandertv/go-raknet => ../go-raknet-patched`). This
  gives exact byte offsets and field values on the client's read path.
- Mirror matching `eprintln!` instrumentation into the equivalent `rak-rs`
  code path on the server side (e.g. `SendQueue::split_insert`,
  `SessionInfoRequest` handling) so both ends of a corrupted exchange can be
  compared byte-for-byte.
- Also set `Dialer.ErrorLog` (a `*slog.Logger`) on the gophertunnel client -
  it surfaces internal packet-handling errors (e.g. `unexpected EOF` in frame
  decode) that are otherwise silently swallowed - and `Dialer.PacketFunc` to
  log every packet ID/length/direction that successfully reaches the
  application layer.
- Verify the proxy isn't the variable: reproduce once through it and once
  with a direct connection. If the bug reproduces identically both ways, the
  proxy is ruled out as a cause.

Bypassing the proxy and going directly to Geyserite is also a valid way to
capture; the proxy is only useful when you need a third-party vantage point
between client and server.

## 3. Diagnostic loop

1. Reproduce with instrumentation on both ends.
2. Find the exact point where bytes stop matching expectations (a length
   field, an offset, a truncated copy).
3. Cross-reference the exact wire format against the authoritative source -
   for RakNet framing, `go-raknet`'s own reader/writer is a faithful
   reference; do not guess field order or size from memory.
4. Identify why the two ends disagree (e.g. a value renegotiated by a later
   retry packet that one side never re-applied).
5. Fix the root cause in the Rust source, never in the diagnostic tooling.
6. Remove all temporary `eprintln!`/`debugPrintf` instrumentation before
   committing - grep for the debug marker string across the touched crates
   to confirm none remain.
7. Re-run the mock convergence ladder plus a real-client join to confirm the
   fix, per the tier list in `SKILL.md`.

## Known prior finding

`crates/rak-rs`'s `SendQueue.mtu_size` was fixed once at `Connection::new()`
from the client's first `SessionInfoRequest` during MTU discovery; later
retries with a smaller, final MTU updated only `ConnMeta`, never the live
`SendQueue`, so large fragmented packets (e.g. StartGame) were split for a
stale, oversized MTU and silently truncated by the client's own smaller
receive buffer. Fixed in commit `21f7f66ad`. If a similar stall recurs, check
whether it is the same class of bug (a value that can change across a
handshake's retries but is only captured once at connection-creation time)
before re-deriving everything from scratch.
