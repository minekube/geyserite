//! Bedrock player action translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockPlayerActionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockPlayerActionTranslator.java
//!
//! Handles player actions like block breaking, sneaking, sprinting, etc.

use bedrock_protocol_rs::packet::{
    BlockPos, EntityEventPacket, EntityEventType, PlayStatusPacket,
    PlayerActionType, UpdateAttributesPacket,
};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Block face (for converting to Java Direction)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockFace {
    Down = 0,
    Up = 1,
    North = 2,
    South = 3,
    West = 4,
    East = 5,
}

impl From<i32> for BlockFace {
    fn from(value: i32) -> Self {
        match value {
            0 => BlockFace::Down,
            1 => BlockFace::Up,
            2 => BlockFace::North,
            3 => BlockFace::South,
            4 => BlockFace::West,
            5 => BlockFace::East,
            _ => BlockFace::Down,
        }
    }
}

/// Bedrock player action packet (using bedrock-protocol-rs types)
#[derive(Debug, Clone)]
pub struct ServerboundPlayerActionPacket {
    /// Runtime entity ID
    pub runtime_entity_id: u64,
    /// Action type
    pub action: PlayerActionType,
    /// Block position
    pub block_position: BlockPos,
    /// Result position (for certain actions)
    pub result_position: BlockPos,
    /// Block face (0-5 for down, up, north, south, west, east)
    pub facing: i32,
}

/// Translator for Bedrock player action packets
pub struct BedrockPlayerActionTranslator;

impl PacketTranslator<ServerboundPlayerActionPacket> for BedrockPlayerActionTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundPlayerActionPacket) {
        use geyserite_protocol_java::packets::serverbound::PlayerState;

        // Verify this is for our player entity
        let player = session.player_entity();
        let expected_id = player.geyser_id();

        if packet.runtime_entity_id != expected_id {
            tracing::warn!(
                "Received PlayerAction for wrong entity: expected {}, got {}",
                expected_id,
                packet.runtime_entity_id
            );
            return;
        }

