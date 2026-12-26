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

The binary needs no other files. The first start writes `config.yml`, in the format of Geyser Standalone, and
keeps everything else in the same folder: the cache, locales, logs, packs, custom mappings and skulls. A config
of an older Geyser or Geyserite is updated. Set an option for one run with `--bedrock.port=19133` or, in a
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
its own, such as `webrtc-port: 19133`. The key players come to trust is kept in `nethernet/identity.pem` next
to the config. Keep that file when you move the server.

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
in Kubernetes). Keep that volume: it has the config and the key that players trust. A config from a read-only file works as well.

`geyserite --health` succeeds if the Geyserite that runs with the same config takes players. Docker asks it every 30 seconds.
Kubernetes can do without it, as signaling answers `GET /v1/join` with 200 on the Bedrock port. SIGTERM tells the players that the
server stops, and ends the process after about a second.

### Profiling

The running binary can tell where its processor time and its memory go, without a rebuild. Type into its console:

| Command | Result |
| --- | --- |
| `geyser profile stats` | Memory, processor time, sessions, cached chunks, entities, waiting packets and the duration of the ticks |
| `geyser profile heap` | What is allocated right now, as a flamegraph |
| `geyser profile cpu 30` | What ran in the next 30 seconds, as a flamegraph and for the `pprof` tool |

The files are written to the folder `profiles` next to the config. Players can not run the command.

The published programs for Linux and the image come without the names of the functions. Put the `.debug` file of the same release next to
the program, or profiles only show addresses.

With the environment variable `GEYSER_PROFILING_PORT=6060`, the same is available over HTTP at `127.0.0.1`, never at another address: `/stats`, `/heap`, `/cpu?seconds=30`, `/cpu.txt?seconds=30` with the busiest functions as text, and `/cpu.pb?seconds=30` for `pprof`. In a container, reach it with `kubectl port-forward` or from a shell inside of it.

The results name functions and count things. They contain no names, addresses or tokens of players.

To measure a change without a client, `cargo bench -p geyserite-core --bench session_load` runs real sessions with chunks, 120 moving mobs, block updates, a sidebar and player input. Its options are `-- --sessions 10 --mobs 120 --seconds 10`, and `--groups` puts 1 to 10 players at a time in the same world instead of all of them. `--profile` also shows which functions took the processor time.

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

## Architecture

```
geyserite/
├── crates/
│   ├── geyserite-core/          # Core translation logic
│   ├── geyserite-api/           # Public API traits
│   ├── geyserite-standalone/    # CLI entry point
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
