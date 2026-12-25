//! Java entity position and rotation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosRotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosRotTranslator.java
//!
//! Handles combined entity position and rotation updates from the Java server.
//! Java: updatePositionAndRotation() → moveRelative(dx, dy, dz, yaw, pitch, headYaw, onGround)

use geyserite_protocol_java::packets::clientbound::ClientboundMoveEntityPosRotPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java entity position+rotation packets to Bedrock MoveEntityDelta packets
pub struct JavaMoveEntityPosRotTranslator;

impl PacketTranslator<ClientboundMoveEntityPosRotPacket> for JavaMoveEntityPosRotTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveEntityPosRotPacket) {
        let entity = match session.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("MoveEntityPosRot for unknown entity {}", packet.entity_id);
                return;
            }
        };

        // Java: updatePositionAndRotation → moveRelative(dx, dy, dz, yaw, pitch, headYaw, onGround)
        let head_yaw = entity.head_yaw();
        let [delta_x, delta_y, delta_z] = packet.delta.total();
        entity.move_relative(
            delta_x,
            delta_y,
            delta_z,
            entity.bedrock_yaw(packet.yaw),
            packet.pitch,
            head_yaw,
            packet.on_ground,
            session,
        );
    }
}
