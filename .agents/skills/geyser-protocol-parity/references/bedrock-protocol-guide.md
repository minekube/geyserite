# bedrock-protocol-rs Development Guide

Rust port of CloudburstMC/Protocol with a **3-tier serialization system**.

## CRITICAL: Port Parity Rule

**NEVER create simplified versions of packets.** Always do **exact port parity** with CloudburstMC/Protocol:

- Port ALL fields from the Java packet definition
- Implement ALL version-specific serialization logic from ALL serializer versions
- Match the exact wire format for every protocol version
- Include all conditional serialization based on flags/field values
- If a packet is complex, it must be ported in its full complexity

When porting a packet:
1. Read the packet definition (e.g., `PlayerAuthInputPacket.java`)
2. Read ALL serializer versions (e.g., `PlayerAuthInputSerializer_v388.java`, `_v428.java`, etc.)
3. Implement every field and every version-specific change
4. Do NOT skip fields or use raw bytes as placeholders for complex structures
5. **Add a round-trip test per version boundary the packet spans** - see "Adding a New Packet" Step 5 below. This repo's single-struct-plus-`#[since]`/`#[until]` model packs what Java expresses as N separate serializer classes into one place, which is less duplicative but means day-to-day verification (one connection at the latest protocol version) won't catch a regression in an older version's wire path unless a test exercises it directly.

## File Structure

```
src/
├── lib.rs
├── types/
│   ├── mod.rs
│   └── varint.rs               # VarInt, VarLong, string encoding
├── codec/
│   ├── mod.rs                  # Exports + lazy_static version codecs
│   ├── bedrock_codec.rs        # BedrockCodec, builder, packet registry
│   ├── helper.rs               # BedrockCodecHelper with protocol_version
│   ├── serializer.rs           # BedrockPacketSerializer + VersionedSerializer<T>
│   └── v291/mod.rs             # Version metadata only
└── packet/
    ├── mod.rs                  # Re-exports, BedrockPacket trait, VersionedPacket trait
    ├── play_status.rs          # Tier 1: #[wire(i32be)] for big-endian enum
    ├── set_title.rs            # Tier 1: #[since(N)] for version fields
    ├── camera_shake.rs         # Tier 1: #[since(428)] for shake_action
    ├── animate.rs              # Tier 2: Conditional rowing_time
    ├── adventure_settings.rs   # Tier 2: Complex bitfield flags
    ├── set_score.rs            # Tier 2: Conditional on action type
    ├── set_hud.rs              # Tier 2: Wire format changed in v786
    ├── command_request.rs      # Tier 2: CommandOriginData conditionals
    ├── text.rs                 # Tier 1 + Tier 3 override
    ├── text_v898.rs            # Tier 3: full override for v898+
    └── ... (~70 packet files)
```

**Naming convention:**
- `{packet}.rs` - Packet struct + serialization (macro or manual)
- `{packet}_v{version}.rs` - Tier 3 override for complete format rewrite

**Key design:** All packet-related code lives in `packet/`. Version codecs (`codec/v*/`) only hold metadata—no separate serializer files.

---

## Codec Architecture

Version-specific serialization is handled by `VersionedPacket` implementations, not separate serializer classes:

```rust
// codec/v291/mod.rs - just metadata, no serializers
pub fn create_codec() -> BedrockCodec {
    BedrockCodec::builder()
        .protocol_version(291)
        .minecraft_version("1.7.0")
        .helper(BedrockCodecHelper::new)
        // All packets use VersionedSerializer which delegates to VersionedPacket impl
        .register_packet::<TextPacket, _>(9, PacketRecipient::Both, VersionedSerializer::<TextPacket>::new())
        .register_packet::<AnimatePacket, _>(44, PacketRecipient::Both, VersionedSerializer::<AnimatePacket>::new())
        .build()
}
```

