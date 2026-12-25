//! Java entity rotation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityRotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityRotTranslator.java
//!
//! Handles entity rotation-only updates from the Java server.
//! Java: updateRotation() → updatePositionAndRotation(0,0,0,...) → moveRelative(0,0,0, yaw, pitch, headYaw, onGround)

use geyserite_protocol_java::packets::clientbound::ClientboundMoveEntityRotPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java entity rotation packets to Bedrock MoveEntityDelta packets
pub struct JavaMoveEntityRotTranslator;

impl PacketTranslator<ClientboundMoveEntityRotPacket> for JavaMoveEntityRotTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveEntityRotPacket) {
        let entity = match session.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("MoveEntityRot for unknown entity {}", packet.entity_id);
                return;
            }
        };

        // Java: updateRotation → updatePositionAndRotation(0,0,0,...) → moveRelative(0,0,0, yaw, pitch, headYaw, onGround)
        let head_yaw = entity.head_yaw();
        entity.move_relative(
            0.0,
            0.0,
            0.0,
            entity.bedrock_yaw(packet.yaw),
            packet.pitch,
            head_yaw,
            packet.on_ground,
            session,
        );
    }
}
