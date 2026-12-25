//! Gives a server the cookie it asks for
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaCookieRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaCookieRequestTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundCookieRequestPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaCookieRequestTranslator;

impl PacketTranslator<ClientboundCookieRequestPacket> for JavaCookieRequestTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCookieRequestPacket) {
        let cookie = session.get_cookie(&packet.key);
        session.send_cookie_response(packet.key, cookie);
    }
}