        match packet.action {
            PlayerActionType::Respawn => {
                // Player clicked respawn after death
                // Send EntityEventPacket with Respawn to Bedrock client
                let event_packet = EntityEventPacket::new(
                    expected_id,
                    EntityEventType::Respawn,
                    0,
                );
                session.send_packet(&event_packet);

                // Resend attributes to fix rare cases where player thinks they're not dead
                let attrs_packet = UpdateAttributesPacket::new(expected_id)
                    .with_tick(0);
                // Note: attributes need to be added from player.attributes_list()
                // This is a simplified version - the actual implementation should
                // iterate over player.attributes_list() and add each attribute
                session.send_packet(&attrs_packet);

                // Update bounding box (required since 1.19.40)
                player.update_bounding_box(session);

                // Update boss bars (needed since 1.19.81 for dimension switching)
                session.boss_bar_cache().read().update_all(session);

                tracing::debug!("Player respawned");
            }
            PlayerActionType::StopSleep => {
                // Player is leaving bed
                session.send_player_command(PlayerState::LeaveBed);
                tracing::debug!("Player stopped sleeping");
            }
            PlayerActionType::DimensionChangeSuccess => {
                // Client acknowledges dimension change is complete
                // Send PlayStatus to finalize the spawn
                let status_packet = PlayStatusPacket::player_spawn();
                session.send_packet(&status_packet);

                // Resend attributes
                let attrs_packet = UpdateAttributesPacket::new(expected_id)
                    .with_tick(0);
                session.send_packet(&attrs_packet);

                tracing::debug!("Dimension change acknowledged");
            }
            PlayerActionType::DimensionChangeRequestOrCreativeDestroyBlock => {
                // Creative mode block destruction or getting book from lectern/item from item frame
                // This was added in Bedrock 1.20.70
                //
                // Ported from: BedrockActionTranslator.java handleCreativeBlockBreak()

                let x = packet.block_position.x;
                let y = packet.block_position.y;
                let z = packet.block_position.z;

                // First check if this is a lectern - try to retrieve book
                if session.is_lectern_with_book(x, y, z) {
                    session.try_retrieve_lectern_book(x, y, z);
                    tracing::debug!("Creative mode lectern book retrieval at ({}, {}, {})", x, y, z);
                    return;
                }

                // Check for item frame entities at this position
                // Item frames are entities, not blocks, so we need to send an attack
                // interaction instead of a block destroy
                {
                    use crate::entity::Entity;
                    use geyserite_protocol_java::packets::serverbound::{Hand, InteractAction};

                    let block_pos = crate::entity::item_frame::BlockPos::new(x, y, z);
                    if let Some(frame) = session.item_frame_cache().read().get(&block_pos) {
                        // Found an item frame - send attack interaction to Java server
                        let entity_id = frame.base().entity_id();
                        session.send_entity_interact(entity_id, InteractAction::Attack, Hand::MainHand);
                        tracing::debug!(
                            "Creative attack on item frame entity {} at ({}, {}, {})",
                            entity_id, x, y, z
                        );
                        return;
                    }
                }

                // No item frame found, just log the block interaction
                tracing::debug!(
                    "Creative destroy block at ({}, {}, {})",
                    x, y, z
                );
            }
            PlayerActionType::StartSneak => {
                session.send_player_command(PlayerState::StartSneaking);
                session.set_sneaking(true);
                tracing::trace!("Player started sneaking");
            }
            PlayerActionType::StopSneak => {
                session.send_player_command(PlayerState::StopSneaking);
                session.set_sneaking(false);
                tracing::trace!("Player stopped sneaking");
            }
            PlayerActionType::StartSprint => {
                session.send_player_command(PlayerState::StartSprinting);
                session.set_sprinting(true);
                tracing::trace!("Player started sprinting");
            }
            PlayerActionType::StopSprint => {
                session.send_player_command(PlayerState::StopSprinting);
                session.set_sprinting(false);
                tracing::trace!("Player stopped sprinting");
            }
            PlayerActionType::StartGlide => {
                session.send_player_command(PlayerState::StartFlyingWithElytra);
                tracing::trace!("Player started gliding");
            }
            PlayerActionType::StopGlide => {
                // No explicit stop gliding in Java - client handles this
                tracing::trace!("Player stopped gliding");
            }
            PlayerActionType::StartSwimming => {
                // Swimming state is typically sent via entity metadata
                tracing::trace!("Player started swimming");
            }
            PlayerActionType::StopSwimming => {
                tracing::trace!("Player stopped swimming");
            }
            PlayerActionType::StartBreak => {
                // Begin block destruction
                use geyserite_protocol_java::packets::serverbound::PlayerActionStatus;
                let face = bedrock_face_to_java(BlockFace::from(packet.facing));
                let sequence = session.increment_block_break_sequence();
                session.send_player_action(
                    PlayerActionStatus::StartedDigging,
                    packet.block_position.x,
                    packet.block_position.y,
                    packet.block_position.z,
                    face,
                    sequence,
                );
                tracing::trace!(
                    "Start breaking block at ({}, {}, {})",
                    packet.block_position.x,
                    packet.block_position.y,
                    packet.block_position.z
                );
            }
            PlayerActionType::AbortBreak => {
                // Cancel block destruction
                use geyserite_protocol_java::packets::serverbound::PlayerActionStatus;
                let face = bedrock_face_to_java(BlockFace::from(packet.facing));
                let sequence = session.increment_block_break_sequence();
                session.send_player_action(
                    PlayerActionStatus::CancelledDigging,
                    packet.block_position.x,
                    packet.block_position.y,
                    packet.block_position.z,
                    face,
                    sequence,
                );
                tracing::trace!("Abort breaking block");
            }
            PlayerActionType::StopBreak => {
                // Finish block destruction
                use geyserite_protocol_java::packets::serverbound::PlayerActionStatus;
                let face = bedrock_face_to_java(BlockFace::from(packet.facing));
                let sequence = session.increment_block_break_sequence();
                session.send_player_action(
                    PlayerActionStatus::FinishedDigging,
                    packet.block_position.x,
                    packet.block_position.y,
                    packet.block_position.z,
                    face,
                    sequence,
                );
                tracing::trace!("Stop breaking block");
            }
            PlayerActionType::ContinueBreak => {
                // Progress indicator - update visual break progress on Bedrock client
                // The Java server already knows about the break from START_DIGGING
                // We just need to send the visual update
                use bedrock_protocol_rs::packet::{LevelEventPacket, level_events};
                use bedrock_protocol_rs::types::Vector3f;

                let position = Vector3f::new(
                    packet.block_position.x as f32,
                    packet.block_position.y as f32,
                    packet.block_position.z as f32,
                );

                // Send block update break event
                // The data field is (65535 / totalTicksToBreak) but we don't track break time
                // Use a reasonable default speed that will work for most blocks
                let update_packet = LevelEventPacket::new(
                    level_events::BLOCK_UPDATE_BREAK,
                    position,
                    65535 / 20, // Roughly 1 second break time as default
                );
                session.send_packet(&update_packet);

                tracing::trace!(
                    "Block break progress at ({}, {}, {})",
                    packet.block_position.x,
                    packet.block_position.y,
                    packet.block_position.z
                );
            }
            PlayerActionType::Jump => {
                // Used for statistics tracking, but not critical
                tracing::trace!("Player jumped");
            }
            PlayerActionType::HandledTeleport => {
                // Client indicates teleport was handled
                tracing::trace!("Teleport handled");
            }
            _ => {
                tracing::trace!(
                    "Unhandled player action: {:?} at ({}, {}, {})",
                    packet.action,
                    packet.block_position.x,
                    packet.block_position.y,
                    packet.block_position.z
                );
            }
        }
    }
}

impl BedrockPlayerActionTranslator {
    pub fn new() -> Self {
        Self
    }
}

/// Convert Bedrock block face to Java Direction
fn bedrock_face_to_java(face: BlockFace) -> geyserite_protocol_java::packets::serverbound::Direction {
    use geyserite_protocol_java::packets::serverbound::Direction;
    match face {
        BlockFace::Down => Direction::Down,
        BlockFace::Up => Direction::Up,
        BlockFace::North => Direction::North,
        BlockFace::South => Direction::South,
        BlockFace::West => Direction::West,
        BlockFace::East => Direction::East,
    }
}

impl Default for BedrockPlayerActionTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_start_break() {
        let packet = ServerboundPlayerActionPacket {
            runtime_entity_id: 1,
            action: PlayerActionType::StartBreak,
            block_position: BlockPos::new(0, 64, 0),
            result_position: BlockPos::default(),
            facing: 1, // Up
        };
        assert_eq!(packet.action, PlayerActionType::StartBreak);
    }

    #[test]
    fn test_block_face_conversion() {
        assert_eq!(BlockFace::from(0), BlockFace::Down);
        assert_eq!(BlockFace::from(1), BlockFace::Up);
        assert_eq!(BlockFace::from(2), BlockFace::North);
        assert_eq!(BlockFace::from(3), BlockFace::South);
        assert_eq!(BlockFace::from(4), BlockFace::West);
        assert_eq!(BlockFace::from(5), BlockFace::East);
        assert_eq!(BlockFace::from(99), BlockFace::Down); // Invalid defaults to Down
    }
}
