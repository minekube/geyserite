//! Prototype: Enum-based packet approach
//!
//! This demonstrates a more idiomatic Rust design using:
//! - Enum for packets (no trait objects, no downcasting)
//! - Function pointers for serializers (cheap, copyable)
//! - Struct update syntax for version inheritance
//! - Pattern matching for dispatch
//!
//! Run with: cargo run --example enum_approach

use bytes::{Buf, BufMut, Bytes, BytesMut};

// ============================================================================
// Packets as plain structs
// ============================================================================

#[derive(Debug, Clone, Default)]
pub struct TextPacket {
    pub text_type: u8,
    pub message: String,
    pub source_name: String,
}

#[derive(Debug, Clone, Default)]
pub struct AnimatePacket {
    pub action: u8,
    pub runtime_entity_id: u64,
    pub rowing_time: f32,
    pub data: f32, // Added in v859
}

#[derive(Debug, Clone, Default)]
pub struct SetTitlePacket {
    pub title_type: u8,
    pub text: String,
    pub fade_in: i32,
    pub stay: i32,
    pub fade_out: i32,
}

// ============================================================================
// Packet enum - all packets in one type, pattern matchable
// ============================================================================

#[derive(Debug, Clone)]
pub enum BedrockPacket {
    Text(TextPacket),
    Animate(AnimatePacket),
    SetTitle(SetTitlePacket),
    // Add more variants as needed...
}

impl BedrockPacket {
    /// Get packet ID
    pub fn id(&self) -> u32 {
        match self {
            BedrockPacket::Text(_) => 9,
            BedrockPacket::Animate(_) => 44,
            BedrockPacket::SetTitle(_) => 88,
        }
    }
}

// ============================================================================
// Serializer function types (cheap, Copy, no allocations)
// ============================================================================

type TextSerializer = fn(&mut BytesMut, &TextPacket);
type TextDeserializer = fn(&mut Bytes) -> TextPacket;

type AnimateSerializer = fn(&mut BytesMut, &AnimatePacket);
type AnimateDeserializer = fn(&mut Bytes) -> AnimatePacket;

type SetTitleSerializer = fn(&mut BytesMut, &SetTitlePacket);
type SetTitleDeserializer = fn(&mut Bytes) -> SetTitlePacket;

// ============================================================================
// v291 Serializers
// ============================================================================

fn serialize_text_v291(buf: &mut BytesMut, packet: &TextPacket) {
    buf.put_u8(packet.text_type);
    write_string(buf, &packet.message);
    write_string(buf, &packet.source_name);
}

fn deserialize_text_v291(buf: &mut Bytes) -> TextPacket {
    TextPacket {
        text_type: buf.get_u8(),
        message: read_string(buf),
        source_name: read_string(buf),
    }
}

fn serialize_animate_v291(buf: &mut BytesMut, packet: &AnimatePacket) {
    write_var_int(buf, packet.action as i32);
    write_var_long(buf, packet.runtime_entity_id);
    // v291: rowing_time only for row actions
    if packet.action == 128 || packet.action == 129 {
        buf.put_f32_le(packet.rowing_time);
    }
}

fn deserialize_animate_v291(buf: &mut Bytes) -> AnimatePacket {
    let action = read_var_int(buf) as u8;
    let runtime_entity_id = read_var_long(buf);
    let rowing_time = if action == 128 || action == 129 {
        buf.get_f32_le()
    } else {
        0.0
    };
    AnimatePacket {
        action,
        runtime_entity_id,
        rowing_time,
        data: 0.0, // Not in v291
    }
}

fn serialize_set_title_v291(buf: &mut BytesMut, packet: &SetTitlePacket) {
    write_var_int(buf, packet.title_type as i32);
    write_string(buf, &packet.text);
    write_var_int(buf, packet.fade_in);
    write_var_int(buf, packet.stay);
    write_var_int(buf, packet.fade_out);
}

