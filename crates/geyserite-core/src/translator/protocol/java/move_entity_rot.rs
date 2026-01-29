//! Java entity rotation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityRotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityRotTranslator.java
//!
//! Handles entity rotation-only updates from the Java server.

use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

use geyserite_protocol_java::packets::clientbound::ClientboundMoveEntityRotPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java entity rotation packets to Bedrock MoveEntityDelta packets
pub struct JavaMoveEntityRotTranslator;

impl PacketTranslator<ClientboundMoveEntityRotPacket> for JavaMoveEntityRotTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveEntityRotPacket) {
        // Use session method to find entity (includes session player check)
        let entity = match session.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("MoveEntityRot for unknown entity {}", packet.entity_id);
                return;
            }
        };

        // Get current rotation for change detection
        let old_yaw = entity.yaw();
        let old_pitch = entity.pitch();

        // Update entity rotation
        entity.update_rotation(packet.yaw, packet.pitch, packet.on_ground);

        // Build packet matching Java's moveRelativeRaw behavior
        // Java: updateRotation → updatePositionAndRotation(0,0,0,...) → moveRelative → moveRelativeRaw
        // moveRelativeRaw always sends a packet, setting flags for changed values
        let mut move_packet = MoveEntityDeltaPacket::new(entity.geyser_id());

        if packet.pitch != old_pitch {
            move_packet.set_flag(MoveEntityDeltaFlag::HasPitch, true);
            move_packet.pitch = packet.pitch;
        }
        if packet.yaw != old_yaw {
            move_packet.set_flag(MoveEntityDeltaFlag::HasYaw, true);
            move_packet.yaw = packet.yaw;
        }
        // Java also checks headYaw != this.headYaw - head_yaw comes from getHeadYaw()
        // which is unchanged by this packet, so this flag won't be set here

        if packet.on_ground {
            move_packet.set_flag(MoveEntityDeltaFlag::OnGround, true);
        }

        // Java always sends the packet even with no flags set
        session.send_packet(&move_packet);
    }
}
