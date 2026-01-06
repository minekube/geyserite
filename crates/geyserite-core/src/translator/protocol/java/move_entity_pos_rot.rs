//! Java entity position and rotation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosRotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosRotTranslator.java
//!
//! Handles combined entity position and rotation updates from the Java server.

use bedrockrs_proto::v786::types::{ActorRuntimeID, MoveActorDeltaData};
use bedrockrs_proto::v786::packets::MoveActorDeltaPacket;
use bedrockrs_proto::v786::GamePackets;

use geyserite_protocol_java::packets::clientbound::ClientboundMoveEntityPosRotPacket;

use crate::entity::{degrees_to_bedrock_rotation, Entity};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// MoveActorDelta header flags
const HAS_X: u16 = 0x01;
const HAS_Y: u16 = 0x02;
const HAS_Z: u16 = 0x04;
const HAS_PITCH: u16 = 0x08;
const HAS_YAW: u16 = 0x10;
const ON_GROUND: u16 = 0x20;

/// Translates Java entity position+rotation packets to Bedrock MoveActorDelta packets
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

        // Build header flags
        let mut header: u16 = 0;
        if packet.delta_x != 0.0 {
            header |= HAS_X;
        }
        if packet.delta_y != 0.0 {
            header |= HAS_Y;
        }
        if packet.delta_z != 0.0 {
            header |= HAS_Z;
        }
        if packet.pitch != old_pitch {
            header |= HAS_PITCH;
        }
        if packet.yaw != old_yaw {
            header |= HAS_YAW;
        }
        if packet.on_ground {
            header |= ON_GROUND;
        }

        // Send Bedrock packet
        let move_packet = MoveActorDeltaPacket {
            move_data: MoveActorDeltaData {
                actor_runtime_id: ActorRuntimeID(entity.geyser_id()),
                header,
                position_x: new_pos.x,
                position_y: new_pos.y,
                position_z: new_pos.z,
                rotation_x: degrees_to_bedrock_rotation(packet.pitch),
                rotation_y: degrees_to_bedrock_rotation(packet.yaw),
                rotation_y_head: degrees_to_bedrock_rotation(head_yaw),
            },
        };

        session.queue_upstream_packet(GamePackets::MoveActorDelta(move_packet));
    }
}
