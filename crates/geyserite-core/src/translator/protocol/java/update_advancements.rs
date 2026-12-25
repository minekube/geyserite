//! Stores the advancements of the player and tells them about new ones
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateAdvancementsTranslator.java

use bedrock_protocol_rs::packet::ToastRequestPacket;
pub use geyserite_protocol_java::packets::clientbound::ClientboundUpdateAdvancementsPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaUpdateAdvancementsTranslator;

impl PacketTranslator<ClientboundUpdateAdvancementsPacket> for JavaUpdateAdvancementsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateAdvancementsPacket) {
        let cache = session.advancements_cache();
        if packet.reset {
            cache.reset();
        }
        for removed in &packet.removed {
            cache.remove(removed);
        }
        let updated: Vec<_> = packet.progress.iter().map(|(id, _)| id.clone()).collect();
        for (id, criteria) in packet.progress {
            cache.update_progress(id, criteria);
        }
        for advancement in packet.advancements {
            cache.add(advancement);
        }

        // The player already knows about the advancements they have when they join
        if packet.reset {
            return;
        }
        for id in updated {
            if let Some((title, content)) = cache.toast(&id, &session.locale()) {
                session.send_packet(&ToastRequestPacket::new(title, content));
            }
        }
    }
}
