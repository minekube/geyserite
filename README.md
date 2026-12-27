<h1 align="center">♨️ Geyserite</h1>

<p align="center">
  <strong>A Rust port of <a href="https://github.com/GeyserMC/Geyser">GeyserMC/Geyser</a></strong><br>
  Minecraft Bedrock → Java Edition protocol translator
</p>

<p align="center">
  <a href="https://github.com/minekube/geyserite/actions"><img src="https://img.shields.io/github/actions/workflow/status/minekube/geyserite/ci.yml?style=flat-square" alt="Build Status"></a>
  <a href="https://github.com/minekube/geyserite/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square" alt="License"></a>
</p>

---

<p align="center">
  <img src="https://gist.githubusercontent.com/robinbraemer/b340d9a85a64d5a26bb396e7bc12f6f4/raw/geyserite-porting-progress.svg" alt="Geyserite Porting Progress" />
</p>

## What is Geyserite?

Geyserite is a **faithful Rust port** of [GeyserMC](https://geysermc.org/), the popular Minecraft proxy that allows Bedrock Edition players to join Java Edition servers. This project aims to preserve the excellent design and functionality of the original while bringing the benefits of Rust to the ecosystem.

### Why Rust?

|                   | Java (Geyser) | Rust (Geyserite)        |
| ----------------- | ------------- | ----------------------- |
| **Memory Safety** | GC-managed    | Compile-time guarantees |
| **Performance**   | JVM overhead  | Native speed            |
| **Deployment**    | Requires JVM  | Single binary           |

## Project Status

This is an **active port** of [GeyserMC/Geyser](https://github.com/GeyserMC/Geyser), tracking upstream changes and maintaining feature parity. Progress is automatically tracked via our [port-analyzer](./tools/port-analyzer/).

## Quick Start

```bash
# Build
cargo build --release

# Run
./target/release/geyserite --config config.yml
```

The binary needs no other files. The first start writes `config.yml`, in the format of Geyser Standalone. Everything
else is in the folder that Geyserite is started in, wherever the config is, as with Geyser: the cache, locales, logs,
packs, custom mappings and skulls, and the key that players trust. Only the Microsoft logins of `saved-user-logins` are
next to the config. Geyserite also reads those of a Geyser for Java, but whoever joined with Geyserite has to log in once
more if you go back. The first line of the log names both folders. Until December 2026 Geyserite kept everything next to the config.
If there is still something, the log lists what to move. A config of an older Geyser or Geyserite is updated. Set an option for one run with `--bedrock.port=19133` or, in a
container, `GEYSER_BEDROCK_PORT=19133`; `--help` lists the arguments. Commands such as `geyser help` and
`geyser stop` work in the console, and Ctrl+C or SIGTERM stop Geyserite as well.

### How players connect

Bedrock Edition 26.60 and newer connects over NetherNet (WebRTC), which is the default. Open the
Bedrock port, 19132, for **TCP and UDP**: signaling uses TCP, the connection itself UDP. Players add the
server by address and port as before.

Behind a router, Geyserite asks public STUN servers for its public address (`stun-discovery`). If players
reach the server at another address its machine does not have, such as in Docker, or from an Android
emulator (`10.0.2.2`), list that address. STUN is not asked then:

```yaml
bedrock:
  port: 19132
  signaling:
    advertise-addresses: ["203.0.113.7"]
```

Older clients speak RakNet. `transport: both` accepts them as well, and then NetherNet needs a UDP port of
its own, such as `webrtc-port: 19133`. The key players come to trust is kept in `nethernet/identity.pem` in the
folder that Geyserite is started in. Keep that file when you move the server.

A host that routes RakNet or signaling to this machine on another port sets `GEYSER_RAKNET_PORT` or
`GEYSER_SIGNALING_PORT`. Players still use `port`.

With `mode: nxs` or `hybrid` under `signaling`, players find the server through the external signaling service
at `nxs.endpoint`. Geyserite never contacts it in the default mode, `builtin`. To see what NetherNet does, set
`GEYSER_NETHERNET_LOG_LEVEL=DEBUG`.

### In a container

```bash
docker build -t geyserite --build-arg GEYSERITE_COMMIT=$(git rev-parse HEAD) .
docker run -d --name geyserite -p 19132:19132/tcp -p 19132:19132/udp -v geyserite:/data \
  -e GEYSER_JAVA_ADDRESS=java.example.com -e GEYSER_BEDROCK_SIGNALING_ADVERTISE_ADDRESSES=203.0.113.7 \
  --read-only --cap-drop ALL --memory 256m geyserite
```

It runs as the user 65532, needs no capabilities and only writes to `/data`, which has to belong to that user (`fsGroup: 65532`
in Kubernetes). Keep that volume: it has the config and the key that players trust. The config can also be a read-only file in
another folder, such as `--config /etc/geyserite/config.yml`. The rest stays in `/data`.

`geyserite --health` succeeds if the Geyserite that runs in the same folder takes players, whatever its config and arguments say.
The image asks with `geyserite-health`, a tiny program that does the same. Starting `geyserite` again takes megabytes from the
memory limit each time. Kubernetes can do without both, as signaling answers `GET /v1/join` with 200 on the Bedrock port:

```yaml
enableServiceLinks: false # Or a Service named "geyser-bedrock" sets GEYSER_BEDROCK_PORT, which Geyserite ignores
containers:
  - name: geyserite
    readinessProbe:
      httpGet: { path: /v1/join, port: 19132 } # With a certificate for signaling also scheme: HTTPS
```

With `mode: nxs` nothing answers there. Use `exec: { command: [geyserite-health] }` then. SIGTERM tells the players that the
server stops, and ends the process after about a second, or after less than ten if an external signaling service does not answer.

On ARM Linux, the program is for kernels with pages of 4 KiB, which nearly all have; `getconf PAGESIZE` tells it. On one with larger
pages, such as that of a Raspberry Pi 5, it ends at once with `Unsupported system page size`. Build it with
`--build-arg AARCH64_UNKNOWN_LINUX_GNU_JEMALLOC_SYS_WITH_LG_PAGE=14` for 16 KiB or `=16` for 64 KiB then, or without Docker with
that as an environment variable.

### Memory

Normally far less than 1 MiB waits for a player. If both their client and their server are hostile, the limits of all queues
together are about 39 MiB over NetherNet and 63 MiB over RakNet. There is one budget for everything that waits for all players, an
eighth of the memory limit, at least 2 MiB:

- What waits for the processor: packets of the servers until they are translated. If there is too much, only the servers of the
  players with the most have to wait. Everybody may have 16 KiB, and one more packet of any size, so nobody waits forever. While
  the memory is short, the budget for that is only a quarter.
- What waits for a client or a server that is slow takes from the same budget, but at least half of it is left for the
  processor. Without room, the servers of those with the most have to wait, and nobody waits for somebody else who is slow. They only
  wait for 5 seconds at a time, or players would lose their connection, so a server that never stops to send can still get above
  the budget. Without a memory limit this kind does not count.
- Messages of clients that are not complete count for the budget as well, but a client can not be told to wait. If they
  alone are more than the budget, the client with the most has to leave, but nobody with at most 512 KiB, which is more than a
  login needs. There are never more than three times as many, 24 MiB with a limit of 64 MiB, and only as many as there is memory
  free, but always the budget. Whoever has been waiting for the longest has to leave then, after all free memory was given back.
  A message that waits for an earlier one or for the rest of it for 30 seconds ends its connection.

Geyserite reads the memory limit of its container. While 75 % of it are in use, it gives everything that is free back to the
system every 10 seconds. Nobody has to leave because of the memory or is kept from joining. The log says when this starts and
ends, and `geyser profile stats` shows it.
Files that the system can read again do not count. Without a limit nothing of this happens.

`GEYSER_MEMORY_LIMIT` takes the place of the container's limit, with a size such as `64m` or `1g`, or `none`. Set it if something
else runs in the same container, as the limit of the container is for both of them. Then only the memory of Geyserite counts.

A program that runs Geyserite as its child and wants the kernel to end Geyserite before itself sets `GEYSER_OOM_SCORE_ADJ`, for
example to `1000`. It is what Geyserite writes to `/proc/self/oom_score_adj` when it starts, from -1000 (never) to 1000 (first).
It has to be more than what the parent has, and Kubernetes gives containers up to 999. Less needs the capability
`CAP_SYS_RESOURCE`. It is off by default, and only a line in the log if it does not work.

### Little memory

If there is a memory limit, blocks of chunks that nobody has read for a while move to a file, as soon as they need more
than 1/16 of the limit. So players far apart from each other need much less memory. There is nothing to set up:

- The file is in the folder for temporary files (`TMPDIR`, usually `/tmp`) if that can be written and is on a disk, otherwise next to
  the config. Nobody else can open it, it has no name, and it is gone when Geyserite ends.
- It gets at most 4 times as large as the memory limit. About 3 KB are written for each different chunk that a player gets.
- If the disk doesn't work, there is one warning and the chunks stay in memory. A full disk is tried again every minute. Nobody else
  waits when a player needs a chunk from a slow disk.

The environment variable `GEYSER_MEMORY_FILE` sets how large the file may get, such as `1g`, and 4 GB at most. It only grows if it is
needed, and never gets more than a quarter of what is free on the disk. Players with slow lines need up to 5 MB each while they
load a world. If the disk of a hoster makes trouble, turn it off with `GEYSER_MEMORY_FILE=false`. Without a memory limit there is
no file. `geyser profile stats` shows how large it is.

### Profiling

The running binary can tell where its processor time and its memory go, without a rebuild. Type into its console:

| Command | Result |
| --- | --- |
| `geyser profile stats` | Memory, processor time, sessions, cached chunks, entities, waiting packets and the duration of the ticks |
| `geyser profile heap` | What is allocated right now, as a file for the `pprof` tool |
| `geyser profile cpu 30` | What ran in the next 30 seconds, as a file for the `pprof` tool |

The files are written to the folder `profiles` where Geyserite is started. Players can not run the command. To see one as a flame graph, copy it to a computer with [Go](https://go.dev/dl/) and run `go tool pprof -http=: cpu-1790000000.pb`. It opens the browser, and the flame graph is in the menu View.

The published programs for Linux and the image come without the names of the functions. Put the `.debug` file of the same release next to
the program, or profiles only show addresses.

With the environment variable `GEYSER_PROFILING_PORT=6060`, the same is available over HTTP at `127.0.0.1`, never at another address: `/stats`, `/heap.txt` and `/cpu.txt?seconds=30` with the functions as text, and `/heap.pb` and `/cpu.pb?seconds=30` for `pprof`. It can also fetch them itself: `go tool pprof -http=: http://127.0.0.1:6060/heap.pb`. In Kubernetes, reach it with `kubectl port-forward`. The image has no shell. With Docker, start another container in the same network, such as `docker run --rm --network container:geyserite curlimages/curl http://127.0.0.1:6060/stats`.

The results name functions and count things. They contain no names, addresses or tokens of players.

To measure a change without a client, `cargo bench -p geyserite-core --bench session_load` runs real sessions with chunks, 120 moving mobs, block updates, a sidebar and player input. Its options are `-- --sessions 10 --mobs 120 --seconds 10`, and `--groups` puts 1 to 10 players at a time in the same world instead of all of them. `--profile` also shows which functions took the processor time.

### Telemetry

Geyserite can send metrics, the steps of each login and what each session used to an [OpenTelemetry](https://opentelemetry.io)
collector: `OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:4318`, or `telemetry` in the config. It is off by default, and nothing in it
tells who a player is. [docs/telemetry.md](docs/telemetry.md) lists all metrics and has an example with a collector.

### Test-only downstream lifecycle diagnostic

For a one-run, PII-free view of downstream progress, pass an explicit new filename. The artifact
is created in Geyserite's current directory; directories, absolute paths, `.`/`..`, and every
other parent component are rejected so CLI input cannot traverse a symlinked parent.

```bash
./target/release/geyserite --config config.yml \
  --downstream-lifecycle-diagnostic downstream-lifecycle.jsonl
```

The path must not already exist. Geyserite creates it with mode `0600`, writes each record and
syncs it before continuing, and stops after 256 records or 16 KiB. This option is intentionally
standalone-only and test-only; it is not read from an environment variable or saved in `config.yml`.

Each JSONL line has exactly this fixed schema:

```json
{"schema_version":1,"sequence":1,"event":"tcp_connected"}
```

`event` is a closed enum: `tcp_connected`, `tcp_connect_failed`, `handshake_queued`,
`login_hello_queued`, `login_compression_seen`, `login_finished_seen`, `login_ack_queued`,
`config_entered`, `client_info_queued`, `known_packs_seen`, `known_packs_response_queued`,
`finish_config_seen`, `finish_config_ack_queued`, `game_entered`, `game_login_seen`,
`start_game_queued`, `downstream_send_failed`, `downstream_receive_failed`, or
`downstream_closed`. `sequence` is global to the artifact and preserves the mutex-serialized
record order across tasks. The artifact intentionally contains no timestamps, error text, packet
IDs or names, addresses, identities, names, UUIDs, XUIDs, locales, or payloads.
An event ending in `_seen` means the corresponding lifecycle packet was decoded successfully.

## Known problems

- With custom biomes from a mapping, clients of Bedrock 26.45 leave by themselves about 10 seconds after they joined, with the
  word "Block" as the error code. The Java Geyser has the same problem (checked with the real client at its commit `c1372cf`),
  so Geyserite does the same on purpose and has no workaround.

## Architecture

```
geyserite/
├── crates/
│   ├── geyserite-core/          # Core translation logic
│   ├── geyserite-api/           # Public API traits
│   ├── geyserite-standalone/    # CLI entry point
│   ├── geyserite-health/        # Health check for containers
│   ├── geyserite-protocol-java/ # Java Edition protocol
│   ├── bedrock-protocol-rs/     # Bedrock protocol, RakNet and NetherNet sessions
│   ├── rak-rs/                  # RakNet
│   └── geyserite-test-harness/  # Players in Rust for the end-to-end tests
├── e2e/                         # What the end-to-end tests need, and how to run them
├── upstream/                    # Java source (submodules)
└── tools/
    └── port-analyzer/           # Porting progress tracker
```

## Releases

Merging the pull request "chore(main): release x.y.z" is the release. Nobody writes a version, a tag or `CHANGELOG.md` by hand.

1. Every push to `main` updates that pull request with the next version and the changelog, made from the commits:

   | Commit | Version | In the changelog |
   | --- | --- | --- |
   | `fix: ...`, `port: ...`, `perf: ...`, `fix(deps): ...` | 0.1.0 to 0.1.1 | yes |
   | `feat: ...`, and breaking changes such as `feat!: ...` | 0.1.0 to 0.2.0 | yes |
   | `docs`, `test`, `ci`, `chore`, `refactor`, `merge` | no release on their own | no |

2. Merge it when CI on `main` is green. That makes the tag and a draft of the release.
3. The workflow [Release](./.github/workflows/release.yml) builds the programs, lets 100 players join in 64 MB, and only then
   publishes: `geyserite-linux-amd64`, `geyserite-linux-arm64`, `geyserite-darwin-arm64` and `SHA256SUMS` in the GitHub release,
   with a `.debug` file for Linux that gives profiles and backtraces the names of the functions if it is next to the program,
   and the image `ghcr.io/minekube/geyserite` with the tags `vx.y.z` and `latest`.

If a part fails, use "Re-run failed jobs". The release stays a draft until everything is there, and once it is published its files
never change. If the code has to be fixed, delete the draft and release the next version.

To rehearse it without publishing anything: `gh workflow run release.yml --ref <branch>`.

## Contributing

We welcome contributions! The easiest way to help:

1. Run `cd tools/port-analyzer && bun run extract`
2. Check `output/dependencies.json` for files ready to port
3. Pick a file, read the Java source in `upstream/`, port it to Rust
4. Run `cargo test --workspace` and `cargo clippy --workspace --all-targets`
5. Submit a PR

See [CLAUDE.md](./CLAUDE.md) for detailed porting guidelines.

## Related Projects

- [GeyserMC/Geyser](https://github.com/GeyserMC/Geyser) - The original Java implementation (our source of truth)
- [CloudburstMC/Protocol](https://github.com/CloudburstMC/Protocol) - Bedrock protocol library
- [GeyserMC/MCProtocolLib](https://github.com/GeyserMC/MCProtocolLib) - Java protocol library

## License

MIT License - See [LICENSE](./LICENSE) for details.

---

<p align="center">
  <sub>Built with 🦀 by the <a href="https://minekube.com">Minekube</a> team</sub>
</p>