fn deserialize_set_title_v291(buf: &mut Bytes) -> SetTitlePacket {
    SetTitlePacket {
        title_type: read_var_int(buf) as u8,
        text: read_string(buf),
        fade_in: read_var_int(buf),
        stay: read_var_int(buf),
        fade_out: read_var_int(buf),
    }
}

// ============================================================================
// v859 Serializers (only override what changed)
// ============================================================================

fn serialize_animate_v859(buf: &mut BytesMut, packet: &AnimatePacket) {
    write_var_int(buf, packet.action as i32);
    write_var_long(buf, packet.runtime_entity_id);
    buf.put_f32_le(packet.data); // NEW in v859
    if packet.action == 128 || packet.action == 129 {
        buf.put_f32_le(packet.rowing_time);
    }
}

fn deserialize_animate_v859(buf: &mut Bytes) -> AnimatePacket {
    let action = read_var_int(buf) as u8;
    let runtime_entity_id = read_var_long(buf);
    let data = buf.get_f32_le(); // NEW in v859
    let rowing_time = if action == 128 || action == 129 {
        buf.get_f32_le()
    } else {
        0.0
    };
    AnimatePacket {
        action,
        runtime_entity_id,
        rowing_time,
        data,
    }
}

// ============================================================================
// Codec - holds version-specific function pointers
// ============================================================================

#[derive(Clone, Copy)]
pub struct BedrockCodec {
    pub version: i32,
    pub minecraft_version: &'static str,

    // Serializers (function pointers are Copy, cheap)
    text_ser: TextSerializer,
    text_de: TextDeserializer,
    animate_ser: AnimateSerializer,
    animate_de: AnimateDeserializer,
    set_title_ser: SetTitleSerializer,
    set_title_de: SetTitleDeserializer,
}

impl BedrockCodec {
    /// Base v291 codec
    pub const V291: Self = Self {
        version: 291,
        minecraft_version: "1.7.0",
        text_ser: serialize_text_v291,
        text_de: deserialize_text_v291,
        animate_ser: serialize_animate_v291,
        animate_de: deserialize_animate_v291,
        set_title_ser: serialize_set_title_v291,
        set_title_de: deserialize_set_title_v291,
    };

    /// v859 inherits from v291, only overrides animate
    pub const V859: Self = Self {
        version: 859,
        minecraft_version: "1.21.120",
        // Override only what changed
        animate_ser: serialize_animate_v859,
        animate_de: deserialize_animate_v859,
        // Inherit the rest using struct update syntax
        ..Self::V291
    };

    /// Serialize any packet
    pub fn serialize(&self, buf: &mut BytesMut, packet: &BedrockPacket) {
        match packet {
            BedrockPacket::Text(p) => (self.text_ser)(buf, p),
            BedrockPacket::Animate(p) => (self.animate_ser)(buf, p),
            BedrockPacket::SetTitle(p) => (self.set_title_ser)(buf, p),
        }
    }

    /// Deserialize by packet ID
    pub fn deserialize(&self, buf: &mut Bytes, packet_id: u32) -> Option<BedrockPacket> {
        match packet_id {
            9 => Some(BedrockPacket::Text((self.text_de)(buf))),
            44 => Some(BedrockPacket::Animate((self.animate_de)(buf))),
            88 => Some(BedrockPacket::SetTitle((self.set_title_de)(buf))),
            _ => None,
        }
    }
}

// ============================================================================
// Helper functions (simplified)
// ============================================================================

fn write_var_int(buf: &mut BytesMut, mut value: i32) {
    let mut unsigned = ((value << 1) ^ (value >> 31)) as u32;
    loop {
        let mut byte = (unsigned & 0x7F) as u8;
        unsigned >>= 7;
        if unsigned != 0 {
            byte |= 0x80;
        }
        buf.put_u8(byte);
        if unsigned == 0 {
            break;
        }
    }
}

