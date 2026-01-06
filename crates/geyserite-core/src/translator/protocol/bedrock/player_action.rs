//! Bedrock player action translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockPlayerActionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockPlayerActionTranslator.java
//!
//! Handles player actions like block breaking, sneaking, sprinting, etc.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Player action type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerActionType {
    /// Start breaking a block
    StartBreak,
    /// Abort breaking a block
    AbortBreak,
    /// Stop breaking a block
    StopBreak,
    /// Get updated block (unused)
    GetUpdatedBlock,
    /// Drop item
    DropItem,
    /// Start sleeping
    StartSleeping,
    /// Stop sleeping
    StopSleeping,
    /// Respawn
    Respawn,
    /// Jump
    Jump,
    /// Start sprinting
    StartSprint,
    /// Stop sprinting
    StopSprint,
    /// Start sneaking
    StartSneak,
    /// Stop sneaking
    StopSneak,
    /// Creative destroy block
    CreativePlayerDestroyBlock,
    /// Dimension change acknowledge
    DimensionChangeAck,
    /// Start gliding with elytra
    StartGlide,
    /// Stop gliding
    StopGlide,
    /// Build denied (client notification)
    BuildDenied,
    /// Crack break (progress indicator)
    CrackBreak,
    /// Change skin
    ChangeSkin,
    /// Set enchantment seed
    SetEnchantmentSeed,
    /// Start swimming
    StartSwimming,
    /// Stop swimming
    StopSwimming,
    /// Start spin attack (trident)
    StartSpinAttack,
    /// Stop spin attack
    StopSpinAttack,
    /// Interact with block
    InteractBlock,
    /// Predict destroy block
    PredictDestroyBlock,
    /// Continue destroy block
    ContinueDestroyBlock,
    /// Start item use on
    StartItemUseOn,
    /// Stop item use on
    StopItemUseOn,
    /// Handled teleport
    HandledTeleport,
    /// Missed swing
    MissedSwing,
    /// Start crawling
    StartCrawling,
    /// Stop crawling
    StopCrawling,
    /// Start flying
    StartFlying,
    /// Stop flying
    StopFlying,
    /// Received server data
    ReceivedServerData,
}

/// Block face
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockFace {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

/// Bedrock player action packet
#[derive(Debug, Clone)]
pub struct ServerboundPlayerActionPacket {
    /// Runtime entity ID
    pub runtime_entity_id: u64,
    /// Action type
    pub action: PlayerActionType,
    /// Block position X
    pub block_x: i32,
    /// Block position Y
    pub block_y: i32,
    /// Block position Z
    pub block_z: i32,
    /// Result position X (for certain actions)
    pub result_x: i32,
    /// Result position Y
    pub result_y: i32,
    /// Result position Z
    pub result_z: i32,
    /// Block face
    pub face: BlockFace,
}

/// Translator for Bedrock player action packets
pub struct BedrockPlayerActionTranslator;

impl PacketTranslator<ServerboundPlayerActionPacket> for BedrockPlayerActionTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundPlayerActionPacket) {
        use bedrockrs_proto::v786::packets::{ActorEventPacket, UpdateAttributesPacket, PlayStatusPacket};
        use bedrockrs_proto::v786::enums::{ActorEvent, PlayStatus};
        use bedrockrs_proto::v786::types::ActorRuntimeID;
        use bedrockrs_proto::v786::GamePackets;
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
                // Send ActorEventPacket with SpawnAlive to Bedrock client
                let event_packet = ActorEventPacket {
                    target_runtime_id: ActorRuntimeID(expected_id),
                    event_id: ActorEvent::SpawnAlive,
                    data: 0,
                };
                session.queue_upstream_packet(GamePackets::ActorEvent(event_packet));

                // Resend attributes to fix rare cases where player thinks they're not dead
                let attrs_packet = UpdateAttributesPacket {
                    target_runtime_id: ActorRuntimeID(expected_id),
                    attribute_list: player.attributes_list(),
                    ticks_since_sim_started: 0,
                };
                session.queue_upstream_packet(GamePackets::UpdateAttributes(attrs_packet));

