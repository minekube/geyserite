//! Java ForgetLevelChunk translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaForgetLevelChunkTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaForgetLevelChunkTranslator.java
//!
//! Handles chunk unloading from the Java server.

use geyserite_protocol_java::packets::clientbound::ClientboundForgetLevelChunkPacket;

use crate::session::cache::chunk_cache::ChunkPosition;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java forget level chunk packets
///
/// Removes the chunk from cache and sends an empty chunk to the Bedrock client.
pub struct JavaForgetLevelChunkTranslator;

impl PacketTranslator<ClientboundForgetLevelChunkPacket> for JavaForgetLevelChunkTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundForgetLevelChunkPacket) {
        let chunk_x = packet.x;
        let chunk_z = packet.z;

        // Remove chunk from cache
        {
            let mut chunk_cache = session.chunk_cache().write();
            chunk_cache.remove_chunk(ChunkPosition::new(chunk_x, chunk_z));
        }

        // Remove skulls in the unloaded chunk
        {
            let skull_positions = session.skull_cache().read().positions_in_chunk(chunk_x, chunk_z);
            let mut skull_cache = session.skull_cache().write();
            for position in skull_positions {
                skull_cache.remove_skull(&position);
            }
        }

        // Send empty chunk to Bedrock client to clear it
        crate::util::chunk::send_empty_chunk(session, chunk_x, chunk_z, false);

        tracing::debug!("Unloading chunk ({}, {})", chunk_x, chunk_z);
    }
}
