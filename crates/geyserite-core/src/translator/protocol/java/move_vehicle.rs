//! Java move vehicle translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveVehicleTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveVehicleTranslator.java
//!
//! Handles vehicle movement updates from the server.

use bedrock_protocol_rs::packet::{MoveEntityAbsolutePacket, Vector3f};

use crate::entity::Vec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java move vehicle packet
#[derive(Debug, Clone)]
pub struct ClientboundMoveVehiclePacket {
    /// X position
    pub x: f64,
    /// Y position
    pub y: f64,
    /// Z position
    pub z: f64,
    /// Yaw rotation
    pub yaw: f32,
    /// Pitch rotation
    pub pitch: f32,
}

/// Translator for Java move vehicle packets
pub struct JavaMoveVehicleTranslator;

impl PacketTranslator<ClientboundMoveVehiclePacket> for JavaMoveVehicleTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveVehiclePacket) {
        // Get the vehicle entity the player is riding
        let vehicle_geyser_id = match session.player_entity().vehicle() {
            Some(id) => id,
            None => {
                tracing::trace!("Received vehicle move but player is not in a vehicle");
                return;
            }
        };

        // Look up the entity in the cache
        let entity = match session.entity_cache().read().get_entity_by_geyser_id(vehicle_geyser_id) {
            Some(e) => e,
            None => {
                tracing::debug!(
                    "Vehicle entity not found in cache: geyser_id={}",
                    vehicle_geyser_id
                );
                return;
            }
        };

        let position = Vec3f::new(packet.x as f32, packet.y as f32, packet.z as f32);

        // Update entity state
        entity.base().move_absolute(
            position,
            packet.yaw,
            packet.pitch,
            false,  // isOnGround
            true,   // teleported
        );

        // Send MoveEntityAbsolutePacket to Bedrock client
        // Teleported=true ensures smooth movement for vehicles
        let move_packet = MoveEntityAbsolutePacket {
            runtime_entity_id: vehicle_geyser_id,
            position: Vector3f::new(position.x, position.y, position.z),
            rotation: Vector3f::new(packet.pitch, packet.yaw, entity.base().head_yaw()),
            on_ground: false,
            teleported: true,
            force_move: false,
        };

        session.send_packet(&move_packet);

        tracing::trace!(
            "Vehicle {} moved to ({}, {}, {}) yaw={} pitch={}",
            vehicle_geyser_id,
            packet.x,
            packet.y,
            packet.z,
            packet.yaw,
            packet.pitch
        );
    }
}

impl JavaMoveVehicleTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaMoveVehicleTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundMoveVehiclePacket {
            x: 0.0,
            y: 64.0,
            z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
        };
        assert_eq!(packet.y, 64.0);
    }
}