                // Update bounding box (required since 1.19.40)
                player.update_bounding_box(session);

                // Update boss bars (needed since 1.19.81 for dimension switching)
                session.boss_bar_cache().read().update_all(session);

                tracing::debug!("Player respawned");
            }
            PlayerActionType::StopSleeping => {
                // Player is leaving bed
                session.send_player_command(PlayerState::LeaveBed);
                tracing::debug!("Player stopped sleeping");
            }
            PlayerActionType::DimensionChangeAck => {
                // Client acknowledges dimension change is complete
                // Send PlayStatus to finalize the spawn
                let status_packet = PlayStatusPacket {
                    status: PlayStatus::PlayerSpawn,
                };
                session.queue_upstream_packet(GamePackets::PlayStatus(status_packet));

                // Resend attributes
                let attrs_packet = UpdateAttributesPacket {
                    target_runtime_id: ActorRuntimeID(expected_id),
                    attribute_list: player.attributes_list(),
                    ticks_since_sim_started: 0,
                };
                session.queue_upstream_packet(GamePackets::UpdateAttributes(attrs_packet));

                tracing::debug!("Dimension change acknowledged");
            }
            PlayerActionType::CreativePlayerDestroyBlock => {
                // Creative mode block destruction or getting book from lectern
                // This was added in Bedrock 1.20.70
                // Check if it's a lectern with book or an item frame
                // For now, log and handle block destruction
                tracing::debug!(
                    "Creative destroy block at ({}, {}, {})",
                    packet.block_x,
                    packet.block_y,
                    packet.block_z
                );
                // TODO: Check if lectern with book, if so send UseItemOnPacket
                // TODO: Check if item frame, if so send InteractPacket with ATTACK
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
                use geyserite_protocol_java::packets::serverbound::{PlayerActionStatus, Direction};
                let face = bedrock_face_to_java(packet.face);
                let sequence = session.increment_block_break_sequence();
                session.send_player_action(
                    PlayerActionStatus::StartedDigging,
                    packet.block_x,
                    packet.block_y,
                    packet.block_z,
                    face,
                    sequence,
                );
                tracing::trace!(
                    "Start breaking block at ({}, {}, {})",
                    packet.block_x,
                    packet.block_y,
                    packet.block_z
                );
            }
            PlayerActionType::AbortBreak => {
                // Cancel block destruction
                use geyserite_protocol_java::packets::serverbound::{PlayerActionStatus, Direction};
                let face = bedrock_face_to_java(packet.face);
                let sequence = session.increment_block_break_sequence();
                session.send_player_action(
                    PlayerActionStatus::CancelledDigging,
                    packet.block_x,
                    packet.block_y,
                    packet.block_z,
                    face,
                    sequence,
                );
                tracing::trace!("Abort breaking block");
            }
            PlayerActionType::StopBreak => {
                // Finish block destruction
                use geyserite_protocol_java::packets::serverbound::{PlayerActionStatus, Direction};
                let face = bedrock_face_to_java(packet.face);
                let sequence = session.increment_block_break_sequence();
                session.send_player_action(
                    PlayerActionStatus::FinishedDigging,
                    packet.block_x,
                    packet.block_y,
                    packet.block_z,
                    face,
                    sequence,
                );
                tracing::trace!("Stop breaking block");
            }
            PlayerActionType::CrackBreak => {
                // Progress indicator - send to Java for timing
                // TODO: Send block break progress
                tracing::trace!("Crack break progress");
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
                    packet.block_x,
                    packet.block_y,
                    packet.block_z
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
            block_x: 0,
            block_y: 64,
            block_z: 0,
            result_x: 0,
            result_y: 0,
            result_z: 0,
            face: BlockFace::Up,
        };
        assert_eq!(packet.action, PlayerActionType::StartBreak);
    }
}
