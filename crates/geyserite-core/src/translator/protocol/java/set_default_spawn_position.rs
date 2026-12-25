//! Java set default spawn position translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSetDefaultSpawnPositionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSetDefaultSpawnPositionTranslator.java
//!
//! Handles world spawn position updates from the Java server.
//! Sends a SetSpawnPositionPacket to the Bedrock client for compass direction and respawn point.

use bedrock_protocol_rs::packet::{SetSpawnPositionPacket, SpawnType};
use geyserite_protocol_java::packets::clientbound::ClientboundSetDefaultSpawnPositionPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::java_to_bedrock;

/// Translates Java set default spawn position packets
///
/// When the Java server sets the world spawn point, we send a SetSpawnPositionPacket
/// to the Bedrock client so compasses point correctly and respawning works.
pub struct JavaSetDefaultSpawnPositionTranslator;

impl PacketTranslator<ClientboundSetDefaultSpawnPositionPacket>
    for JavaSetDefaultSpawnPositionTranslator
{
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetDefaultSpawnPositionPacket) {
        let position = &packet.global_pos.position;
        let dimension_id = java_to_bedrock(&packet.global_pos.dimension);

        let spawn_position_packet = SetSpawnPositionPacket {
            spawn_type: SpawnType::World,
            block_position_x: position.x,
            block_position_y: position.y,
            block_position_z: position.z,
            dimension_id,
            // Says that this is no spawn of the player
            spawn_position_x: i32::MIN,
            spawn_position_y: i32::MIN,
            spawn_position_z: i32::MIN,
        };

        session.send_packet(&spawn_position_packet);
    }
}
