//! Java entity rotation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityRotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityRotTranslator.java
//!
//! Handles entity rotation-only updates from the Java server.

use bedrockrs_proto::v786::types::{ActorRuntimeID, MoveActorDeltaData};
use bedrockrs_proto::v786::packets::MoveActorDeltaPacket;
use bedrockrs_proto::v786::GamePackets;

use geyserite_protocol_java::packets::clientbound::ClientboundMoveEntityRotPacket;

use crate::entity::{degrees_to_bedrock_rotation, Entity};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// MoveActorDelta header flags
const HAS_PITCH: u16 = 0x08;
const HAS_YAW: u16 = 0x10;
const ON_GROUND: u16 = 0x20;

/// Translates Java entity rotation packets to Bedrock MoveActorDelta packets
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

        // Build header flags - only include changed rotations
        let mut header: u16 = 0;
        if packet.pitch != old_pitch {
            header |= HAS_PITCH;
        }
        if packet.yaw != old_yaw {
            header |= HAS_YAW;
        }
        if packet.on_ground {
            header |= ON_GROUND;
        }

        // Only send if there's something to update
        if header == 0 && !packet.on_ground {
            return;
        }

        // Send Bedrock packet
        let move_packet = MoveActorDeltaPacket {
            move_data: MoveActorDeltaData {
                actor_runtime_id: ActorRuntimeID(entity.geyser_id()),
                header,
                position_x: pos.x,
                position_y: pos.y,
                position_z: pos.z,
                rotation_x: degrees_to_bedrock_rotation(packet.pitch),
                rotation_y: degrees_to_bedrock_rotation(packet.yaw),
                rotation_y_head: degrees_to_bedrock_rotation(head_yaw),
            },
        };

        session.queue_upstream_packet(GamePackets::MoveActorDelta(move_packet));
    }
}
