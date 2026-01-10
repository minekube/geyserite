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
| **Test Coverage** | ~40 tests     | **1,500+ tests**        |
| **Deployment**    | Requires JVM  | Single binary           |

## Project Status

This is an **active port** of [GeyserMC/Geyser](https://github.com/GeyserMC/Geyser), tracking upstream changes and maintaining feature parity. Progress is automatically tracked via our [port-analyzer](./tools/port-analyzer/).

## Quick Start

```bash
# Build
cargo build --release

# Run
./target/release/geyserite-standalone --config config.yml
```

## Architecture

```
geyserite/
├── crates/
│   ├── geyserite-core/          # Core translation logic
│   ├── geyserite-api/           # Public API traits
│   ├── geyserite-standalone/    # CLI entry point
│   ├── geyserite-protocol-java/ # Java Edition protocol
│   └── bedrock-protocol-rs/     # Bedrock protocol
├── upstream/                    # Java source (submodules)
└── tools/
    └── port-analyzer/           # Porting progress tracker
```

## Contributing

We welcome contributions! The easiest way to help:

1. Run `cd tools/port-analyzer && bun run extract`
2. Check `output/dependencies.json` for files ready to port
3. Pick a file, read the Java source in `upstream/`, port it to Rust
4. Submit a PR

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
