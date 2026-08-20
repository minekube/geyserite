//! Java block event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaBlockEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaBlockEventTranslator.java
//!
//! This translator handles block events like chest opening, bells ringing,
//! pistons extending/retracting, note blocks playing, etc.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet and types for java_handler
pub use geyserite_protocol_java::packets::{ClientboundBlockEventPacket, BlockPos};

/// Block IDs for block event interpretation (from MCProtocolLib)
///
/// These are global block-state registry IDs and shift whenever new blocks are added to a
/// Minecraft release - they are NOT tied to `ClientboundBlockEventPacket`'s wire shape (which
/// hasn't changed), just kept in sync with whatever block-state ID space the connected client's
/// protocol version uses. Renumbered for protocol 776 (26.2) - the copper chest and decorated
/// pot ranges shifted up (new block states inserted earlier in the registry between 26.1 and
/// 26.2); matches MCProtocolLib's `ClientboundBlockEventPacket` constants at commit `5b6f7a1c`
/// on `upstream/GeyserMC/MCProtocolLib`'s unmerged `feature/26.2` branch.
mod block_ids {
    pub const NOTE_BLOCK: i32 = 109;
    pub const STICKY_PISTON: i32 = 128;
    pub const PISTON: i32 = 138;
    pub const MOB_SPAWNER: i32 = 198;
    pub const CHEST: i32 = 201;
    pub const ENDER_CHEST: i32 = 400;
    pub const TRAPPED_CHEST: i32 = 470;
    pub const END_GATEWAY: i32 = 667;
    pub const SHULKER_BOX_LOWER: i32 = 677;
    pub const SHULKER_BOX_HIGHER: i32 = 693;
    pub const BELL: i32 = 848;
    pub const COPPER_CHEST_LOWER: i32 = 1108;
    pub const COPPER_CHEST_HIGHER: i32 = 1115;
    pub const DECORATED_POT: i32 = 1183;
}

/// Direction for pistons and bells
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Direction {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Direction::Down,
            1 => Direction::Up,
            2 => Direction::North,
            3 => Direction::South,
            4 => Direction::West,
            5 => Direction::East,
            _ => Direction::Up,
        }
    }

    /// Convert to Bedrock bell direction
    pub fn to_bell_direction(&self) -> i32 {
        match self {
            Direction::South => 0,
            Direction::West => 1,
            Direction::North => 2,
            Direction::East => 3,
            _ => 0,
        }
    }
}

/// Translator for Java block event packets
pub struct JavaBlockEventTranslator;

impl PacketTranslator<ClientboundBlockEventPacket> for JavaBlockEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundBlockEventPacket) {
        use bedrock_protocol_rs::packet::BlockEventPacket;
        use block_ids::*;

        let x = packet.position.x;
        let y = packet.position.y;
        let z = packet.position.z;
        let block_id = packet.block_id;
        let raw_type = packet.raw_type;
        let raw_value = packet.raw_value;

