//! Java teleport entity translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaTeleportEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaTeleportEntityTranslator.java
//!
//! Handles teleporting entities to new absolute positions.

use geyserite_protocol_java::packets::ClientboundTeleportEntityPacket;

use crate::entity::Vec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java teleport entity packets
pub struct JavaTeleportEntityTranslator;

impl PacketTranslator<ClientboundTeleportEntityPacket> for JavaTeleportEntityTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundTeleportEntityPacket) {
        use bedrockrs_proto::v786::packets::MoveActorAbsolutePacket;
        use bedrockrs_proto::v786::types::{ActorRuntimeID, MoveActorAbsoluteData};
        use bedrockrs_proto::v786::GamePackets;

        // Get the entity from cache
        let entity_cache = session.entity_cache().read();
        let entity = match entity_cache.get_entity_by_java_id(packet.id) {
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

        // Convert rotation to Bedrock byte angles (0-255 mapped to 0-360 degrees)
        let rotation_x = ((packet.x_rot * 256.0 / 360.0) as i32 & 0xFF) as i8;
        let rotation_y = ((packet.y_rot * 256.0 / 360.0) as i32 & 0xFF) as i8;
        let rotation_y_head = rotation_y; // Head rotation same as body for teleport

        // Header flags:
        // 0x01 = on ground
        // 0x02 = teleport
        let mut header: i8 = 0x02; // Teleport flag
        if packet.on_ground {
            header |= 0x01;
        }

        // Send MoveActorAbsolutePacket to Bedrock
        let move_packet = MoveActorAbsolutePacket {
            move_data: MoveActorAbsoluteData {
                actor_runtime_id: ActorRuntimeID(entity.geyser_id()),
                header,
                position: vek::Vec3::new(packet.x as f32, packet.y as f32, packet.z as f32),
                rotation_x,
                rotation_y,
                rotation_y_head,
            },
        };

        session.queue_upstream_packet(GamePackets::MoveActorAbsolute(move_packet));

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