`VersionedSerializer<T>` bridges `VersionedPacket` to `BedrockPacketSerializer`:
- Gets protocol version from `BedrockCodecHelper`
- Calls `packet.serialize(buf, version)` or `T::deserialize(buf, version)`

---

## Using the Proc Macro

The `BedrockPacket` derive macro generates version-aware serialization.

```rust
use bedrock_protocol_macros::BedrockPacket;

#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 88, internal = true)]  // internal = true for in-crate packets
pub struct SetTitlePacket {
    #[wire(varint)]           // Enum as VarInt (default is u8)
    pub title_type: TitleType,
    pub text: String,
    pub fade_in_time: i32,    // i32 always uses VarInt
    pub stay_time: i32,
    pub fade_out_time: i32,
    #[since(448)]             // Only in v448+
    pub xuid: String,
    #[since(448)]
    pub platform_online_id: String,
    #[since(712)]
    pub filtered_title_text: String,
}
```

### Field Attributes

| Attribute | Description |
|-----------|-------------|
| `#[since(N)]` | Field only present from version N onwards |
| `#[until(N)]` | Field only present before version N |
| `#[wire(varint)]` | Serialize enum as VarInt instead of u8 |
| `#[wire(i32be)]` | Serialize enum as big-endian i32 (rare, e.g., PlayStatus) |
| `#[serializer_override(since = N, module = "...")]` | Tier 3 override |

### Wire Type Defaults

| Type | Wire Format | Notes |
|------|-------------|-------|
| `u8`, `i8` | Fixed byte | |
| `u16`, `i16`, `u32` | Little-endian | |
| **`i32`** | **VarInt** | Bedrock uses VarInt for most i32 |
| `u64`, `i64` | Little-endian | |
| `f32`, `f64` | Little-endian | |
| `bool` | u8 (0/1) | |
| `String` | VarInt length + UTF-8 | |
| `Vec<String>` | VarInt length + strings | |
| **Enums** | **u8 (default)** | Use `#[wire(varint)]` for VarInt |

---

## When to Use Manual VersionedPacket

The derive macro can't handle **conditional serialization based on field values**. Use manual implementation when:

- A field is only serialized for certain enum variants
- Serialization depends on runtime values, not just version

**Example: AnimatePacket** (rowing_time only for RowLeft/RowRight actions)

```rust
// packet/animate.rs - manual implementation
impl VersionedPacket for AnimatePacket {
    fn packet_id() -> u32 { 44 }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_var_int(self.action.to_id());
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // Version-based: data field added in v859
        if version >= 859 {
            buf.write_float_le(self.data);
        }

        // Conditional: rowing_time only for row actions (can't do with macro)
        if self.action.requires_rowing_time() {
            buf.write_float_le(self.rowing_time);
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Similar logic...
    }
}
```

---

## 3-Tier Serialization System

### Tier 1: Attribute-based (~80% of packets)
**Use when:** Fields only added/removed, no conditional logic.

```rust
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 88, internal = true)]
pub struct SetTitlePacket {
    #[wire(varint)]
    pub title_type: TitleType,
    pub text: String,
    #[since(448)]
    pub xuid: String,
    #[since(712)]
    pub filtered_title_text: String,
}
```

### Tier 2: Manual VersionedPacket (~15% of packets)
**Use when:** Conditional serialization based on field values.

See AnimatePacket example above.

### Tier 3: Full Override (~5% of packets)
**Use when:** Wire format completely restructured.

```rust
// packet/text.rs
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 9, internal = true)]
#[serializer_override(since = 898, module = "text_v898")]
pub struct TextPacket {
    pub text_type: TextType,
    // ...
}
```

```rust
// packet/text_v898.rs - completely different format
pub fn serialize(buf: &mut BytesMut, packet: &TextPacket, version: i32) -> Result<(), ProtocolError> {
    // v898 writes needs_translation FIRST, adds format_type byte, etc.
}

pub fn deserialize(buf: &mut Bytes, version: i32) -> Result<TextPacket, ProtocolError> {
    // Custom parsing
}
```