        // Interpret event based on block ID (matching MCProtocolLib logic)
        if block_id == NOTE_BLOCK {
            // Note block plays a note - event data is the note value
            let block_event = BlockEventPacket {
                x,
                y,
                z,
                event_type: 0,
                event_data: raw_value as i32,
            };
            session.send_packet(&block_event);
        } else if block_id == STICKY_PISTON || block_id == PISTON {
            // Piston extending/retracting
            let extending = raw_type == 0; // 0 = extending, 1 = retracting
            let direction = Direction::from_id(((raw_value & 7) % 6) as i32);

            handle_piston_event(session, x, y, z, direction, extending, block_id == STICKY_PISTON);
        } else if block_id == MOB_SPAWNER {
            // Mob spawner "spinning" animation
            let block_event = BlockEventPacket {
                x,
                y,
                z,
                event_type: 1,
                event_data: 0,
            };
            session.send_packet(&block_event);
        } else if block_id == CHEST || block_id == ENDER_CHEST || block_id == TRAPPED_CHEST
            || (block_id >= SHULKER_BOX_LOWER && block_id <= SHULKER_BOX_HIGHER)
            || (block_id >= COPPER_CHEST_LOWER && block_id <= COPPER_CHEST_HIGHER) {
            // Chest opening/closing animation
            let block_event = BlockEventPacket {
                x,
                y,
                z,
                event_type: 1,
                event_data: if raw_value > 0 { 1 } else { 0 },
            };
            session.send_packet(&block_event);
        } else if block_id == END_GATEWAY {
            // End gateway beam animation
            let block_event = BlockEventPacket {
                x,
                y,
                z,
                event_type: 1,
                event_data: 0,
            };
            session.send_packet(&block_event);
        } else if block_id == BELL {
            // Bell ringing - needs BlockEntityDataPacket with NBT
            use bedrock_protocol_rs::packet::BlockEntityDataPacket;

            let direction = Direction::from_id((raw_value % 6) as i32);
            let nbt = build_bell_nbt(x, y, z, direction.to_bell_direction());

            let block_entity_packet = BlockEntityDataPacket::with_data(
                bedrock_protocol_rs::packet::BlockPosition::new(x, y as u32, z),
                nbt,
            );
            session.send_packet(&block_entity_packet);

            tracing::trace!("Bell ring at ({}, {}, {}) direction {:?}", x, y, z, direction);
        } else if block_id == DECORATED_POT {
            // Decorated pot wobble - requires BlockEntityDataPacket with NBT
            // We need to include the sherd data for the animation to display correctly
            use bedrock_protocol_rs::packet::BlockEntityDataPacket;

            // The animation byte: 2 for positive wobble (0), 1 for negative wobble (1)
            let animation = if (raw_value % 2) == 0 { 2u8 } else { 1u8 };

            // Try to get sherds from block entity cache
            // The sherds are stored when we first receive the block entity data for this pot
            let pos = (x, y, z);
            let sherds = session.block_entity_cache().read()
                .get_decorated_pot_sherds(&pos)
                .cloned()
                .unwrap_or_default();

            let nbt = build_decorated_pot_nbt(x, y, z, animation, &sherds);

            let block_entity_packet = BlockEntityDataPacket::with_data(
                bedrock_protocol_rs::packet::BlockPosition::new(x, y as u32, z),
                nbt,
            );
            session.send_packet(&block_entity_packet);

            tracing::trace!(
                "Decorated pot wobble at ({}, {}, {}): animation={}, sherds={:?}",
                x, y, z, animation, sherds
            );
        } else {
            // Generic block event - pass through type and value directly
            let block_event = BlockEventPacket {
                x,
                y,
                z,
                event_type: raw_type as i32,
                event_data: raw_value as i32,
            };
            session.send_packet(&block_event);
        }
    }
}

/// Handle piston events
fn handle_piston_event(session: &GeyserSession, x: i32, y: i32, z: i32, direction: Direction, extending: bool, sticky: bool) {
    use crate::session::cache::{PistonDirection, PistonState, PistonAction};
    use bedrock_protocol_rs::packet::BlockEntityDataPacket;

    let piston_direction = match direction {
        Direction::Down => PistonDirection::Down,
        Direction::Up => PistonDirection::Up,
        Direction::North => PistonDirection::North,
        Direction::South => PistonDirection::South,
        Direction::West => PistonDirection::West,
        Direction::East => PistonDirection::East,
    };

    let pos = (x, y, z);

    // Determine piston action
    let action = if extending {
        PistonAction::Pushing
    } else {
        PistonAction::Pulling
    };

    // Create or update piston state in cache
    let bedrock_state = {
        let mut piston_cache = session.piston_cache().write();

        if let Some(existing) = piston_cache.get_piston(&pos) {
            tracing::trace!(
                "Updating piston at {:?} from {:?} to {:?}",
                pos,
                existing.action,
                action
            );
        }

        let mut state = PistonState::new(pos, piston_direction, sticky, !extending);
        state.action = action;
        let bedrock_state = state.get_bedrock_state();
        piston_cache.set_piston(pos, state);
        bedrock_state
    };

    // Build and send BlockEntityData for piston animation
    let nbt = build_piston_nbt(x, y, z, bedrock_state, sticky, true);

    let block_entity_packet = BlockEntityDataPacket::with_data(
        bedrock_protocol_rs::packet::BlockPosition::new(x, y as u32, z),
        nbt,
    );
    session.send_packet(&block_entity_packet);

    tracing::debug!(
        "Piston {} at ({}, {}, {}) direction {:?}, bedrock_state={}",
        if extending { "extending" } else { "retracting" },
        x, y, z,
        direction,
        bedrock_state
    );
}

