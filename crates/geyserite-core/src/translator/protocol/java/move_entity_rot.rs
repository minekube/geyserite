//! Java entity rotation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityRotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityRotTranslator.java
//!
//! Handles entity rotation-only updates from the Java server.

use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

use geyserite_protocol_java::packets::clientbound::ClientboundMoveEntityRotPacket;

use crate::entity::Entity;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java entity rotation packets to Bedrock MoveEntityDelta packets
pub struct JavaMoveEntityRotTranslator;

impl PacketTranslator<ClientboundMoveEntityRotPacket> for JavaMoveEntityRotTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveEntityRotPacket) {
        // Look up entity in cache
        let entity = match session.entity_cache().read().get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("MoveEntityRot for unknown entity {}", packet.entity_id);
                return;
            }
        };

        // Get current position (rotation-only update, position unchanged)
        let pos = entity.position();
        let old_yaw = entity.yaw();
        let old_pitch = entity.pitch();
        let head_yaw = entity.head_yaw();

        // Update entity rotation
        entity.update_rotation(packet.yaw, packet.pitch, packet.on_ground);

        // Build packet with flags for changed rotations only
        let mut move_packet = MoveEntityDeltaPacket::new(entity.geyser_id());

        // Set on_ground flag
        move_packet.set_flag(MoveEntityDeltaFlag::OnGround, packet.on_ground);

        // Only set rotation flags if values changed
        // Note: MoveEntityDeltaPacket stores angles in degrees and converts to bytes during serialization
        if packet.pitch != old_pitch {
            move_packet.set_flag(MoveEntityDeltaFlag::HasPitch, true);
            move_packet.pitch = packet.pitch;
        }
        if packet.yaw != old_yaw {
            move_packet.set_flag(MoveEntityDeltaFlag::HasYaw, true);
            move_packet.yaw = packet.yaw;
        }

        // Always include head yaw if we have yaw (for consistency)
        if packet.yaw != old_yaw {
            move_packet.set_flag(MoveEntityDeltaFlag::HasHeadYaw, true);
            move_packet.head_yaw = head_yaw;
        }

        // Only send if there's something to update
        if move_packet.flags == 0 {
            return;
        }

        // For rotation-only updates, we still need position in v419+ format
        // but don't set HasX/HasY/HasZ flags - they stay false
        move_packet.x = pos.x;
        move_packet.y = pos.y;
        move_packet.z = pos.z;

        session.send_packet(&move_packet);
    }
}
