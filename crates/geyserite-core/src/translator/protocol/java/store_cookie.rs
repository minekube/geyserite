//! Keeps a cookie of a server for the server the player is sent to
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaStoreCookieTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaStoreCookieTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundStoreCookiePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaStoreCookieTranslator;

impl PacketTranslator<ClientboundStoreCookiePacket> for JavaStoreCookieTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundStoreCookiePacket) {
        session.set_cookie(packet.key, packet.value);
    }
}
