//! Java boss event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaBossEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaBossEventTranslator.java

use geyserite_protocol_java::packets::clientbound::{BossBarColor, BossEventAction, ClientboundBossEventPacket};

use crate::session::cache::BossBar;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaBossEventTranslator;

impl PacketTranslator<ClientboundBossEventPacket> for JavaBossEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundBossEventPacket) {
        let boss_bars = session.boss_bar_cache();
        let title = packet.title.unwrap_or_default();
        let health = packet.health.unwrap_or_default();
        let color = packet.color.and_then(BossBarColor::from_ordinal).map_or(0, bedrock_color);
        match packet.action {
            BossEventAction::Add => {
                let entity_id = session.entity_cache().read().next_entity_id();
                boss_bars.add(session, packet.uuid, BossBar::new(entity_id, title, health, color));
            }
            BossEventAction::UpdateTitle => {
                boss_bars.update(packet.uuid, |boss_bar| boss_bar.update_title(session, title));
            }
            BossEventAction::UpdateHealth => {
                boss_bars.update(packet.uuid, |boss_bar| boss_bar.update_health(session, health));
            }
            BossEventAction::Remove => boss_bars.remove(session, packet.uuid),
            BossEventAction::UpdateStyle => {
                boss_bars.update(packet.uuid, |boss_bar| boss_bar.update_color(session, color));
            }
            // Java Geyser doesn't translate the flags either
            BossEventAction::UpdateFlags => {}
        }
    }
}

/// The ID 6 of Bedrock is a purple that Java doesn't have
fn bedrock_color(color: BossBarColor) -> u32 {
    match color {
        BossBarColor::Pink => 0,
        BossBarColor::Cyan => 1,
        BossBarColor::Red => 2,
        BossBarColor::Lime => 3,
        BossBarColor::Yellow => 4,
        BossBarColor::Purple => 5,
        BossBarColor::White => 7,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::packet::{self, AddEntityPacket, BossEventPacket, RemoveEntityPacket};
    use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
    use uuid::Uuid;

    fn event(action: BossEventAction) -> ClientboundBossEventPacket {
        ClientboundBossEventPacket {
            uuid: Uuid::from_u128(1),
            action,
            title: Some(r#"{"text":"Dragon","color":"red"}"#.to_string()),
            health: Some(0.5),
            color: Some(5),
            overlay: Some(2),
            flags: Some(1),
        }
    }

    #[tokio::test]
    async fn colors_are_the_ones_of_bedrock() {
        let session = GeyserSession::for_test().await;
        let translate = |action, color| {
            JavaBossEventTranslator
                .translate(&session, ClientboundBossEventPacket { color: Some(color), ..event(action) });
            session.take_sent::<BossEventPacket>()[0].color
        };
        assert_eq!(translate(BossEventAction::Add, 6), 7);
        let colors: Vec<_> = (0..7).map(|color| translate(BossEventAction::UpdateStyle, color)).collect();
        assert_eq!(colors, [0, 1, 2, 3, 4, 5, 7]);
    }

    #[tokio::test]
    async fn a_boss_bar_is_shown_on_an_invisible_entity() {
        let session = GeyserSession::for_test().await;
        let translate = |action| JavaBossEventTranslator.translate(&session, event(action));
        translate(BossEventAction::UpdateHealth);
        assert!(session.take_sent::<BossEventPacket>().is_empty());

        translate(BossEventAction::Add);
        let entity = &session.take_sent::<AddEntityPacket>()[0];
        assert_eq!(entity.identifier, "minecraft:creeper");
        assert_eq!(entity.metadata.get(entity_data_id::SCALE), Some(&EntityDataValue::Float(0.0)));
        let shown = &session.take_sent::<BossEventPacket>()[0];
        assert_eq!(shown.boss_unique_entity_id, entity.unique_entity_id);
        assert_eq!(shown.action, packet::BossEventAction::Create);
        assert_eq!((shown.title.as_str(), shown.health_percentage), ("§r§cDragon", 0.5));
        assert_eq!((shown.color, shown.overlay), (5, 1));

        // Shows it again, with the entity that's already there
        session.boss_bar_cache().update_all(&session);
        assert_eq!(session.take_sent::<BossEventPacket>().len(), 1);
        assert!(session.take_sent::<AddEntityPacket>().is_empty());

        translate(BossEventAction::UpdateStyle);
        assert_eq!(session.take_sent::<BossEventPacket>()[0].action, packet::BossEventAction::UpdateStyle);
        translate(BossEventAction::UpdateFlags);
        assert!(session.take_sent::<BossEventPacket>().is_empty());

        translate(BossEventAction::Remove);
        assert_eq!(session.take_sent::<BossEventPacket>()[0].action, packet::BossEventAction::Remove);
        assert_eq!(session.take_sent::<RemoveEntityPacket>().len(), 1);
        translate(BossEventAction::UpdateTitle);
        assert!(session.take_sent::<BossEventPacket>().is_empty());
    }
}
