# geyserite-protocol-java Development Guide

Rust port of MCProtocolLib - Java Edition protocol implementation.

## Architecture Overview

```
┌─────────────────────────────────────────────────────────────┐
│                    ProtocolCodec (v774)                      │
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
| **Packet IDs** | Registration order (no ID in struct) | Hardcoded `#[packet(id = N)]` |
| **Version handling** | New codec per version | `#[since(N)]`/`#[until(N)]` per field |
| **Wire format** | Consistent across versions | Version-dependent (Tier 1/2/3) |
| **Transport** | TCP | UDP via RakNet |
| **States** | Handshake→Login→Config→Game | No formal states |

## File Structure

```
src/
├── lib.rs                  # Crate entry point
├── packet.rs               # RawPacket, VarInt utilities
├── registry.rs             # MinecraftPacket trait, PacketRegistry
├── protocol_codec.rs       # ProtocolCodec with state-based registries
├── minecraft_codec.rs      # MINECRAFT_CODEC for v774 (1.21.11)
├── codec.rs                # Low-level framing, compression, encryption
├── state.rs                # ProtocolState enum
├── client.rs               # JavaClient for TCP connections
├── error.rs                # Error types
├── packets/
│   ├── mod.rs
│   ├── clientbound.rs      # Server→Client packets
│   └── serverbound.rs      # Client→Server packets
└── data/
    ├── mod.rs
    ├── chunk.rs            # Chunk data types
    ├── component.rs        # Text components
    ├── effect.rs           # Status effects
    └── resource.rs         # Resource locations
```

## Adding a New Packet

### Step 1: Find the MCProtocolLib packet

```bash
# Find packet definition
find ../mcprotocollib-eval -name "Clientbound*Packet.java" | head -20

# Check packet registration order in MinecraftCodec.java
grep -n "registerClientboundPacket" ../mcprotocollib-eval/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/codec/MinecraftCodec.java
```

### Step 2: Create packet struct in packets/clientbound.rs

```rust
/// Ported from: ClientboundExamplePacket.java
#[derive(Debug, Clone)]
pub struct ClientboundExamplePacket {
    pub some_field: i32,
    pub some_string: String,
}

impl MinecraftPacket for ClientboundExamplePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.write_var_int(self.some_field);
        buf.write_string(&self.some_string);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            some_field: buf.read_var_int()?,
            some_string: buf.read_string(32767)?,
        })
    }
}
```

**Important:** No packet ID field - IDs are assigned by registration order.

### Step 3: Register in minecraft_codec.rs

Find the correct position by counting from ID 0:

```rust
fn game_state_registry() -> PacketRegistry {
    MinecraftPacketRegistryBuilder::new()
        .skip_clientbound(1)  // ID 0: Delimiter (skip)
        .register_clientbound::<ClientboundAddEntityPacket>()     // ID 1
        .register_clientbound::<ClientboundAnimatePacket>()       // ID 2
        // ... find correct position
        .register_clientbound::<ClientboundExamplePacket>()       // ID N
        // ...
        .build()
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

**Our approach (better for partial implementation):**
```rust
MinecraftPacketRegistryBuilder::new()
    .skip_clientbound(1)  // Skip ID 0
    .register_clientbound::<ClientboundAddEntityPacket>()  // ID 1
    .skip_clientbound(5)  // Skip IDs 2-6
    .register_clientbound::<SomeOtherPacket>()  // ID 7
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

## Current Status

### Implemented
- **Protocol version:** 774 (Minecraft 1.21.11)
- **Clientbound packets:** ~69 of ~140
- **Core systems:** Registry, codec, framing, compression stubs

### Testing Requirements
- **Java server:** Must run Minecraft 1.21.11 (Paper/Spigot) to match protocol 774
- The protocol version must match what Java Geyser supports - do NOT downgrade for compatibility with older servers

### TODO
- [ ] Serverbound packets
- [ ] Handshake/Login/Config states
- [ ] Encryption (AES/CFB8)
- [ ] Full compression support
- [ ] Chunk data parsing
- [ ] Entity metadata

## Reference

**MCProtocolLib sources:**
```
../mcprotocollib-eval/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/
├── codec/MinecraftCodec.java      # Packet registration
├── codec/MinecraftPacket.java     # Packet interface
├── packet/ingame/clientbound/     # Clientbound packets
└── packet/ingame/serverbound/     # Serverbound packets
```

**Protocol documentation:**
- https://wiki.vg/Protocol
- https://github.com/GeyserMC/MCProtocolLib
