//! Java award stats translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaAwardStatsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaAwardStatsTranslator.java

use geyserite_protocol_java::packets::ClientboundAwardStatsPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::statistics::build_and_send_statistics_menu;

pub struct JavaAwardStatsTranslator;

impl PacketTranslator<ClientboundAwardStatsPacket> for JavaAwardStatsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundAwardStatsPacket) {
        session.update_statistics(packet.statistics);

        if session.is_waiting_for_statistics() {
            session.set_waiting_for_statistics(false);
            build_and_send_statistics_menu(session);
        }
    }
}