impl JavaBlockEventTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaBlockEventTranslator {
    fn default() -> Self {
        Self::new()
    }
}

/// Build NBT data for a piston block entity
///
/// Bedrock piston block entity format:
/// - id: "PistonArm"
/// - x, y, z: Position
/// - State: Current state (0=retracted, 1=extending, 2=extended, 3=retracting)
/// - NewState: Target state
/// - Sticky: Whether this is a sticky piston
/// - isMovable: Always true for pistons
fn build_piston_nbt(x: i32, y: i32, z: i32, state: u8, sticky: bool, is_movable: bool) -> Vec<u8> {
    use bytes::BufMut;

    // Build NBT manually since we're using nbtx
    // Format: Compound { id, x, y, z, State, NewState, Sticky, isMovable }
    let mut buf = Vec::new();

    // Compound tag (type 10) with empty name
    buf.put_u8(10); // TAG_Compound
    buf.put_i16_le(0); // Empty name length

    // id: "PistonArm"
    buf.put_u8(8); // TAG_String
    buf.put_i16_le(2); // "id" length
    buf.extend_from_slice(b"id");
    let id_str = "PistonArm";
    buf.put_i16_le(id_str.len() as i16);
    buf.extend_from_slice(id_str.as_bytes());

    // x: int
    buf.put_u8(3); // TAG_Int
    buf.put_i16_le(1);
    buf.extend_from_slice(b"x");
    buf.put_i32_le(x);

    // y: int
    buf.put_u8(3);
    buf.put_i16_le(1);
    buf.extend_from_slice(b"y");
    buf.put_i32_le(y);

    // z: int
    buf.put_u8(3);
    buf.put_i16_le(1);
    buf.extend_from_slice(b"z");
    buf.put_i32_le(z);

    // State: byte
    buf.put_u8(1); // TAG_Byte
    buf.put_i16_le(5);
    buf.extend_from_slice(b"State");
    buf.put_u8(state);

    // NewState: byte (same as State for immediate transitions)
    buf.put_u8(1);
    buf.put_i16_le(8);
    buf.extend_from_slice(b"NewState");
    buf.put_u8(state);

    // Sticky: byte (0 or 1)
    buf.put_u8(1);
    buf.put_i16_le(6);
    buf.extend_from_slice(b"Sticky");
    buf.put_u8(if sticky { 1 } else { 0 });

    // isMovable: byte (always 1)
    buf.put_u8(1);
    buf.put_i16_le(9);
    buf.extend_from_slice(b"isMovable");
    buf.put_u8(if is_movable { 1 } else { 0 });

    // End compound
    buf.put_u8(0);

    buf
}

/// Build NBT data for a bell block entity ringing animation
///
/// Bedrock bell block entity format:
/// - id: "Bell"
/// - x, y, z: Position
/// - Direction: Ring direction (0=South, 1=West, 2=North, 3=East)
/// - Ringing: byte (1 = ringing)
/// - Ticks: int (0 at start of animation)
fn build_bell_nbt(x: i32, y: i32, z: i32, direction: i32) -> Vec<u8> {
    use bytes::BufMut;

    let mut buf = Vec::new();

    // Compound tag (type 10) with empty name
    buf.put_u8(10); // TAG_Compound
    buf.put_i16_le(0); // Empty name length

    // id: "Bell"
    buf.put_u8(8); // TAG_String
    buf.put_i16_le(2); // "id" length
    buf.extend_from_slice(b"id");
    let id_str = "Bell";
    buf.put_i16_le(id_str.len() as i16);
    buf.extend_from_slice(id_str.as_bytes());

    // x: int
    buf.put_u8(3); // TAG_Int
    buf.put_i16_le(1);
    buf.extend_from_slice(b"x");
    buf.put_i32_le(x);

    // y: int
    buf.put_u8(3);
    buf.put_i16_le(1);
    buf.extend_from_slice(b"y");
    buf.put_i32_le(y);

    // z: int
    buf.put_u8(3);
    buf.put_i16_le(1);
    buf.extend_from_slice(b"z");
    buf.put_i32_le(z);

    // Direction: int
    buf.put_u8(3); // TAG_Int
    buf.put_i16_le(9);
    buf.extend_from_slice(b"Direction");
    buf.put_i32_le(direction);

    // Ringing: byte (1 = ringing)
    buf.put_u8(1); // TAG_Byte
    buf.put_i16_le(7);
    buf.extend_from_slice(b"Ringing");
    buf.put_u8(1);

    // Ticks: int (0 at start)
    buf.put_u8(3); // TAG_Int
    buf.put_i16_le(5);
    buf.extend_from_slice(b"Ticks");
    buf.put_i32_le(0);

    // End compound
    buf.put_u8(0);

    buf
}

