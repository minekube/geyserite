//! Java block event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaBlockEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaBlockEventTranslator.java
//!
//! This translator handles block events like chest opening, bells ringing,
//! pistons extending/retracting, note blocks playing, etc.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Block event types
#[derive(Debug, Clone)]
pub enum BlockEventType {
    /// Chest opening/closing (viewers count)
    Chest { viewers: i32 },
    /// End gateway activation
    EndGateway,
    /// Note block playing (note value 0-24)
    NoteBlock { note: i32 },
    /// Piston extending/retracting
    Piston {
        direction: Direction,
        extending: bool,
    },
    /// Mob spawner event
    MobSpawner,
    /// Bell ringing
    Bell { direction: Direction },
    /// Decorated pot wobble
    DecoratedPot { wobble_positive: bool },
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

/// Java block event packet
#[derive(Debug, Clone)]
pub struct ClientboundBlockEventPacket {
    /// Block position
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// Event type and data
    pub event: BlockEventType,
}

/// Translator for Java block event packets
pub struct JavaBlockEventTranslator;

impl PacketTranslator<ClientboundBlockEventPacket> for JavaBlockEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundBlockEventPacket) {
        use bedrock_protocol_rs::packet::BlockEventPacket;

        match &packet.event {
            BlockEventType::Chest { viewers } => {
                // Chest opening/closing animation
                let block_event = BlockEventPacket {
                    x: packet.x,
                    y: packet.y,
                    z: packet.z,
                    event_type: 1,
                    event_data: if *viewers > 0 { 1 } else { 0 },
                };
                session.send_packet(&block_event);
            }
            BlockEventType::EndGateway => {
                // End gateway beam animation
                let block_event = BlockEventPacket {
                    x: packet.x,
                    y: packet.y,
                    z: packet.z,
                    event_type: 1,
                    event_data: 0,
                };
                session.send_packet(&block_event);
            }
            BlockEventType::NoteBlock { note } => {
                // Note block plays a note - event data is the note value
                let block_event = BlockEventPacket {
                    x: packet.x,
                    y: packet.y,
                    z: packet.z,
                    event_type: 0,
                    event_data: *note,
                };
                session.send_packet(&block_event);
            }
            BlockEventType::MobSpawner => {
                // Mob spawner "spinning" animation
                let block_event = BlockEventPacket {
                    x: packet.x,
                    y: packet.y,
                    z: packet.z,
                    event_type: 1,
                    event_data: 0,
                };
                session.send_packet(&block_event);
            }
            BlockEventType::Bell { direction } => {
                // Bell ringing - needs BlockEntityDataPacket with NBT
                // TODO: Full bell implementation requires BlockEntityDataPacket
                // For now, just send a basic block event
                let block_event = BlockEventPacket {
                    x: packet.x,
                    y: packet.y,
                    z: packet.z,
                    event_type: 1,
                    event_data: direction.to_bell_direction(),
                };
                session.send_packet(&block_event);
                tracing::trace!(
                    "Bell ring at ({}, {}, {}) direction {:?}",
                    packet.x,
                    packet.y,
                    packet.z,
                    direction
                );
            }
            BlockEventType::Piston { direction, extending } => {
                // Piston events need PistonCache and PistonBlockEntity
                // For now, register the piston with the cache for tracking
                use crate::session::cache::{PistonAction, PistonDirection, PistonState};

                let piston_direction = match direction {
                    Direction::Down => PistonDirection::Down,
                    Direction::Up => PistonDirection::Up,
                    Direction::North => PistonDirection::North,
                    Direction::South => PistonDirection::South,
                    Direction::West => PistonDirection::West,
                    Direction::East => PistonDirection::East,
                };

                let pos = (packet.x, packet.y, packet.z);

                // Create or update piston state in cache
                let mut piston_cache = session.piston_cache().write();

                // Check if piston already exists
                if let Some(existing) = piston_cache.get_piston(&pos) {
                    // Update existing piston's action if different
                    tracing::trace!(
                        "Updating piston at {:?} from {:?} to {}",
                        pos,
                        existing.action,
                        if *extending { "extending" } else { "retracting" }
                    );
                } else {
                    // Create new piston state
                    // Note: We don't have sticky piston info from block state here
                    // In a full implementation, we'd query the block registry
                    let sticky = false; // TODO: Get from block state
                    let state = PistonState::new(pos, piston_direction, sticky, !*extending);
                    piston_cache.set_piston(pos, state);
                }

                tracing::trace!(
                    "Piston {} at ({}, {}, {}) direction {:?}",
                    if *extending { "extending" } else { "retracting" },
                    packet.x,
                    packet.y,
                    packet.z,
                    direction
                );

                // TODO: Full implementation requires:
                // 1. Create PistonBlockEntity to track affected blocks
                // 2. Find blocks that will be pushed/pulled
                // 3. Remove blocks from their positions
                // 4. Create moving block entities
                // 5. Handle player collision with moving blocks
                // 6. Place blocks at final positions
            }
            BlockEventType::DecoratedPot { wobble_positive } => {
                // Decorated pot wobble - requires BlockEntityDataPacket with NBT
                // TODO: Implement decorated pot wobble animation
                tracing::trace!(
                    "Decorated pot wobble at ({}, {}, {}): positive={}",
                    packet.x,
                    packet.y,
                    packet.z,
                    wobble_positive
                );
            }
        }
    }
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
        let packet = ClientboundBlockEventPacket {
            x: 100,
            y: 64,
            z: 200,
            event: BlockEventType::Chest { viewers: 1 },
        };

        assert_eq!(packet.x, 100);
        if let BlockEventType::Chest { viewers } = packet.event {
            assert_eq!(viewers, 1);
        } else {
            panic!("Expected Chest event");
        }
    }
}
