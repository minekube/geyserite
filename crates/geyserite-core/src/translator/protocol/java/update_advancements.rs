//! Java update advancements translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateAdvancementsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaUpdateAdvancementsTranslator.java

use bedrock_protocol_rs::packet::ToastRequestPacket;
use geyserite_protocol_java::packets::clientbound::ClientboundUpdateAdvancementsPacket;

use crate::level::geyser_advancement::{AdvancementType, GeyserAdvancement};
use crate::session::GeyserSession;
use crate::text::MinecraftLocale;
use crate::translator::text::convert_message;
use crate::translator::PacketTranslator;

pub struct JavaUpdateAdvancementsTranslator;

impl PacketTranslator<ClientboundUpdateAdvancementsPacket> for JavaUpdateAdvancementsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateAdvancementsPacket) {
        let mut stored = session.advancements_cache().stored();
        if packet.reset {
            stored.advancements.clear();
            stored.progress.clear();
        }
        for id in &packet.removed {
            stored.advancements.remove(id);
        }

        let mut changed = Vec::new();
        for (id, criteria) in packet.progress {
            let criteria = criteria.into_iter().filter_map(|c| Some((c.criterion, c.achieved?))).collect();
            stored.progress.insert(id.clone(), criteria);
            changed.push(id);
        }
        for advancement in packet.advancements {
            let id = advancement.id.clone();
            match GeyserAdvancement::from(advancement) {
                Some(advancement) => stored.advancements.insert(id, advancement),
                None => stored.advancements.remove(&id),
            };
        }

        if packet.reset {
            // These are the ones the player already had
            return;
        }
        let locale = session.locale();
        for advancement in changed.iter().filter_map(|id| stored.advancements.get(id)) {
            if advancement.show_toast && stored.is_earned(advancement) {
                let title = MinecraftLocale::get_locale_string(
                    match advancement.advancement_type {
                        AdvancementType::Task => "advancements.toast.task",
                        AdvancementType::Challenge => "advancements.toast.challenge",
                        AdvancementType::Goal => "advancements.toast.goal",
                    },
                    &locale,
                );
                session.send_packet(&ToastRequestPacket::new(
                    format!("{}{title}", advancement.display_color()),
                    convert_message(&advancement.title, &locale),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::ItemStackTemplate;
    use geyserite_protocol_java::packets::clientbound::{
        AdvancementData, AdvancementDisplayDataProto, CriterionProgress,
    };

    use super::*;

    /// An advancement that shows a toast, or that is only there for the server
    fn advancement(id: &str, shown: bool) -> AdvancementData {
        AdvancementData {
            id: id.to_string(),
            parent: None,
            display: shown.then(|| AdvancementDisplayDataProto {
                title: r#"{"text":"Stone Age"}"#.to_string(),
                description: String::new(),
                icon: ItemStackTemplate { item_id: 1, count: 1, data_components: Default::default() },
                frame_type: 1,
                flags: 0x2,
                background: None,
                x: 0.0,
                y: 0.0,
            }),
            requirements: vec![vec!["stone".to_string()]],
            sends_telemetry: false,
        }
    }

    fn update(advancements: Vec<AdvancementData>, achieved: Option<i64>) -> ClientboundUpdateAdvancementsPacket {
        let criterion = CriterionProgress { criterion: "stone".to_string(), achieved };
        ClientboundUpdateAdvancementsPacket {
            reset: false,
            advancements,
            removed: Vec::new(),
            progress: vec![("story".to_string(), vec![criterion])],
            show_advancements: true,
        }
    }

    #[tokio::test]
    async fn a_toast_shows_what_the_player_just_earned() {
        let session = GeyserSession::for_test().await;
        let translate = |packet| {
            JavaUpdateAdvancementsTranslator.translate(&session, packet);
            session.take_sent::<ToastRequestPacket>()
        };
        assert!(translate(update(vec![advancement("story", true)], None)).is_empty());
        let toasts = translate(update(Vec::new(), Some(5)));
        assert_eq!(toasts.len(), 1);
        assert!(toasts[0].title.starts_with("§d"));
        assert!(toasts[0].content.ends_with("Stone Age"));

        let mut reset = update(vec![advancement("story", true)], Some(5));
        reset.reset = true;
        assert!(translate(reset).is_empty());

        assert!(translate(update(vec![advancement("story", false)], Some(5))).is_empty());
        assert!(session.advancements_cache().stored().advancements.is_empty());
    }
}
