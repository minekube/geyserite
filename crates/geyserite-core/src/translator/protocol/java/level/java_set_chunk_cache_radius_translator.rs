//! Java set chunk cache radius translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSetChunkCacheRadiusTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSetChunkCacheRadiusTranslator.java

use crate::session::GeyserSession;
use crate::translator::protocol::PacketTranslator;
use geyserite_protocol_java::packets::clientbound::JavaSetChunkCacheRadiusPacket;

/// Java set chunk cache radius translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSetChunkCacheRadiusTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSetChunkCacheRadiusTranslator.java
pub struct JavaSetChunkCacheRadiusTranslator;

impl PacketTranslator<JavaSetChunkCacheRadiusPacket> for JavaSetChunkCacheRadiusTranslator {
    fn translate(&self, session: &mut GeyserSession, packet: &JavaSetChunkCacheRadiusPacket) {
        session.set_server_render_distance(packet.view_distance);
    }
}
