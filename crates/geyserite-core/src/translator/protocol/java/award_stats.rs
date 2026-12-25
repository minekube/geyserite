//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaAwardStatsTranslator.java

pub use geyserite_protocol_java::packets::ClientboundAwardStatsPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::statistics;

pub struct JavaAwardStatsTranslator;

impl PacketTranslator<ClientboundAwardStatsPacket> for JavaAwardStatsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundAwardStatsPacket) {
        let statistics = packet.statistics.into_iter();
        session.update_statistics(statistics.map(|(it, value)| ((it.category, it.stat_id), value)));

        if session.is_waiting_for_statistics() {
            session.set_waiting_for_statistics(false);
            statistics::send_menu(session);
        }
    }
}
