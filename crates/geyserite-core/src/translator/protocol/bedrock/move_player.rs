//! Bedrock move player translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockMovePlayer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockMovePlayer.java
//!
//! Handles player movement packets from Bedrock clients.
//! This is the legacy movement handler - newer clients use PlayerAuthInput.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Movement mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveMode {
    /// Normal movement
    Normal,
    /// Reset position
    Reset,
    /// Teleport
    Teleport,
    /// Pitch rotation only
    Pitch,
}

/// Teleport cause
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeleportCause {
    Unknown,
    Projectile,
    ChorusFruit,
    Command,
    Behavior,
}

/// Bedrock move player packet
#[derive(Debug, Clone)]
pub struct ServerboundMovePlayerPacket {
    /// Runtime entity ID
    pub runtime_entity_id: u64,
    /// Position X
    pub x: f32,
    /// Position Y
    pub y: f32,
    /// Position Z
    pub z: f32,
    /// Pitch rotation
    pub pitch: f32,
    /// Yaw rotation
    pub yaw: f32,
    /// Head yaw
    pub head_yaw: f32,
    /// Movement mode
    pub mode: MoveMode,
    /// Whether on ground
    pub on_ground: bool,
    /// Riding runtime entity ID (0 if not riding)
    pub riding_runtime_entity_id: u64,
    /// Teleport cause (for teleport mode)
    pub teleport_cause: TeleportCause,
    /// Teleport source entity type
    pub teleport_source_entity_type: i32,
    /// Tick (for position synchronization)
    pub tick: u64,
}

/// Translator for Bedrock move player packets
pub struct BedrockMovePlayerTranslator;

impl PacketTranslator<ServerboundMovePlayerPacket> for BedrockMovePlayerTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundMovePlayerPacket) {
        // Verify this is for our player entity
        let player = session.player_entity();
        let expected_id = player.geyser_id();

        if packet.runtime_entity_id != expected_id {
            tracing::warn!(
                "Received MovePlayer for wrong entity: expected {}, got {}",
                expected_id,
                packet.runtime_entity_id
            );
            return;
        }

        // Check if player is spawned and can move
        if !session.is_spawned() {
            tracing::trace!("Ignoring movement - player not spawned yet");
            return;
        }

        // Handle different move modes
        match packet.mode {
            MoveMode::Reset => {
                // Client is acknowledging a position correction from the server
                // Don't send back to Java server
                tracing::trace!("Client acknowledged position reset");
                return;
            }
            MoveMode::Teleport => {
                // Teleport completion - already handled by teleport acknowledgement
                tracing::trace!("Teleport movement (cause: {:?})", packet.teleport_cause);
                return;
            }
            MoveMode::Normal | MoveMode::Pitch => {
                // Regular movement - send to Java server
            }
        }

        // Handle vehicle movement separately
        if packet.riding_runtime_entity_id != 0 {
            // Player is riding - send vehicle movement packet
            let x = packet.x as f64;
            let y = packet.y as f64;
            let z = packet.z as f64;

            session.send_vehicle_move(x, y, z, packet.yaw, packet.pitch, packet.on_ground);

            tracing::trace!(
                "Vehicle movement: riding entity {}, pos=({:.2}, {:.2}, {:.2})",
                packet.riding_runtime_entity_id,
                x, y, z
            );
            return;
        }

        // Convert Bedrock coordinates to Java
        // Bedrock Y is at feet, Java Y is at feet too (no conversion needed)
        let x = packet.x as f64;
        let y = packet.y as f64;
        let z = packet.z as f64;

        // Convert Bedrock rotation to Java
        // Bedrock: yaw 0 = east, increases counter-clockwise
        // Java: yaw 0 = south, increases counter-clockwise
        // The conversion is: java_yaw = bedrock_head_yaw
        let yaw = packet.head_yaw;
        let pitch = packet.pitch;

        // Update the session's cached player position
        player.base().set_position(crate::entity::Vec3f {
            x: packet.x,
            y: packet.y,
            z: packet.z,
        });
        // set_rotation takes (yaw, pitch, head_yaw)
        player.base().set_rotation(yaw, pitch, packet.head_yaw);

        // Send the position update to the Java server
        session.send_position_rotation(x, y, z, yaw, pitch, packet.on_ground);

        tracing::trace!(
            "Player move: ({:.2}, {:.2}, {:.2}) pitch={:.1} yaw={:.1} on_ground={}",
            x,
            y,
            z,
            pitch,
            yaw,
            packet.on_ground
        );
    }
}

impl BedrockMovePlayerTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockMovePlayerTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ServerboundMovePlayerPacket {
            runtime_entity_id: 1,
            x: 0.0,
            y: 64.0,
            z: 0.0,
            pitch: 0.0,
            yaw: 0.0,
            head_yaw: 0.0,
            mode: MoveMode::Normal,
            on_ground: true,
            riding_runtime_entity_id: 0,
            teleport_cause: TeleportCause::Unknown,
            teleport_source_entity_type: 0,
            tick: 0,
        };
        assert!(packet.on_ground);
    }
}
