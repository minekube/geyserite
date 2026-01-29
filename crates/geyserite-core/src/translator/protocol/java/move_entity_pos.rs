//! Java entity position translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosTranslator.java
//!
//! Handles relative entity position updates from the Java server.
//! Java: updatePosition() → moveRelative(dx, dy, dz, yaw, pitch, headYaw, onGround)

use geyserite_protocol_java::packets::clientbound::ClientboundMoveEntityPosPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java entity position packets to Bedrock MoveEntityDelta packets
pub struct JavaMoveEntityPosTranslator;

impl PacketTranslator<ClientboundMoveEntityPosPacket> for JavaMoveEntityPosTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveEntityPosPacket) {
        let entity = match session.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("MoveEntityPos for unknown entity {}", packet.entity_id);
                return;
            }
        };

        // Java: updatePosition → moveRelative(dx, dy, dz, yaw, pitch, headYaw, onGround)
        // The entity's move_relative handles lerping for living entities and
        // sends MoveEntityDeltaPacket directly for non-lerp cases.
        let head_yaw = entity.head_yaw();
        entity.move_relative(
            packet.delta_x,
            packet.delta_y,
            packet.delta_z,
            entity.yaw(),
            entity.pitch(),
            head_yaw,
            packet.on_ground,
            session,
        );
    }
}
