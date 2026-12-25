//! Sets how long titles are shown
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/title/JavaSetTitlesAnimationTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/title/JavaSetTitlesAnimationTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundSetTitlesAnimationPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaSetTitlesAnimationTranslator;

impl PacketTranslator<ClientboundSetTitlesAnimationPacket> for JavaSetTitlesAnimationTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetTitlesAnimationPacket) {
        session.world_cache().set_title_times(session, packet.fade_in, packet.stay, packet.fade_out);
    }
}
