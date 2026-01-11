//! Java set chunk cache center translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSetChunkCacheCenterTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSetChunkCacheCenterTranslator.java

use crate::session::GeyserSession;
use crate::translator::protocol::PacketTranslator;
use geyserite_protocol_java::packets::clientbound::JavaSetChunkCacheCenterPacket;

/// Java set chunk cache center translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSetChunkCacheCenterTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSetChunkCacheCenterTranslator.java
pub struct JavaSetChunkCacheCenterTranslator;

impl PacketTranslator<JavaSetChunkCacheCenterPacket> for JavaSetChunkCacheCenterTranslator {
    fn translate(&self, _session: &mut GeyserSession, _packet: &JavaSetChunkCacheCenterPacket) {
        // Empty implementation as in Java
    }
}
