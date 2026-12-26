# geyserite-protocol-java Development Guide

Rust port of MCProtocolLib - Java Edition protocol implementation.

## Architecture Overview

```
┌─────────────────────────────────────────────────────────────┐
│                        ProtocolCodec                         │
│  ┌─────────────┐ ┌─────────────┐ ┌─────────────────────────┐│
│  │  Handshake  │ │    Login    │ │          Game           ││
│  │  Registry   │ │   Registry  │ │        Registry         ││
│  └─────────────┘ └─────────────┘ └─────────────────────────┘│
└─────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────┐
│                      PacketCodec                             │
│  [Length VarInt] [Packet ID VarInt] [Packet Data...]        │
│  Optional: zlib compression, AES/CFB8 encryption            │
└─────────────────────────────────────────────────────────────┘
```

## Key Difference from Bedrock

| Aspect | Java Protocol | Bedrock Protocol |
|--------|--------------|------------------|
| **Packet IDs** | Registration order (no ID in struct) | `#[packet(id = N)]` and the list in `codec/packets.rs` |
| **Version handling** | New codec per version | `#[since(N)]`/`#[until(N)]` per field |
| **Wire format** | Consistent across versions | Differs between versions |
| **Transport** | TCP | UDP via RakNet |
| **States** | Handshake→Login→Config→Game | No formal states |

## File Structure

```
src/
├── lib.rs                  # Crate entry point
├── packet.rs               # RawPacket, VarInt utilities
├── registry.rs             # MinecraftPacket trait, PacketRegistry
├── protocol_codec.rs       # ProtocolCodec with state-based registries
├── minecraft_codec.rs      # MINECRAFT_CODEC with the version and all packets in order
├── codec.rs                # Low-level framing, compression, encryption
├── crypt.rs                # Keys of an encrypted connection
├── state.rs                # ProtocolState enum
├── client_login.rs         # What the client answers during the login
├── nesting.rs, memory.rs   # Limits for nested data, and for packets that would need too much memory
├── inflate.rs              # Decompression that connections share
├── interner.rs             # Values that many players have in common
├── error.rs                # Error types
├── java_vectors.rs         # Tests with bytes that MCProtocolLib wrote
├── packets/
│   ├── handshake.rs, status.rs, login.rs   # Packets before the game
│   ├── plain.rs            # Packets that are just a row of fields (`packet!` macro)
│   ├── wire.rs             # How those fields look in bytes
│   ├── clientbound.rs      # Other packets from server to client
│   ├── serverbound.rs      # Other packets from client to server
│   ├── common.rs           # Types that both directions use
│   ├── debug.rs            # Packets for debug renderers
│   └── byte_tests.rs       # Tests with bytes that were written by hand from the Java sources
└── data/                   # Chunks, item components, texts, particles, recipes and more
```

## Adding a New Packet

### Step 1: Find the MCProtocolLib packet

```bash
# The submodule can be older than the revision that Geyser declares, which `bun run sync:status` in
# tools/port-analyzer names. Read that one with `git show`.
# Find packet definition
find upstream/GeyserMC/MCProtocolLib -name "Clientbound*Packet.java" | head -20

# Check packet registration order in MinecraftCodec.java
grep -n "registerClientboundPacket" upstream/GeyserMC/MCProtocolLib/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/codec/MinecraftCodec.java
```

### Step 2: Write the packet

Most packets are just a row of fields. Add those to a `packet!` block in `packets/plain.rs`, which writes the reader and
the writer, so both have the same order:

```rust
packet! {
    struct ClientboundCommandSuggestionsPacket {
        transaction_id: VarInt,
        start: VarInt,
        length: VarInt,
        suggestions: List<CommandSuggestion>,
    }
}
```

The types are formats from `packets/wire.rs`, such as `Text<128>`, `Nullable<Component>` or `List<Long>`. A new format is an
`impl Wire`. If fields depend on others, write an `impl MinecraftPacket` in `packets/clientbound.rs` or
`packets/serverbound.rs`, with the functions of `packet.rs`: `read_varint(buf)?`, `write_string(buf, &self.name)`. Take
the limits of texts and lists from Java, and never read with a method of `bytes` that panics: `try_get_f32()?`, not
`get_f32()`.

**Important:** No packet ID field - IDs are assigned by registration order.

### Step 3: Register in minecraft_codec.rs

Put it where `MinecraftCodec.java` has it. Every packet is registered, so none is left out before it:

```rust
fn game_state_registry() -> MinecraftPacketRegistryBuilder {
    MinecraftPacketRegistryBuilder::new()
        .register_clientbound::<ClientboundDelimiterPacket>()     // ID 0
        .register_clientbound::<ClientboundAddEntityPacket>()     // ID 1
        .register_clientbound::<ClientboundAddEntityMotionPacket>() // ID 2
        // ... find correct position
        .register_clientbound::<ClientboundExamplePacket>()       // ID N
        // ...
}
```

### Step 4: Export in packets/mod.rs

```rust
pub use clientbound::ClientboundExamplePacket;
```

## Packet ID Mapping

Packet IDs are **NOT** stored in packet structs. They're determined by registration order in `minecraft_codec.rs`.

**MCProtocolLib approach:**
```java
// MinecraftCodec.java - registers ALL ~140 packets sequentially
.registerClientboundPacket(ClientboundDelimiterPacket.class, ...)  // ID 0
.registerClientboundPacket(ClientboundAddEntityPacket.class, ...)   // ID 1
```

**Our approach is the same:**
```rust
MinecraftPacketRegistryBuilder::new()
    .register_clientbound::<ClientboundDelimiterPacket>()  // ID 0
    .register_clientbound::<ClientboundAddEntityPacket>()  // ID 1
```

## Protocol States

```rust
pub enum ProtocolState {
    Handshake,     // Initial state
    Status,        // Server list ping
    Login,         // Authentication
    Configuration, // Resource packs, registries (1.20.2+)
    Game,          // Main gameplay
}
```

Each state has its own `PacketRegistry` with different packets.

## Wire Format

### Uncompressed
```
[Packet Length (VarInt)] [Packet ID (VarInt)] [Packet Data...]
```

### Compressed (when above threshold)
```
[Packet Length (VarInt)] [Data Length (VarInt)] [Compressed Data...]
```

Where Data Length = 0 means uncompressed, > 0 means original size before compression.

## Version

`PROTOCOL_VERSION` and `MINECRAFT_VERSION` in `minecraft_codec.rs` name the version. It must be the
one of the MCProtocolLib revision that Geyser declares, and a Java server for tests needs the same
one. Do not downgrade it for older servers.

## Reference

**MCProtocolLib sources:**
```
upstream/GeyserMC/MCProtocolLib/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/
├── codec/MinecraftCodec.java      # Packet registration
├── codec/MinecraftPacket.java     # Packet interface
├── packet/ingame/clientbound/     # Clientbound packets
└── packet/ingame/serverbound/     # Serverbound packets
```

MCProtocolLib is on GitHub: https://github.com/GeyserMC/MCProtocolLib
