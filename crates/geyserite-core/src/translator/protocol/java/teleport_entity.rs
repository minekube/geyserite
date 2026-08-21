//! Java teleport entity translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaTeleportEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaTeleportEntityTranslator.java
//!
//! Handles teleporting entities to new absolute positions.

use bedrock_protocol_rs::packet::{MoveEntityAbsolutePacket};
        use bedrock_protocol_rs::types::Vector3f;
use geyserite_protocol_java::packets::ClientboundTeleportEntityPacket;

use crate::entity::Vec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java teleport entity packets
pub struct JavaTeleportEntityTranslator;

impl PacketTranslator<ClientboundTeleportEntityPacket> for JavaTeleportEntityTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundTeleportEntityPacket) {
        // Use session method to find entity (includes session player check)
        let entity = match session.get_entity_by_java_id(packet.id) {
            Some(e) => e,
            None => {
                tracing::debug!(
                    "TeleportEntity for unknown entity {} (not in cache)",
                    packet.id
                );
                return;
            }
        };

        // Update entity's position
        let new_pos = Vec3f::new(packet.x as f32, packet.y as f32, packet.z as f32);
        entity.base().set_position(new_pos);
        entity.base().set_rotation(packet.y_rot, packet.x_rot, packet.y_rot);
        entity.base().set_on_ground(packet.on_ground);

        // Send MoveEntityAbsolutePacket to Bedrock
        // Note: Vector3f rotation contains (pitch, yaw, head_yaw) in degrees
        let move_packet = MoveEntityAbsolutePacket {
            runtime_entity_id: entity.geyser_id(),
            position: Vector3f::new(packet.x as f32, packet.y as f32, packet.z as f32),
            rotation: Vector3f::new(packet.x_rot, packet.y_rot, packet.y_rot), // pitch, yaw, head_yaw
            on_ground: packet.on_ground,
            teleported: true,
            force_move: false,
            force_completion: false,
        };

        session.send_packet(&move_packet);

        tracing::debug!(
            "Teleported entity {} to ({:.2}, {:.2}, {:.2}) yaw={:.1} pitch={:.1} on_ground={}",
            packet.id,
            packet.x,
            packet.y,
            packet.z,
            packet.y_rot,
            packet.x_rot,
            packet.on_ground
        );
    }
}

impl JavaTeleportEntityTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaTeleportEntityTranslator {
    fn default() -> Self {
        Self::new()
    }
}
