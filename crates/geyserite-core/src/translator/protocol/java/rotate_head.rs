//! Java RotateHead translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaRotateHeadTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaRotateHeadTranslator.java
//!
//! Handles entity head rotation updates.
//! Java: updateHeadLookRotation(headYaw) → moveRelativeRaw(0,0,0, yaw, pitch, headYaw, onGround)

use geyserite_protocol_java::packets::clientbound::ClientboundRotateHeadPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java rotate head packets
pub struct JavaRotateHeadTranslator;

impl PacketTranslator<ClientboundRotateHeadPacket> for JavaRotateHeadTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRotateHeadPacket) {
        let entity = match session.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => return,
        };

        // Convert from protocol rotation (steps of 1/256 of a full turn) to degrees
        let head_yaw = (packet.head_yaw as f32) * (360.0 / 256.0);

        if session.is_session_player(packet.entity_id) && session.player_entity().vehicle().is_some() {
            entity.base().set_head_yaw(head_yaw);
            return;
        }

        // Java: updateHeadLookRotation → moveRelativeRaw(0,0,0, yaw, pitch, headYaw, onGround)
        entity.move_relative(
            0.0,
            0.0,
            0.0,
            entity.yaw(),
            entity.pitch(),
            head_yaw,
            entity.is_on_ground(),
            session,
        );
    }
}
