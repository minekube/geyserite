//! Java update advancements translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateAdvancementsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaUpdateAdvancementsTranslator.java

use bedrock_protocol_rs::packet::ToastRequestPacket;
use geyserite_protocol_java::packets::ClientboundUpdateAdvancementsPacket;

use crate::session::GeyserSession;
use crate::text::MinecraftLocale;
use crate::translator::text::convert_message;
use crate::translator::PacketTranslator;

pub struct JavaUpdateAdvancementsTranslator;

impl PacketTranslator<ClientboundUpdateAdvancementsPacket> for JavaUpdateAdvancementsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateAdvancementsPacket) {
        let locale = session.locale();
        for advancement in session.advancements_cache().update(packet) {
            if !advancement.shows_toast() {
                continue;
            }
            let made = format!("advancements.toast.{}", advancement.type_name());
            let made = MinecraftLocale::get_locale_string(&made, &locale);
            session.send_packet(&ToastRequestPacket::new(
                format!("{}{made}", advancement.display_color()),
                convert_message(&advancement.display.title, &locale),
            ));
        }
    }
}
