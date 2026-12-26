# Current-protocol local Paper proof

`paper-proof.sh` runs a bounded, offline-mode local integration proof:

```sh
e2e/gophertunnel-probe/paper-proof.sh
```

The Floodgate variant is a separate, synthetic proof with the same current
protocol client and real pinned backend components:

```sh
e2e/gophertunnel-probe/paper-proof.sh --floodgate
```

It pins the Maven build and Java runtime images by digest, Paper 26.4.1 build 90,
and Floodgate 2.2.5 build 143. Docker verifies the fixed JAR digests during the
image build; callers cannot override either URL/digest pair. The committed
`maven-dependencies.sha256` locks the empty Maven staging cache before the
observer is compiled with Maven offline, so the final observer build has no
live Maven resolution. The lock verifier removes only Maven's deterministic
`_remote.repositories` origin marker, then requires the complete remaining
regular-file path set and every SHA-256 to match the manifest; an unlisted JAR,
POM, or metadata file fails the build. Every invocation uses a generated Compose project name
(no shared `:local` image tag), makes a fresh 16-byte AES key only in `/dev/shm`,
and unlinks it after Geyserite reports startup but before the sole login. The
harness asserts absence both immediately before releasing that login and after
it completes. It deletes keys, run files, container logs, Compose state, and
locally built images on every exit, retaining only bounded schema evidence on
stdout. Paper observes only static event labels (`paper_ready`, `joined`,
`floodgate_identity`, `animation`, `interact`, `command_preprocess`,
`command_dispatch`, `marker_sender_player`, `marker_args_exact`,
`marker_nonce_valid`, `marker_time_fresh`, `marker`); it never writes a name,
UUID, XUID, key, address, chat, or command text. Local
prerequisite absence exits explicitly (77); AgentOS mode
(`GEYSERITE_E2E_MODE=agentos`) treats it as a failure.

The observer compiles against the exact `paper-api:26.2.build.121-stable`
coordinate, as it needs nothing newer, while the running backend is the
separately downloaded Paper 26.4.1 JAR whose required digest is verified in the
image. The server follows `geyserite_protocol_java::MINECRAFT_VERSION`, as the
proxy joins no other version. The proof's `paper_ready` and subsequent observer events prove that
the compiled plugin actually loaded in that pinned runtime.

It uses gophertunnel's `protocol.CurrentProtocol` client against Geyserite and
Paper 26.4.1. Paper 26.4.1 requires Java 25, so the observer image deliberately
uses Docker's Java 25 image. This keeps the proof reproducible on developer or
CI hosts without a local Java runtime.

The proof uses the spaced synthetic gamertag `Flood gate`: its Java LoginHello
is necessarily `Flood_gate`, while its encrypted Floodgate payload retains the
original gamertag. It asserts exact Bedrock protocol 2169 and, in order: login, `DoSpawn`,
internally consumed `StartGame`, `ChunkRadiusUpdated`, and `LevelChunk`; its
sole action contract is three `PlayerAuthInput` packets, `Animate`, `Interact`,
and the fixed marker command. The ordinary-Paper contract intentionally has no
Floodgate plugin or identity event: `paper_ready → joined`, then both
`animation` and the command branch may occur; the command branch is strictly
`command_preprocess → command_dispatch →` the four static marker gates `→
marker`. The Rust proxy delays arm swings by half a tick, so animation may
arrive before or after that command branch. The separate Floodgate contract
adds `joined → floodgate_identity`, which is a predecessor of both animation
and command branches. `interact` remains optional, is accepted at most once,
and may appear anywhere without changing either mandatory progression. This
distinguishes Paper command acceptance, Bukkit routing, and marker validation
without recording command data. Spawn
packets are consumed by gophertunnel's private state
machine before `ReadPacket`; the pinned metadata-only fork records only their
concrete type and monotone sequence—never packets, payloads, identity,
addresses, coordinates, chat, or server error text.

Each local proof run uses a bounded synthetic nonce. Paper writes that nonce
only from the successful fixed marker-command handler, together with a
post-start-boundary timestamp. Freshness allows at most 120 seconds of bounded
runner/Paper clock skew and rejects stale or future observations outside that
window. It is not a player name, UUID, XUID, token, address, or captured
command text.

This is an independent current-protocol client proof. It is not a claim of
official Xbox authentication, a real mobile-client test, or feature
equivalence with Java Geyser. It also does not prove Xbox/Microsoft identity,
an official phone client, NAT traversal, or external-network reachability.
