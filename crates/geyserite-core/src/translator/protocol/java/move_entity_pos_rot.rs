//! Java entity position and rotation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosRotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosRotTranslator.java
//!
//! Handles combined entity position and rotation updates from the Java server.

use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

use geyserite_protocol_java::packets::clientbound::ClientboundMoveEntityPosRotPacket;

use crate::entity::Entity;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java entity position+rotation packets to Bedrock MoveEntityDelta packets
pub struct JavaMoveEntityPosRotTranslator;

impl PacketTranslator<ClientboundMoveEntityPosRotPacket> for JavaMoveEntityPosRotTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveEntityPosRotPacket) {
        // Look up entity in cache
        let entity = match session.entity_cache().read().get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("MoveEntityPosRot for unknown entity {}", packet.entity_id);
                return;
            }
        };

        // Get old values for change detection
        let old_yaw = entity.yaw();
        let old_pitch = entity.pitch();
        let head_yaw = entity.head_yaw();

        // Update entity state
        let new_pos = entity.update_position_and_rotation(
            packet.delta_x,
            packet.delta_y,
            packet.delta_z,
            packet.yaw,
            packet.pitch,
            packet.on_ground,
        );

        // Build the packet using builder pattern, setting flags manually for conditional fields
        let mut move_packet = MoveEntityDeltaPacket::new(entity.geyser_id());

        // Set position flags and values conditionally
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

        // Set rotation flags and values conditionally
        // MoveEntityDeltaPacket stores angles as f32 degrees - serialization handles byte conversion
        if packet.pitch != old_pitch {
            move_packet.set_flag(MoveEntityDeltaFlag::HasPitch, true);
            move_packet.pitch = packet.pitch;
        }
        if packet.yaw != old_yaw {
            move_packet.set_flag(MoveEntityDeltaFlag::HasYaw, true);
            move_packet.yaw = packet.yaw;
        }

        // Always include head yaw for consistency
        move_packet.set_flag(MoveEntityDeltaFlag::HasHeadYaw, true);
        move_packet.head_yaw = head_yaw;

        // Set on ground flag
        move_packet.set_flag(MoveEntityDeltaFlag::OnGround, packet.on_ground);

        session.send_packet(&move_packet);
    }
}
