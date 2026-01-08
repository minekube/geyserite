# Geyserite Development Guide

Rust port of [GeyserMC/Geyser](https://github.com/GeyserMC/Geyser) - a Minecraft Bedrock to Java Edition protocol translator.

## Agent Responsibilities (CI-Launched)

When launched as a porting agent:

1. **Run port-analyzer first** to understand current state
2. **Check upstream/CLAUDE.md** to see if upstream has new commits to port
3. **Pick work from dependencies.json** - prioritize high-impact files
4. **Port completely** - no placeholders, no "for now we..."
5. **Test your changes** - `cargo test` minimum, E2E if significant
6. **Update port-analyzer output** after making progress
7. **Never leave the codebase worse** - if you can't finish, don't start

### TODO Tracking

**The port is NOT complete until all of GeyserMC standalone is ported.** Track work with:

- `// TODO: <specific blocker>` - for things that can't be done yet
- `tools/port-analyzer/output/` - for overall progress
- Commit messages that reference what was ported

## Quick Reference

| Task              | Command / Location                                         |
| ----------------- | ---------------------------------------------------------- |
| Build             | `cargo build --workspace`                                  |
| Run               | `cargo run -p geyserite-standalone -- --config config.yml` |
| Test              | `cargo test --workspace`                                   |
| E2E Tests         | See `e2e/CLAUDE.md`                                        |
| Check port status | `cd tools/port-analyzer && bun run extract`                |
| View Java source  | `upstream/GeyserMC/Geyser/`                                |

## Subsystem Documentation

| Directory                         | CLAUDE.md                                                                            | Purpose                                  |
| --------------------------------- | ------------------------------------------------------------------------------------ | ---------------------------------------- |
| `upstream/`                       | [upstream/CLAUDE.md](upstream/CLAUDE.md)                                             | Java source submodules & sync workflow   |
| `tools/port-analyzer/`            | [tools/port-analyzer/CLAUDE.md](tools/port-analyzer/CLAUDE.md)                       | Porting intelligence & progress tracking |
| `e2e/`                            | [e2e/CLAUDE.md](e2e/CLAUDE.md)                                                       | End-to-end integration tests             |
| `crates/bedrock-protocol-rs/`     | [crates/bedrock-protocol-rs/CLAUDE.md](crates/bedrock-protocol-rs/CLAUDE.md)         | Bedrock protocol implementation          |
| `crates/geyserite-protocol-java/` | [crates/geyserite-protocol-java/CLAUDE.md](crates/geyserite-protocol-java/CLAUDE.md) | Java Edition protocol                    |

**Load these docs as needed.** Don't load everything upfront - read the relevant subsystem doc when working in that area.

## Critical Rules

### 1. Always Reference Java Geyser First

**Before implementing ANY feature, read the Java source in `upstream/GeyserMC/Geyser/`.**

```bash
# Find Java files
find upstream/GeyserMC/Geyser -name "*.java" | grep -i <name>

# Search for patterns
grep -r "pattern" upstream/GeyserMC/Geyser/core/src/main/java/
```

### 2. No Placeholder Code

**DO NOT write:**

- "In a full implementation, we would..."
- "For now, we just..."
- "// skip for now"
- Underscore-prefixed args that ignore ported logic

**Instead:** Port the Java code correctly. If blocked, use a single clear `// TODO: <specific blocker>`.

### 3. File Headers Required

Every ported file needs:

```rust
//! Ported from: org/geysermc/geyser/path/to/File.java
```

### 4. Run Port Analyzer

Before starting work, get current porting state:

```bash
cd tools/port-analyzer
bun install && bun run extract
jq '.readyToPort | sort_by(-.priority) | .[0:10]' output/dependencies.json
```

### 5. E2E Test After Major Changes

After significant porting work, verify it actually works:

```bash
cd e2e && bun test
```

See `e2e/CLAUDE.md` for full setup.

## Project Structure

```
geyserite/
├── crates/
│   ├── geyserite-api/           # Public API traits
│   ├── geyserite-core/          # Core implementation
│   │   └── src/
│   │       ├── session/         # Session management
│   │       ├── translator/      # Packet translators
│   │       │   ├── protocol/bedrock/  # Bedrock→Java
│   │       │   ├── protocol/java/     # Java→Bedrock
│   │       │   └── inventory/         # Inventory translation
│   │       ├── entity/          # Entity system
│   │       ├── registry/        # Protocol registries
│   │       └── ...
│   ├── geyserite-standalone/    # CLI entry point
│   ├── geyserite-protocol-java/ # Java Edition protocol
│   ├── bedrock-protocol-rs/     # Bedrock protocol (CloudburstMC port)
│   └── bedrock/                 # Legacy bedrock-rs fork (being replaced)
├── upstream/                    # Java source submodules (READ-ONLY)
│   ├── GeyserMC/Geyser/         # Main Geyser source
│   ├── CloudburstMC/Protocol/   # Bedrock protocol reference
│   ├── GeyserMC/MCProtocolLib/  # Java protocol reference
│   └── GeyserMC/mappings/       # Block/item mappings
├── tools/
│   └── port-analyzer/           # Porting progress tool
├── e2e/                         # End-to-end tests
└── resources/                   # Mappings, languages
```

## Porting Workflow

### Starting a Porting Session

1. **Check upstream for new commits** (see `upstream/CLAUDE.md`)
2. **Run port analyzer** to see current state
3. **Pick a file to port** from `dependencies.json` (prioritize high-impact)
4. **Read the Java source** in `upstream/GeyserMC/Geyser/`
5. **Implement in Rust** following patterns below
6. **Test** with `cargo test` and `e2e/` if applicable
7. **Commit** with proper message format

### Commit Message Format

```
port: <area> - <what was ported>

Ported from: GeyserMC/Geyser@<commit-sha>
- <specific changes>
```

### Translator Porting Pattern

```rust
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaFooTranslator.java

use crate::session::GeyserSession;
use geyserite_protocol_java::packet::FooPacket;
use bedrockrs_proto::packets::BarPacket;

pub struct JavaFooTranslator;

impl JavaFooTranslator {
    pub fn translate(session: &mut GeyserSession, packet: &FooPacket) {
        // Port Java logic here - reference the upstream source
        let bedrock_packet = BarPacket {
            // Map fields from Java packet
        };
        session.send_upstream_packet(bedrock_packet);
    }
}
```

## Porting Guidelines

### Core Principles

1. **Match existing patterns** - Look at similar ported code in the codebase first
2. **Preserve Java logic** - Don't simplify or "improve" - port exactly what Java does
3. **Handle all cases** - If Java checks for null, you check for `Option::None`
4. **No invented behavior** - If unsure, read the Java source again

### What to Look For in Existing Code

Before porting, find similar already-ported code:

```bash
# Find similar translators
ls crates/geyserite-core/src/translator/protocol/java/

# See how session is used
grep -r "session\." crates/geyserite-core/src/

# Find type mappings
grep -r "struct.*Packet" crates/
```

### Key Mappings (Learn from Codebase)

- Java `@Nullable` → Rust `Option<T>`
- Java collections → Rust `Vec`, `HashMap`, `HashSet`
- Java `synchronized` → Rust `Mutex` or `RwLock`
- Java exceptions → Rust `Result` or early return with logging
- Java `CompletableFuture` → Rust `async`/`tokio::spawn`

**See existing code for exact patterns used in this project.**

### Don't Do

- Invent logic not in the Java source
- Skip null checks / edge cases Java handles
- Write placeholder implementations
- Guess at behavior without reading Java source

## Key Abstractions

| Java                       | Rust                    | Notes                  |
| -------------------------- | ----------------------- | ---------------------- |
| `GeyserSession`            | `GeyserSession`         | Core session state     |
| `SessionData`              | `GeyserSession` fields  | Merged into session    |
| `PacketTranslator<T>`      | `impl Translator` trait | Per-packet translators |
| `Registry`                 | `Registry<T>`           | Protocol registries    |
| `BedrockData` / `JavaData` | `SessionCache` variants | Per-protocol caches    |

## Protocol Libraries

| Protocol | Java Library          | Rust Port                  |
| -------- | --------------------- | -------------------------- |
| Bedrock  | CloudburstMC/Protocol | `bedrock-protocol-rs/`     |
| Java     | MCProtocolLib         | `geyserite-protocol-java/` |

See the respective `CLAUDE.md` files for serialization patterns.

## Common Issues

### "Can't find Java source"

```bash
# Make sure submodules are initialized
git submodule update --init --recursive
```

### "E2E tests fail to start"

```bash
cd e2e
bun run docker:up  # Start Paper server first
```

## Resources

- [GeyserMC Wiki](https://wiki.geysermc.org/)
- [Bedrock Protocol Docs](https://wiki.vg/Bedrock_Protocol)
- [Java Protocol Wiki](https://wiki.vg/Protocol)
