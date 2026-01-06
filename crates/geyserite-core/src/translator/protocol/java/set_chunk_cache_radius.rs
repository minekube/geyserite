//! Java SetChunkCacheRadius translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSetChunkCacheRadiusTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSetChunkCacheRadiusTranslator.java
//!
//! Updates the client's view distance/render distance setting.

use geyserite_protocol_java::packets::clientbound::ClientboundSetChunkCacheRadiusPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java set chunk cache radius packets to update server render distance
pub struct JavaSetChunkCacheRadiusTranslator;

impl PacketTranslator<ClientboundSetChunkCacheRadiusPacket> for JavaSetChunkCacheRadiusTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetChunkCacheRadiusPacket) {
        session.set_server_render_distance(packet.view_distance);
        tracing::debug!("Server render distance set to {}", packet.view_distance);
    }
}