fn read_var_int(buf: &mut Bytes) -> i32 {
    let mut value: u32 = 0;
    let mut shift = 0;
    loop {
        let byte = buf.get_u8();
        value |= ((byte & 0x7F) as u32) << shift;
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
    }
    ((value >> 1) as i32) ^ (-((value & 1) as i32))
}

fn write_var_long(buf: &mut BytesMut, mut value: u64) {
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        buf.put_u8(byte);
        if value == 0 {
            break;
        }
    }
}

fn read_var_long(buf: &mut Bytes) -> u64 {
    let mut value: u64 = 0;
    let mut shift = 0;
    loop {
        let byte = buf.get_u8();
        value |= ((byte & 0x7F) as u64) << shift;
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
    }
    value
}

fn write_string(buf: &mut BytesMut, s: &str) {
    write_var_int(buf, s.len() as i32);
    buf.put_slice(s.as_bytes());
}

fn read_string(buf: &mut Bytes) -> String {
    let len = read_var_int(buf) as usize;
    let bytes = buf.split_to(len);
    String::from_utf8(bytes.to_vec()).unwrap_or_default()
}

// ============================================================================
// Demo
// ============================================================================

fn main() {
    println!("=== Enum-based Bedrock Protocol Demo ===\n");

    // Create packets
    let text = BedrockPacket::Text(TextPacket {
        text_type: 1,
        message: "Hello, world!".into(),
        source_name: "Player1".into(),
    });

    let animate = BedrockPacket::Animate(AnimatePacket {
        action: 1, // SwingArm
        runtime_entity_id: 12345,
        rowing_time: 0.0,
        data: 2.5,
    });

    // Test v291
    println!("--- v291 ---");
    let codec = BedrockCodec::V291;
    println!("Version: {} ({})", codec.version, codec.minecraft_version);

    let mut buf = BytesMut::new();
    codec.serialize(&mut buf, &text);
    println!("TextPacket serialized: {} bytes", buf.len());

    buf.clear();
    codec.serialize(&mut buf, &animate);
    println!("AnimatePacket serialized: {} bytes (no data field)", buf.len());
    let v291_animate_len = buf.len();

    // Test v859
    println!("\n--- v859 ---");
    let codec = BedrockCodec::V859;
    println!("Version: {} ({})", codec.version, codec.minecraft_version);

    buf.clear();
    codec.serialize(&mut buf, &animate);
    println!("AnimatePacket serialized: {} bytes (has data field)", buf.len());
    let v859_animate_len = buf.len();

    println!(
        "\nv859 AnimatePacket is {} bytes larger due to data field",
        v859_animate_len - v291_animate_len
    );

    // Roundtrip test
    println!("\n--- Roundtrip Test ---");
    buf.clear();
    codec.serialize(&mut buf, &animate);

    let mut read_buf = buf.freeze();
    let decoded = codec.deserialize(&mut read_buf, 44).unwrap();

    if let BedrockPacket::Animate(p) = decoded {
        println!("Decoded AnimatePacket:");
        println!("  action: {}", p.action);
        println!("  runtime_entity_id: {}", p.runtime_entity_id);
        println!("  data: {}", p.data);
    }

    // Pattern matching demo
    println!("\n--- Pattern Matching ---");
    let packets = vec![text, animate];
    for packet in &packets {
        match packet {
            BedrockPacket::Text(p) => println!("Text: {}", p.message),
            BedrockPacket::Animate(p) => println!("Animate: action={}", p.action),
            BedrockPacket::SetTitle(p) => println!("Title: {}", p.text),
        }
    }

    println!("\n=== Benefits of this approach ===");
    println!("✓ No trait objects or Box<dyn>  ");
    println!("✓ No runtime downcasting");
    println!("✓ Pattern matching exhaustiveness");
    println!("✓ Function pointers are Copy (cheap)");
    println!("✓ Codec is Copy (can be const)");
    println!("✓ Version inheritance via `..Self::V291`");
    println!("✓ Zero heap allocations for codec");
}
