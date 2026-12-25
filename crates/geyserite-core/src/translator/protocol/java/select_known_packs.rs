//! Java select known packs translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaSelectKnownPacksTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaSelectKnownPacksTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundSelectKnownPacksPacket;
use geyserite_protocol_java::packets::serverbound::ServerboundSelectKnownPacksPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Tells the server that no data pack is known.
///
/// A server leaves out the registries of the packs that a client knows. Java fills those in from
/// the default registries of MCProtocolLib, which don't come with Geyserite. So here the server
/// always has to send them, or the registries would be empty.
pub struct JavaSelectKnownPacksTranslator;

impl PacketTranslator<ClientboundSelectKnownPacksPacket> for JavaSelectKnownPacksTranslator {
    fn translate(&self, session: &GeyserSession, _: ClientboundSelectKnownPacksPacket) {
        session.send_java_packet(&ServerboundSelectKnownPacksPacket::new(Vec::new()));
    }
}
