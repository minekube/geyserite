//! Java set default spawn position translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSetDefaultSpawnPositionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSetDefaultSpawnPositionTranslator.java
//!
//! Handles world spawn position updates from the Java server.
//! Sends a SetSpawnPositionPacket to the Bedrock client for compass direction and respawn point.

use bedrockrs_proto::v786::enums::SpawnPositionType;
use bedrockrs_proto::v786::packets::SetSpawnPositionPacket;
use bedrockrs_proto::v786::types::NetworkBlockPosition;
use bedrockrs_proto::v786::GamePackets;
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
            spawn_position_type: SpawnPositionType::WorldSpawn,
            block_position: NetworkBlockPosition {
                x: position.x,
                y: position.y as u32,
                z: position.z,
            },
            dimension_type: dimension_id,
            spawn_block_pos: NetworkBlockPosition {
                x: position.x,
                y: position.y as u32,
                z: position.z,
            },
        };

        session.queue_upstream_packet(GamePackets::SetSpawnPosition(spawn_position_packet));
    }
}
