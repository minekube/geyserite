//! Java SetChunkCacheCenter translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSetChunkCacheCenterTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSetChunkCacheCenterTranslator.java
//!
//! Updates the center position for chunk loading.

use geyserite_protocol_java::packets::clientbound::ClientboundSetChunkCacheCenterPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::chunk;

/// Translates Java set chunk cache center packets
pub struct JavaSetChunkCacheCenterTranslator;

impl PacketTranslator<ClientboundSetChunkCacheCenterPacket> for JavaSetChunkCacheCenterTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetChunkCacheCenterPacket) {
        // Only update chunk position on initial spawn when last position is unknown
        if !session.is_spawned() && session.last_chunk_position().is_none() {
            // Convert chunk coordinates to block coordinates (chunks are 16x16)
            let block_x = packet.chunk_x << 4;
            let block_z = packet.chunk_z << 4;

            // Use Y=64 as a reasonable spawn height (Java uses this as default)
            chunk::update_chunk_position(session, block_x, 64, block_z);
        }
    }
}
