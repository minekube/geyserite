//! Java update advancements translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateAdvancementsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaUpdateAdvancementsTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundUpdateAdvancementsPacket;

use crate::session::GeyserSession;
use crate::text::MinecraftLocale;
use crate::translator::text::convert_message;
use crate::translator::PacketTranslator;

pub struct JavaUpdateAdvancementsTranslator;

impl PacketTranslator<ClientboundUpdateAdvancementsPacket> for JavaUpdateAdvancementsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateAdvancementsPacket) {
        let reset = packet.reset;
        let progressed: Vec<String> = packet.progress.iter().map(|(id, _)| id.clone()).collect();
        session.advancements_cache().update(packet);

        // Nothing is granted when the server sends everything again
        if !reset {
            send_toasts(session, &progressed);
        }
    }
}

fn send_toasts(session: &GeyserSession, progressed: &[String]) {
    let locale = session.locale();
    for advancement in session.advancements_cache().earned_with_toast(progressed) {
        let title = MinecraftLocale::get_locale_string(&format!("advancements.toast.{}", advancement.kind.name()), &locale);
        session.send_toast(
            format!("{}{title}", advancement.display_color()),
            convert_message(&advancement.title, &locale),
        );
    }
}
