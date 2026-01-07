//! Java entity position translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosTranslator.java
//!
//! Handles relative entity position updates from the Java server.

use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

use geyserite_protocol_java::packets::clientbound::ClientboundMoveEntityPosPacket;

use crate::entity::Entity;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java entity position packets to Bedrock MoveEntityDelta packets
pub struct JavaMoveEntityPosTranslator;

impl PacketTranslator<ClientboundMoveEntityPosPacket> for JavaMoveEntityPosTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveEntityPosPacket) {
        // Look up entity in cache
        let entity = match session.entity_cache().read().get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("MoveEntityPos for unknown entity {}", packet.entity_id);
                return;
            }
        };

        // Store previous rotation (we only update position)
        let yaw = entity.yaw();
        let pitch = entity.pitch();
        let head_yaw = entity.head_yaw();

        // Update entity state
        let new_pos = entity.update_position(
            packet.delta_x,
            packet.delta_y,
            packet.delta_z,
            packet.on_ground,
        );

        // Build the MoveEntityDeltaPacket
        let mut move_packet = MoveEntityDeltaPacket::new(entity.geyser_id());

        // Set position flags and values only for non-zero deltas
        if packet.delta_x != 0.0 {
            move_packet.set_flag(MoveEntityDeltaFlag::HasX, true);
            move_packet.x = new_pos.x;
        }
        if packet.delta_y != 0.0 {
            move_packet.set_flag(MoveEntityDeltaFlag::HasY, true);
            move_packet.y = new_pos.y;
        }
        if packet.delta_z != 0.0 {
            move_packet.set_flag(MoveEntityDeltaFlag::HasZ, true);
            move_packet.z = new_pos.z;
        }

        // Set on ground flag
        move_packet.set_flag(MoveEntityDeltaFlag::OnGround, packet.on_ground);

        // Set rotation values (the packet handles degree to byte conversion internally)
        move_packet.pitch = pitch;
        move_packet.yaw = yaw;
        move_packet.head_yaw = head_yaw;

        session.send_packet(&move_packet);
    }
}