/// Build NBT data for a decorated pot block entity wobble animation
///
/// Bedrock decorated pot block entity format:
/// - id: "DecoratedPot"
/// - x, y, z: Position
/// - animation: byte (1=negative wobble, 2=positive wobble)
/// - sherds: list of strings (the sherd names for each face)
fn build_decorated_pot_nbt(x: i32, y: i32, z: i32, animation: u8, sherds: &[String]) -> Vec<u8> {
    use bytes::BufMut;

    let mut buf = Vec::new();

    // Compound tag (type 10) with empty name
    buf.put_u8(10); // TAG_Compound
    buf.put_i16_le(0); // Empty name length

    // id: "DecoratedPot"
    buf.put_u8(8); // TAG_String
    buf.put_i16_le(2); // "id" length
    buf.extend_from_slice(b"id");
    let id_str = "DecoratedPot";
    buf.put_i16_le(id_str.len() as i16);
    buf.extend_from_slice(id_str.as_bytes());

    // x: int
    buf.put_u8(3); // TAG_Int
    buf.put_i16_le(1);
    buf.extend_from_slice(b"x");
    buf.put_i32_le(x);

    // y: int
    buf.put_u8(3);
    buf.put_i16_le(1);
    buf.extend_from_slice(b"y");
    buf.put_i32_le(y);

    // z: int
    buf.put_u8(3);
    buf.put_i16_le(1);
    buf.extend_from_slice(b"z");
    buf.put_i32_le(z);

    // animation: byte (1=negative, 2=positive)
    buf.put_u8(1); // TAG_Byte
    buf.put_i16_le(9);
    buf.extend_from_slice(b"animation");
    buf.put_u8(animation);

    // sherds: list of strings (the sherd names for each face)
    buf.put_u8(9); // TAG_List
    buf.put_i16_le(6);
    buf.extend_from_slice(b"sherds");
    buf.put_u8(8); // String type for list elements
    buf.put_i32_le(sherds.len() as i32);
    for sherd in sherds {
        buf.put_i16_le(sherd.len() as i16);
        buf.extend_from_slice(sherd.as_bytes());
    }

    // End compound
    buf.put_u8(0);

    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_direction_from_id() {
        assert_eq!(Direction::from_id(0), Direction::Down);
        assert_eq!(Direction::from_id(1), Direction::Up);
        assert_eq!(Direction::from_id(5), Direction::East);
    }

    #[test]
    fn test_bell_direction() {
        assert_eq!(Direction::South.to_bell_direction(), 0);
        assert_eq!(Direction::West.to_bell_direction(), 1);
        assert_eq!(Direction::North.to_bell_direction(), 2);
        assert_eq!(Direction::East.to_bell_direction(), 3);
    }

    #[test]
    fn test_chest_packet() {
        // Test a chest opening event with 1 viewer
        let packet = ClientboundBlockEventPacket {
            position: BlockPos::new(100, 64, 200),
            raw_type: 1,   // Chest event type
            raw_value: 1,  // 1 viewer = open
            block_id: block_ids::CHEST,
        };

        assert_eq!(packet.position.x, 100);
        assert_eq!(packet.position.y, 64);
        assert_eq!(packet.position.z, 200);
        assert_eq!(packet.block_id, block_ids::CHEST);
        assert_eq!(packet.raw_value, 1);
    }

    #[test]
    fn test_piston_packet() {
        // Test a piston extending event
        let packet = ClientboundBlockEventPacket {
            position: BlockPos::new(50, 32, 100),
            raw_type: 0,   // 0 = extending
            raw_value: 1,  // Direction (1 = up)
            block_id: block_ids::PISTON,
        };

        assert_eq!(packet.position.x, 50);
        assert_eq!(packet.raw_type, 0); // extending
        assert_eq!(packet.block_id, block_ids::PISTON);
    }

    /// New in protocol 776 (26.2): copper chest / decorated pot block-state ID ranges shifted
    /// up from their 26.1 values (COPPER_CHEST_LOWER/HIGHER: 1081-1088 -> 1108-1115,
    /// DECORATED_POT: 1155 -> 1183). Matches MCProtocolLib's
    /// `ClientboundBlockEventPacket` constants at commit `5b6f7a1c`.
    #[test]
    fn copper_chest_and_decorated_pot_ids_match_26_2() {
        use block_ids::{COPPER_CHEST_HIGHER, COPPER_CHEST_LOWER, DECORATED_POT};

        assert_eq!(COPPER_CHEST_LOWER, 1108);
        assert_eq!(COPPER_CHEST_HIGHER, 1115);
        assert_eq!(DECORATED_POT, 1183);

        // The copper chest range recognized by the block-event chest-animation branch
        // (`block_id == CHEST || ... || (block_id >= SHULKER_BOX_LOWER && ...) ||
        // (block_id >= COPPER_CHEST_LOWER && block_id <= COPPER_CHEST_HIGHER)`) must cover
        // both range endpoints, and must NOT accept the old (pre-26.2) 1081 lower bound.
        let is_copper_chest =
            |id: i32| id >= COPPER_CHEST_LOWER && id <= COPPER_CHEST_HIGHER;
        assert!(is_copper_chest(COPPER_CHEST_LOWER));
        assert!(is_copper_chest(COPPER_CHEST_HIGHER));
        assert!(!is_copper_chest(1081), "stale 26.1 lower bound must not match");
        assert!(!is_copper_chest(COPPER_CHEST_HIGHER + 1));
    }

    #[test]
    fn test_bell_packet() {
        // Test a bell ringing event
        let packet = ClientboundBlockEventPacket {
            position: BlockPos::new(10, 64, -20),
            raw_type: 1,   // Bell value type
            raw_value: 2,  // Direction (2 = north)
            block_id: block_ids::BELL,
        };

        assert_eq!(packet.position.z, -20);
        assert_eq!(packet.block_id, block_ids::BELL);
    }

    #[test]
    fn test_build_bell_nbt() {
        let nbt = build_bell_nbt(10, 64, -20, 2);

        // Should be a valid NBT compound
        assert!(!nbt.is_empty());
        // First byte is compound tag type
        assert_eq!(nbt[0], 10);
        // Should contain "Bell" identifier somewhere in the data
        let nbt_str = String::from_utf8_lossy(&nbt);
        assert!(nbt_str.contains("Bell"));
        assert!(nbt_str.contains("Direction"));
        assert!(nbt_str.contains("Ringing"));
        assert!(nbt_str.contains("Ticks"));
    }

    #[test]
    fn test_build_decorated_pot_nbt() {
        let sherds = vec![
            "minecraft:brick".to_string(),
            "minecraft:brick".to_string(),
            "minecraft:brick".to_string(),
            "minecraft:brick".to_string(),
        ];
        let nbt = build_decorated_pot_nbt(5, 72, 30, 2, &sherds);

        // Should be a valid NBT compound
        assert!(!nbt.is_empty());
        // First byte is compound tag type
        assert_eq!(nbt[0], 10);
        // Should contain "DecoratedPot" identifier
        let nbt_str = String::from_utf8_lossy(&nbt);
        assert!(nbt_str.contains("DecoratedPot"));
        assert!(nbt_str.contains("animation"));
        assert!(nbt_str.contains("sherds"));
    }
}
