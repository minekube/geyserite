//! Demonstration of the 3-tier serialization system using proc macros
//!
//! Run with: cargo run -p bedrock-protocol-rs --example macro_demo

// Note: For this demo, we use the internal types but skip the BedrockPacket trait
// since we're defining example packets that don't exist in BedrockPacketType enum.

use bytes::{Buf, BufMut, Bytes, BytesMut};

// =============================================================================
// Direct test of version-gated serialization (manual implementation for comparison)
// =============================================================================

/// Example Tier 1 packet - AnimatePacket
#[derive(Debug, Clone, Default)]
pub struct AnimatePacketDemo {
    pub action: i32,           // VarInt
    pub runtime_entity_id: u64, // VarLong
    pub data: f32,             // #[since(859)]
    pub rowing_time: f32,      // #[until(800)]
}

impl AnimatePacketDemo {
    pub const PACKET_ID: u32 = 44;

    /// Serialize this packet for the given protocol version
    pub fn serialize_versioned(&self, buf: &mut BytesMut, version: i32) {
        use bedrock_protocol_rs::types::VarIntWrite;

        // action (always)
        buf.write_var_int(self.action);

        // runtime_entity_id (always)
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // data - #[since(859)]
        if version >= 859 {
            buf.put_f32_le(self.data);
        }

        // rowing_time - #[until(800)]
        if version < 800 {
            buf.put_f32_le(self.rowing_time);
        }
    }

    /// Deserialize this packet for the given protocol version
    pub fn deserialize_versioned(buf: &mut Bytes, version: i32) -> Self {
        use bedrock_protocol_rs::types::VarIntRead;

        let action = buf.read_var_int().unwrap();
        let runtime_entity_id = buf.read_unsigned_var_long().unwrap();

        let data = if version >= 859 {
            buf.get_f32_le()
        } else {
            0.0
        };

        let rowing_time = if version < 800 {
            buf.get_f32_le()
        } else {
            0.0
        };

        Self {
            action,
            runtime_entity_id,
            data,
            rowing_time,
        }
    }
}

// =============================================================================
// Example Tier 2: Hook-based for middle insertions
// =============================================================================

/// Example Tier 2 packet - shows hook concept
#[derive(Debug, Clone, Default)]
pub struct StartGamePacketDemo {
    pub entity_id: u64,
    pub runtime_entity_id: u64,
    pub game_type: i32,
    // Hook point would be here
    pub level_seed: i64,
    pub server_name: String,
}

pub trait StartGamePacketHooks {
    /// Hook called before serializing the level_seed field.
    /// Default implementation does nothing - override to insert version-specific fields.
    fn hook_before_level_seed(_buf: &mut BytesMut, _packet: &StartGamePacketDemo, _version: i32) {}
    /// Hook called before deserializing the level_seed field.
    /// Default implementation does nothing - override to read version-specific fields.
    fn hook_before_level_seed_read(_buf: &mut Bytes, _version: i32) {}
}

pub struct StartGameDefaultHooks;
impl StartGamePacketHooks for StartGameDefaultHooks {}

pub struct StartGameHooksV827;
impl StartGamePacketHooks for StartGameHooksV827 {
    fn hook_before_level_seed(buf: &mut BytesMut, _: &StartGamePacketDemo, version: i32) {
        if version >= 827 {
            // Insert tick_death_systems_enabled before level_seed
            buf.put_u8(0); // false
        }
    }

    fn hook_before_level_seed_read(buf: &mut Bytes, version: i32) {
        if version >= 827 {
            // Skip the tick_death_systems_enabled byte
            let _ = buf.get_u8();
        }
    }
}

impl StartGamePacketDemo {
    pub const PACKET_ID: u32 = 11;

    pub fn serialize_versioned<H: StartGamePacketHooks>(&self, buf: &mut BytesMut, version: i32) {
        use bedrock_protocol_rs::types::VarIntWrite;

        buf.write_unsigned_var_long(self.entity_id);
        buf.write_unsigned_var_long(self.runtime_entity_id);
        buf.write_var_int(self.game_type);

        // Hook point: before level_seed
        H::hook_before_level_seed(buf, self, version);

        buf.put_i64_le(self.level_seed);
        buf.write_string(&self.server_name);
    }
}

// =============================================================================
// Main demo
// =============================================================================

fn main() {
    println!("=== 3-Tier Serialization Demo ===\n");

    // Test Tier 1: AnimatePacket with version gating
    demo_tier1();

    // Test Tier 2: StartGamePacket with hooks
    demo_tier2();

    println!("=== Demo Complete ===");
}

fn demo_tier1() {
    println!("--- TIER 1: Version-Gated Fields ---");
    println!("Packet ID: {}", AnimatePacketDemo::PACKET_ID);

    let packet = AnimatePacketDemo {
        action: 1,              // SwingArm
        runtime_entity_id: 12345,
        data: 2.5,
        rowing_time: 1.0,
    };

    // v291: has rowing_time, no data
    let mut buf = BytesMut::new();
    packet.serialize_versioned(&mut buf, 291);
    println!("v291: {} bytes (has rowing_time, no data)", buf.len());

    // v800: no rowing_time, no data
    buf.clear();
    packet.serialize_versioned(&mut buf, 800);
    println!("v800: {} bytes (no rowing_time, no data)", buf.len());

    // v859: has data, no rowing_time
    buf.clear();
    packet.serialize_versioned(&mut buf, 859);
    println!("v859: {} bytes (has data, no rowing_time)", buf.len());

    // Roundtrip test
    buf.clear();
    packet.serialize_versioned(&mut buf, 859);
    let mut read_buf = buf.freeze();
    let decoded = AnimatePacketDemo::deserialize_versioned(&mut read_buf, 859);
    println!("\nRoundtrip (v859):");
    println!("  action: {}", decoded.action);
    println!("  runtime_entity_id: {}", decoded.runtime_entity_id);
    println!("  data: {}", decoded.data);
    println!();
}

fn demo_tier2() {
    println!("--- TIER 2: Hook-Based Middle Insertion ---");
    println!("Packet ID: {}", StartGamePacketDemo::PACKET_ID);

    let packet = StartGamePacketDemo {
        entity_id: 1,
        runtime_entity_id: 1,
        game_type: 0,
        level_seed: 12345,
        server_name: "Test".into(),
    };

    // v800: no hook insertion
    let mut buf = BytesMut::new();
    packet.serialize_versioned::<StartGameDefaultHooks>(&mut buf, 800);
    println!("v800 (default hooks): {} bytes", buf.len());

    // v827: hook inserts 1 byte
    buf.clear();
    packet.serialize_versioned::<StartGameHooksV827>(&mut buf, 827);
    println!("v827 (custom hooks): {} bytes (+1 byte from hook)", buf.len());

    println!();
    println!("The hook pattern allows inserting version-specific fields");
    println!("in the MIDDLE of serialization without restructuring the packet.");
    println!();
}
