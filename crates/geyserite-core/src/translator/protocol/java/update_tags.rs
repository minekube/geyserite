//! Update tags translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateTagsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaUpdateTagsTranslator.java
//!
//! Loads server tags into the session's tag cache.

use geyserite_protocol_java::packets::ClientboundUpdateTagsPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaUpdateTagsTranslator;

impl PacketTranslator<ClientboundUpdateTagsPacket> for JavaUpdateTagsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateTagsPacket) {
        session.tag_cache().load_tags(packet.tags);
    }
}
