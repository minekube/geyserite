//! Java block event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaBlockEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaBlockEventTranslator.java
//!
//! This translator handles block events like chest opening, bells ringing,
//! pistons extending/retracting, note blocks playing, etc.

use std::collections::HashMap;

use nbtx::Value;

use crate::level::block::types::BlockState;
use crate::level::physics::Direction as Facing;
use crate::session::cache::{PistonAction, PistonState};
use crate::session::GeyserSession;
use crate::translator::level::block::entity::{constant_tag, piston};
use crate::translator::PacketTranslator;
use crate::util::block_entity_utils::update_block_entity;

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

/// Direction for bells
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
            // The event doesn't tell the note, but the block does
            session.get_block_at_async((x, y, z), move |session, state| {
                let note = BlockState::from_java_id(state).number("note").unwrap_or_default();
                session.send_packet(&BlockEventPacket { x, y, z, event_type: 0, event_data: note });
            });
        } else if block_id == STICKY_PISTON || block_id == PISTON {
            let action = match raw_type {
                0 => PistonAction::Pushing,
                1 => PistonAction::Pulling,
                2 => PistonAction::CancelledMidPush,
                _ => {
                    tracing::debug!("A piston can't do {raw_type}");
                    return;
                }
            };
            let direction = Facing::VALUES[usize::from((raw_value & 7) % 6)];
            translate_piston(session, (x, y, z), direction, action);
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
            let direction = Direction::from_id((raw_value % 6) as i32);
            let tag = bell_tag((x, y, z), direction.to_bell_direction());
            update_block_entity(session, &tag, (x, y, z));

            tracing::trace!("Bell ring at ({}, {}, {}) direction {:?}", x, y, z, direction);
        } else if block_id == DECORATED_POT {
            // Decorated pot wobble - requires BlockEntityDataPacket with NBT
            // We need to include the sherd data for the animation to display correctly
            // The animation byte: 2 for positive wobble (0), 1 for negative wobble (1)
            let animation = if (raw_value % 2) == 0 { 2 } else { 1 };

            // Try to get sherds from block entity cache
            // The sherds are stored when we first receive the block entity data for this pot
            let pos = (x, y, z);
            let sherds = session.block_entity_cache().read()
                .get_decorated_pot_sherds(&pos)
                .cloned()
                .unwrap_or_default();

            let tag = decorated_pot_tag(pos, animation, &sherds);
            update_block_entity(session, &tag, pos);

            tracing::trace!(
                "Decorated pot wobble at ({}, {}, {}): animation={}, sherds={:?}",
                x, y, z, animation, sherds
            );
        } else {
            tracing::debug!("Unhandled block event {raw_type} of block {block_id}: {raw_value}");
        }
    }
}

fn translate_piston(
    session: &GeyserSession,
    position: (i32, i32, i32),
    direction: Facing,
    action: PistonAction,
) {
    let known = session.piston_cache().read().get_piston(&position).cloned();
    if !session.erosion().is_active() {
        let piston = known.unwrap_or_else(|| {
            let is_extended = action != PistonAction::Pushing;
            let is_sticky = is_sticky(session.block_at(position));
            PistonState::new(position, direction, is_sticky, is_extended)
        });
        piston::set_action(session, piston, action);
        return;
    }

    // The server tells when blocks are pushed and which ones, but not always when nothing is
    // pulled
    if action == PistonAction::Pushing {
        return;
    }
    let is_sticky = is_sticky(session.block_at(position));
    let new = PistonState::new(position, direction, is_sticky, true);
    if action == PistonAction::Pulling && is_sticky {
        let (x, y, z) = new.block_in_front();
        if session.get_block_at(x, y, z) != 0 {
            // The piston pulled something
            return;
        }
    }
    let piston = known.unwrap_or(new);
    if piston.action != action {
        piston::start(session, piston, action, HashMap::new());
    }
}

fn is_sticky(piston: BlockState) -> bool {
    piston.block().is_some_and(|block| match block.id() {
        "sticky_piston" => true,
        "moving_piston" => piston.value("type") == Some("sticky"),
        _ => false,
    })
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

fn bell_tag(position: (i32, i32, i32), direction: i32) -> Value {
    let mut tag = constant_tag("Bell", position);
    tag.insert("Direction".into(), Value::Int(direction));
    tag.insert("Ringing".into(), Value::Byte(1));
    tag.insert("Ticks".into(), Value::Int(0));
    Value::Compound(tag)
}

fn decorated_pot_tag(position: (i32, i32, i32), animation: i8, sherds: &[String]) -> Value {
    let sherds = sherds.iter().cloned().map(Value::String).collect();
    let mut tag = constant_tag("DecoratedPot", position);
    tag.insert("sherds".into(), Value::List(sherds));
    tag.insert("animation".into(), Value::Byte(animation));
    Value::Compound(tag)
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

    #[tokio::test]
    async fn a_note_block_plays_the_note_it_is_tuned_to() {
        use bedrock_protocol_rs::packet::{BlockEventPacket, VersionedPacket};
        use bedrock_protocol_rs::types::VarIntRead;

        let session = GeyserSession::for_test().await;
        let note_block = crate::level::block::java_block::state("note_block", &[("note", "17")]);
        {
            let mut chunks = session.chunk_cache().write();
            chunks.set_min_y(0);
            chunks.set_height_y(16);
            let states = crate::level::block::java_block::JavaBlock::total_states();
            let section = geyserite_protocol_java::data::DataPalette::create_for_block_state(0, states);
            chunks.add_to_cache(0, 0, vec![section]);
            chunks.update_block(3, 4, 5, note_block.java_id());
        }
        let packet = ClientboundBlockEventPacket {
            position: BlockPos::new(3, 4, 5),
            raw_type: 0,
            raw_value: 0,
            block_id: block_ids::NOTE_BLOCK,
        };
        JavaBlockEventTranslator.translate(&session, packet);

        let mut sent = session.sent_packets.lock().remove(0);
        sent.read_unsigned_var_int().unwrap();
        let version = crate::network::DEFAULT_BEDROCK_PROTOCOL;
        let event = BlockEventPacket::deserialize(&mut sent, version).unwrap();
        assert_eq!((event.x, event.y, event.z), (3, 4, 5));
        assert_eq!((event.event_type, event.event_data), (0, 17));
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
}