---

## Adding a New Packet

### Step 1: Check CloudburstMC
```bash
# Find all serializer versions
find ../cloudburst-protocol-eval -name "YourPacketSerializer*.java" | sort

# Check for conditional logic
grep -A 20 "serialize" ../cloudburst-protocol-eval/.../YourPacketSerializer_v291.java
```

### Step 2: Choose Approach
- Simple fields with `#[since]`/`#[until]` → **Derive macro (Tier 1)**
- Conditional serialization based on field values → **Manual VersionedPacket (Tier 2)**
- Complete format restructure in some version → **Tier 3 override**

### Step 3: Create File
```bash
touch src/packet/your_packet.rs

# If Tier 3 override needed:
touch src/packet/your_packet_v{version}.rs
```

### Step 4: Register in Codec
```rust
// codec/v291/mod.rs
.register_packet::<YourPacket, _>(ID, PacketRecipient::Both, VersionedSerializer::<YourPacket>::new())
```

### Step 5: Add a round-trip test per version boundary the packet spans

**This step is not optional when a packet has more than one `#[since]`/`#[until]`/Tier-3-override boundary.**

The single-struct-plus-attributes model here is less code than Java's one-serializer-class-per-version approach, but it means a field's behavior across many protocol versions is expressed in one place instead of N isolated files. A wrong `#[since(N)]` boundary, or a field that changed *type or meaning* (not just presence) getting handled as a Tier 1 attribute instead of a Tier 3 override, can silently break serialization for a whole range of versions at once - and this repo's day-to-day verification (`cargo test --workspace` plus `e2e/auto-client/converge.sh --mock`) only exercises one connection at roughly the *latest* supported protocol version. It will not catch a regression in an older version's wire path.

So: whenever a packet gets a new version boundary (a new `#[since(N)]`, `#[until(N)]`, or `#[serializer_override(since = N, ...)]`), add or extend a serialize/deserialize round-trip test that covers **each distinct version range** the packet now spans - not just the newest one. This matters most right now while the upstream protocol gap (`v924` -> `v2168+`) is being ported across several versions in sequence - each version jump is an opportunity to silently regress an earlier one if only the newest path gets exercised.

---

## Current Packets (70 of 106)

See `PACKETS_TO_PORT.md` for the full status. Examples of each tier:

### Tier 1 Examples (Derive Macro)

| Packet | ID | Notes |
|--------|-----|-------|
| PlayStatusPacket | 2 | `#[wire(i32be)]` for big-endian enum |
| SetTimePacket | 10 | Simple VarInt field |
| SetTitlePacket | 88 | `#[since(448)]`, `#[since(712)]` fields |
| CameraShakePacket | 159 | `#[since(428)]` for shake_action |
| RequestNetworkSettingsPacket | 193 | `#[wire(i32be)]` for protocol version |

### Tier 2 Examples (Manual VersionedPacket)

| Packet | ID | Why Manual |
|--------|-----|-----------|
| AnimatePacket | 44 | rowing_time only for RowLeft/RowRight actions |
| AdventureSettingsPacket | 55 | Complex bitfield encoding for flags |
| SetScorePacket | 108 | Conditional fields based on action type |
| SetHudPacket | 308 | Wire format changed in v786 (VarUInt→VarInt) |
| CommandRequestPacket | 77 | CommandOriginData conditional on origin type |

### Tier 3 Examples (Full Override)

| Packet | ID | Override Version |
|--------|-----|-----------------|
| TextPacket | 9 | v898 restructures field order, adds format_type |

---

## Reference

**CloudburstMC packet definitions:**
```
../cloudburst-protocol-eval/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/
```

**CloudburstMC serializers:**
```
../cloudburst-protocol-eval/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v*/serializer/
```

**Branch:** `3.0`
