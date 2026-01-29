//! Java RotateHead translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaRotateHeadTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaRotateHeadTranslator.java
//!
//! Handles entity head rotation updates.
//! In Java, updateHeadLookRotation calls moveRelativeRaw(0,0,0, yaw, pitch, headYaw, onGround)
//! which sends a MoveEntityDeltaPacket.

use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};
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

        // Get current state
        let old_head_yaw = entity.head_yaw();
        let yaw = entity.yaw();
        let pitch = entity.pitch();
        let on_ground = entity.is_on_ground();

        // Update entity internal state
        entity.base().set_head_yaw(head_yaw);

        // Java's updateHeadLookRotation calls moveRelativeRaw(0,0,0, yaw, pitch, headYaw, onGround)
        // which always sends a MoveEntityDeltaPacket with changed rotation flags.
        let mut move_packet = MoveEntityDeltaPacket::new(entity.geyser_id());

        // Only set rotation flags for values that actually changed (matching Java's moveRelativeRaw)
        if pitch != entity.pitch() {
            move_packet.set_flag(MoveEntityDeltaFlag::HasPitch, true);
            move_packet.pitch = pitch;
        }
        if yaw != entity.yaw() {
            move_packet.set_flag(MoveEntityDeltaFlag::HasYaw, true);
            move_packet.yaw = yaw;
        }
        if head_yaw != old_head_yaw {
            move_packet.set_flag(MoveEntityDeltaFlag::HasHeadYaw, true);
            move_packet.head_yaw = head_yaw;
        }
        if on_ground {
            move_packet.set_flag(MoveEntityDeltaFlag::OnGround, true);
        }

        session.send_packet(&move_packet);
    }
}
