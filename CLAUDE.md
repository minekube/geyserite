# Geyserite Development Guide

Rust port of [Geyser](https://github.com/GeyserMC/Geyser) - a Minecraft Bedrock to Java Edition protocol translator.

## ⚠️ CRITICAL: Always Reference Java Geyser

**Before implementing ANY feature, ALWAYS read the corresponding Java Geyser source code first.**

This prevents:
- Hallucinating non-existent APIs or patterns
- Missing critical edge cases Geyser handles
- Diverging from battle-tested logic
- Inventing functionality that doesn't match Geyser's behavior

**Workflow for every implementation task:**
1. Find the Java file(s) in `../Geyser/` that implement the feature
2. Read and understand the Java implementation thoroughly
3. Note any dependencies, edge cases, or special handling
4. Port to Rust following the patterns in this guide
5. Add file header linking back to Java source

**Quick reference:**
```bash
# Find Java files by name
find ../Geyser -name "*.java" | grep -i <filename>

# Search for specific code patterns
grep -r "pattern" ../Geyser/core/src/main/java/

# View a specific Java file
cat ../Geyser/core/src/main/java/org/geysermc/geyser/<path>
```

## Overview

| Metric | Java (Original) | Rust (Geyserite) |
|--------|-----------------|------------------|
| Code (excl. comments) | ~53k LOC | In progress |
| Files | 636 | In progress |
| Protocol Libraries | CloudburstMC/Protocol, MCProtocolLib | bedrock-rs (fork), custom Java |

## Project Structure

```
geyserite/
├── CLAUDE.md                         # This file - porting documentation
├── Cargo.toml                        # Workspace root
├── crates/
│   ├── geyserite-api/                # Public API traits
│   ├── geyserite-core/               # Core implementation
│   │   └── src/
│   │       ├── geyser.rs             # GeyserImpl equivalent
│   │       ├── bootstrap.rs          # GeyserBootstrap trait
│   │       ├── config/               # Configuration
│   │       ├── session/              # Session management
│   │       │   └── cache/            # Session caches
│   │       ├── network/              # Network layer
│   │       ├── translator/           # Packet translators
│   │       │   ├── protocol/bedrock/ # Bedrock→Java (37)
│   │       │   ├── protocol/java/    # Java→Bedrock (118)
│   │       │   └── inventory/        # Inventory (22)
│   │       ├── registry/             # Protocol registries
│   │       ├── entity/               # Entity system
│   │       ├── inventory/            # Inventory system
│   │       ├── level/                # World handling
│   │       ├── event/                # Event bus
│   │       └── util/                 # Utilities
│   ├── geyserite-standalone/         # Standalone CLI
│   ├── geyserite-protocol-java/      # Java Edition protocol
│   ├── geyserite-codegen/            # Mojang JSON → Rust codegen
│   └── bedrock/                      # Forked from bedrock-rs (monorepo)
│       ├── addon/                    # bedrockrs_addon - Add-on/resource pack handling
│       ├── core/                     # bedrockrs_core - Core types (Vec3, BlockPos, etc.)
│       ├── form/                     # bedrockrs_form - Bedrock forms/dialogs
│       ├── level/                    # bedrockrs_level - LevelDB world access
│       ├── macros/                   # bedrockrs_macros - Proc macros for protocol
│       ├── nbtx/                     # nbtx - NBT serialization (from nbtx repo)
│       ├── proto/                    # bedrockrs_proto - Main protocol implementation
│       ├── proto_core/               # bedrockrs_proto_core - Protocol primitives
│       ├── server/                   # bedrockrs_server - Server implementation
│       └── shared/                   # bedrockrs_shared - Shared types
├── resources/                        # Mappings, languages (from Geyser)
└── tools/
    └── protocol-gen/                 # Protocol generation wrapper
```

## Running

```bash
# Build all crates
cargo build --workspace

# Run standalone
cargo run -p geyserite-standalone -- --config config.yml

# Run with debug logging
RUST_LOG=debug cargo run -p geyserite-standalone

# Run tests
cargo test --workspace

# Generate protocol code from Mojang JSON
cargo run -p geyserite-codegen -- generate \
    --input ../mojang-protocol-docs-eval/json \
    --output ./generated
```

## Porting Guidelines

### File Header Convention

When porting a Java file, add this header to the Rust file:

```rust
//! Short description of the module
//!
//! Ported from: org/geysermc/geyser/path/to/File.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/path/to/File.java
//!
//! Geyser commit: <hash> (only if significantly diverged)
```

### Java → Rust Pattern Translations

| Java Pattern | Rust Equivalent | Example |
|--------------|-----------------|---------|
| Singleton (`getInstance()`) | `once_cell::sync::OnceCell` | `Geyser::instance()` |
| Shared mutable state | `Arc<T>` + `parking_lot::RwLock<Field>` | Session fields |
| `@Annotation(X.class)` | `inventory` crate + proc macros | Translator registration |
| Class inheritance | Composition with traits | Entity hierarchy |
| `Map<Class<?>, T>` | `HashMap<TypeId, T>` | Translator registry |
| Interface | `trait` | `GeyserBootstrap`, `PacketTranslator` |
| `null` | `Option<T>` | Optional fields |
| Exceptions | `Result<T, E>` + `thiserror` | All fallible operations |
| `synchronized` | `parking_lot::Mutex` or `RwLock` | Thread-safe access |
| Getters/Setters | Direct field access or methods | Prefer direct access |
| `final` fields | Immutable by default | Regular `let` bindings |

### Translator Porting

Translators are the bulk of the work. Pattern:

**Java:**
```java
@Translator(packet = TextPacket.class)
public class BedrockTextTranslator extends PacketTranslator<TextPacket> {
    @Override
    public void translate(GeyserSession session, TextPacket packet) {
        String message = packet.getMessage();
        if (message.startsWith("/")) {
            session.sendCommand(message.substring(1));
        } else {
            session.sendChat(message);
        }
    }
}
```

**Rust:**
```rust
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockTextTranslator.java

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrockrs_proto::packets::TextPacket;

pub struct BedrockTextTranslator;

impl PacketTranslator<TextPacket> for BedrockTextTranslator {
    fn translate(&self, session: &GeyserSession, packet: TextPacket) {
        let message = packet.message();
        if message.starts_with('/') {
            session.send_command(&message[1..]);
        } else {
            session.send_chat(message);
        }
    }
}
```

## Porting Status

### Phase 1: Foundation ✅
- [x] Workspace structure
- [x] geyserite-api crate
- [x] geyserite-core skeleton
- [x] geyserite-standalone CLI
- [x] GeyserBootstrap trait
- [x] Geyser singleton
- [x] bedrock-rs fork integrated into monorepo

### Phase 2: Network Layer ✅
- [x] GeyserServer - Bedrock listener (uses bedrockrs_proto::Listener)
- [x] UpstreamSession - Bedrock client connection wrapper
- [x] Protocol version handling (v662-v786 supported)
- [x] GeyserSession integrated with UpstreamSession
- [x] PacketHandler - login flow state machine
- [x] SessionManager - connection tracking, rate limiting, XUID lookup
- [x] ConnectionHandler - spawns session tasks, packet receive loop
- [x] Geyser::start() - wires up server + handler + accept loop
- [x] Java protocol client (geyserite-protocol-java crate)
- [x] DownstreamSession - Java server connection wrapper
- [x] GeyserSession integrated with DownstreamSession

### Phase 3: Registries (In Progress)
- [x] Registry infrastructure (MappedRegistry, ListRegistry, VersionedRegistry)
- [x] Common types (BlockMapping, ItemMapping, SoundMapping, etc.)
- [x] Block registry skeleton
- [x] Item registry skeleton
- [x] Entity registry skeleton
- [x] Sound registry skeleton
- [x] Main Registries coordinator
- [ ] Load actual mapping data from JSON resources

### Phase 4: Translators (In Progress)
- [x] Translator infrastructure (PacketTranslator trait, TranslatorRegistry)
- [x] Message translation utilities (text module)
- [x] BedrockTextTranslator - first Bedrock→Java translator
- [ ] Login translators (0/5)
- [ ] Movement translators (0/10)
- [ ] Chunk translators (0/8)
- [ ] Entity translators (0/50)
- [ ] Inventory translators (0/22)
- [ ] Remaining (0/60)

### Phase 5: Full Feature Parity
- [ ] Microsoft authentication
- [ ] Skins
- [ ] Commands
- [ ] Scoreboard
- [ ] Boss bar

## File Mapping Table

| Java File | Rust Module | Status |
|-----------|-------------|--------|
| `GeyserImpl.java` | `geyserite_core::geyser` | ✅ With server startup |
| `GeyserBootstrap.java` | `geyserite_core::bootstrap` | ✅ Done |
| `GeyserStandaloneBootstrap.java` | `geyserite_standalone::bootstrap` | ✅ Done |
| `GeyserSession.java` | `geyserite_core::session::session` | ✅ With upstream |
| `SessionManager.java` | `geyserite_core::session::manager` | ✅ Done |
| `ChunkCache.java` | `geyserite_core::session::cache::chunk_cache` | ✅ Skeleton |
| `EntityCache.java` | `geyserite_core::session::cache::entity_cache` | ✅ Skeleton |
| `GeyserEventBus.java` | `geyserite_core::event` | ✅ Done |
| `PacketTranslator.java` | `geyserite_core::translator` | ✅ Skeleton |
| `GeyserServer.java` | `geyserite_core::network::server` | ✅ Done |
| `UpstreamSession.java` | `geyserite_core::network::upstream` | ✅ Done |
| `GameProtocol.java` | `geyserite_core::network::protocol` | ✅ Done |
| `UpstreamPacketHandler.java` | `geyserite_core::network::handler` | ✅ Login flow |
| `GeyserServerInitializer.java` | `geyserite_core::network::connection_handler` | ✅ Done |
| `DownstreamSession.java` | `geyserite_core::network::downstream` | ✅ Done |
| MCProtocolLib (Java protocol) | `geyserite_protocol_java` | ✅ Basic structure |
| `Registries.java` | `geyserite_core::registry::registries` | ✅ Skeleton |
| `BlockRegistries.java` | `geyserite_core::registry::block` | ✅ Skeleton |
| `type/ItemMapping.java` | `geyserite_core::registry::types` | ✅ Skeleton |
| `type/BlockMapping.java` | `geyserite_core::registry::types` | ✅ Skeleton |
| `type/SoundMapping.java` | `geyserite_core::registry::types` | ✅ Skeleton |
| Entity definitions | `geyserite_core::registry::entity` | ✅ Skeleton |
| `translator/text/MessageTranslator.java` | `geyserite_core::translator::text` | ✅ Basic |
| `BedrockTextTranslator.java` | `geyserite_core::translator::protocol::bedrock::text` | ✅ Done |

## Upstream Sync Process

When syncing with upstream Geyser changes:

1. **Check for new commits:**
   ```bash
   cd ../Geyser
   git fetch origin
   git log --oneline HEAD..origin/master
   ```

2. **Identify changed files:**
   ```bash
   git diff --name-only HEAD origin/master
   ```

3. **For each changed Java file:**
   - Find corresponding Rust module in mapping table
   - Review the Java changes
   - Port changes following established patterns
   - Update mapping table status

4. **For protocol updates:**
   ```bash
   # Pull latest Mojang docs
   cd ../mojang-protocol-docs-eval
   git pull

   # Regenerate protocol code
   cd ../geyserite
   cargo run -p geyserite-codegen -- generate \
       --input ../mojang-protocol-docs-eval/json \
       --output ./generated
   ```

5. **Test and commit:**
   ```bash
   cargo test --workspace
   cargo clippy --workspace
   git add -A
   git commit -m "Sync with Geyser upstream <commit>"
   ```

## Protocol Libraries

### Bedrock Protocol (bedrock-rs fork)

The bedrock-rs crates have been forked into `crates/bedrock/` for full control:

| Crate | Description |
|-------|-------------|
| `bedrockrs_proto` | Main protocol: packets, codec, connection handling |
| `bedrockrs_proto_core` | Protocol primitives: varint, encoding traits |
| `bedrockrs_shared` | Shared types between crates |
| `bedrockrs_core` | Core Minecraft types (Vec3, BlockPos, etc.) |
| `bedrockrs_macros` | Proc macros for packet/protocol derivation |
| `bedrockrs_addon` | Add-on/resource pack parsing |
| `bedrockrs_form` | Bedrock forms/dialogs |
| `bedrockrs_level` | LevelDB world access |
| `bedrockrs_server` | Server-side connection handling |
| `nbtx` | NBT serialization (from nbtx repo) |

**Fork rationale:**
- Upstream bedrock-rs becoming unmaintained
- Missing protocol versions (v800-v898)
- Need tight control for geyserite-specific modifications
- Eliminates external git dependency issues

**Upstream sources:**
- bedrock-rs: https://github.com/bedrock-crustaceans/bedrock-rs
- nbtx: https://github.com/bedrock-crustaceans/nbtx

**Supported versions:** v662-v786 (1.20.70-1.21.70)
**Missing versions:** v800, v818, v819, v827, v844, v859, v860, v898

### Java Protocol
- **Reference:** https://github.com/GeyserMC/MCProtocolLib
- **Status:** Custom implementation needed (geyserite-protocol-java)

### Protocol Codegen
- **Source:** https://github.com/Mojang/bedrock-protocol-docs
- **Format:** JSON Schema for 168 packet types
- **Tool:** geyserite-codegen

## Maintaining the bedrock-rs Fork

### Syncing with Upstream

When bedrock-rs upstream has useful changes:

```bash
# Add upstream remote (one-time)
cd crates/bedrock/proto
git remote add upstream https://github.com/bedrock-crustaceans/bedrock-rs.git

# Fetch and review changes
git fetch upstream
git log --oneline HEAD..upstream/main -- crates/proto

# Cherry-pick specific commits if needed
git cherry-pick <commit-hash>
```

### Adding New Protocol Versions

1. **Check Mojang docs:**
   ```bash
   cd ../mojang-protocol-docs-eval
   git pull
   ls -la json/  # Check for new version folders
   ```

2. **Generate packet definitions:**
   ```bash
   cargo run -p geyserite-codegen -- generate \
       --version v898 \
       --input ../mojang-protocol-docs-eval/json \
       --output crates/bedrock/proto/src/version/v898
   ```

3. **Add version module:**
   Edit `crates/bedrock/proto/src/version/mod.rs` to include new version.

4. **Test compilation:**
   ```bash
   cargo check -p bedrockrs_proto
   ```

### Protocol Crate Dependencies

```
bedrockrs_proto
├── bedrockrs_proto_core
│   ├── bedrockrs_macros
│   └── nbtx
├── bedrockrs_shared
├── bedrockrs_addon
└── rak-rs (external - RakNet)

bedrockrs_level
├── bedrockrs_core
├── bedrockrs_shared
└── nbtx
```

## Key Dependencies

```toml
# Async runtime
tokio = "1.35"

# Synchronization & concurrency
parking_lot = "0.12"     # Fast mutexes/rwlocks
dashmap = "6.0"          # Concurrent HashMap

# Serialization
serde = "1.0"
serde_json = "1.0"
serde_yaml = "0.9"
valence_nbt = "0.8"      # NBT parsing (stable Rust, replaces simdnbt)

# Logging
tracing = "0.1"
tracing-subscriber = "0.3"

# CLI
clap = "4.4"

# Error handling
thiserror = "1.0"
anyhow = "1.0"

# Utilities
uuid = "1.6"
bytes = "1.5"
async-trait = "0.1"
once_cell = "1.19"
futures = "0.3"

# Bedrock networking (via forked bedrockrs_proto)
rak-rs = "0.3"           # RakNet UDP protocol
```

## Reference Repositories

These repos are cloned locally for reference:

| Repo | Path | Purpose |
|------|------|---------|
| Geyser | `../Geyser/` | Original Java codebase - port source |
| bedrock-rs (original) | `../bedrock-rs-eval/` | Upstream reference for fork |
| CloudburstMC/Protocol | `../cloudburst-protocol-eval/` | Java Bedrock protocol reference |
| rust-raknet | `../rust-raknet-eval/` | RakNet implementation reference |
| Mojang bedrock-protocol-docs | `../mojang-protocol-docs-eval/` | Official packet JSON schemas for codegen |

**Note:** bedrock-rs has been forked into `crates/bedrock/` - the eval copy is kept for upstream comparison.

## Common Issues

### Issue: bedrock-rs missing protocol versions
**Solution:** Use geyserite-codegen to generate missing packet definitions from Mojang JSON schemas.

### Issue: bedrock-rs git dependency failures
**Solution:** All bedrock-rs dependencies are now local paths in the monorepo (`crates/bedrock/`). No external git dependencies.

### Issue: simdnbt requires nightly Rust
**Solution:** Using `valence_nbt` instead, which works on stable Rust.

### Issue: Java inheritance → Rust
**Solution:** Use composition. Each entity type contains `EntityBase` struct plus trait impls.

### Issue: Shared mutable session state
**Solution:** Fine-grained locking with `parking_lot::RwLock` per cache/field.

### Issue: Event loop execution
**Solution:** Use tokio channels to queue operations on session's event loop.

### Issue: bedrock-rs warnings during build
**Solution:** Known issue - upstream has unused imports and ambiguous re-exports. Can clean up gradually or suppress with `#[allow(...)]`.

## Resources

- [Bedrock Protocol Wiki](https://wiki.vg/Bedrock_Protocol)
- [Java Protocol Wiki](https://wiki.vg/Protocol)
- [RakNet Specification](http://www.jenkinssoftware.com/raknet/manual/systemoverview.html)
- [Geyser Documentation](https://wiki.geysermc.org/)
- [bedrock-rs Docs](https://github.com/bedrock-crustaceans/bedrock-rs)
