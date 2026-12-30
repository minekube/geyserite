//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaUpdateMobEffectTranslator.java

use bedrock_protocol_rs::packet::{MobEffectEvent, MobEffectPacket};
use geyserite_protocol_java::data::Effect;
use geyserite_protocol_java::packets::clientbound::ClientboundUpdateMobEffectPacket;

use crate::entity::vehicle::effect_from_java;
use crate::entity::GeyserAttributeType;
use crate::level::effect_type::EffectType;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaUpdateMobEffectTranslator;

impl PacketTranslator<ClientboundUpdateMobEffectPacket> for JavaUpdateMobEffectTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateMobEffectPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let entity = entity.as_entity();
        let player = session.player_entity();
        let is_player = packet.entity_id == player.entity_id();

        let mut event = MobEffectEvent::Add;
        if is_player {
            let mut effects = session.effect_cache().write();
            // Matches BDS
            if effects.has_effect(packet.effect) {
                event = MobEffectEvent::Modify;
            }
            effects.set_effect(packet.effect, packet.amplifier);
        } else if let Some(effect) = effect_from_java(packet.effect) {
            session.change_vehicle(entity, |it| it.set_effect(effect, packet.amplifier));
        }

        let effect = MobEffectPacket {
            runtime_entity_id: entity.geyser_id(),
            event,
            effect_id: EffectType::from_java_effect(packet.effect).bedrock_id(),
            amplifier: packet.amplifier,
            particles: packet.show_particles,
            duration: packet.duration,
            tick: 0,
            ambient: packet.ambient,
        };
        if let Some(origin) = session.origin() {
            origin.effect_sent(&effect);
        }
        session.send_packet(&effect);

        // Bedrock expects some attributes to be updated in the same tick as the effect causing them
        let attribute = match packet.effect {
            // Fixes https://github.com/GeyserMC/Geyser/issues/5347
            Effect::Absorption if is_player => GeyserAttributeType::Absorption,
            // Fixes https://github.com/GeyserMC/Geyser/issues/5388
            Effect::Speed if is_player => GeyserAttributeType::MovementSpeed,
            _ => return,
        };
        player.send_attributes(session, player.attribute_of_client(attribute).as_slice());
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::UpdateAttributesPacket;
    use geyserite_protocol_java::packets::clientbound::ClientboundRemoveMobEffectPacket;

    use super::*;
    use crate::translator::protocol::java::JavaRemoveMobEffectTranslator;

    fn update(session: &GeyserSession, effect: Effect, amplifier: i32) -> MobEffectPacket {
        let packet = ClientboundUpdateMobEffectPacket {
            entity_id: session.player_entity().entity_id(),
            effect,
            amplifier,
            duration: 200,
            ambient: true,
            show_particles: true,
            show_icon: true,
            blend: false,
        };
        JavaUpdateMobEffectTranslator.translate(session, packet);
        session.take_sent::<MobEffectPacket>().remove(0)
    }

    #[tokio::test]
    async fn a_known_effect_is_modified_until_it_is_removed() {
        let session = GeyserSession::for_test().await;
        let packet = update(&session, Effect::Haste, 1);
        assert_eq!((packet.event, packet.effect_id, packet.duration), (MobEffectEvent::Add, 3, 200));
        assert!(packet.ambient && packet.particles);
        // The newest one, which isn't the next number on Bedrock
        assert_eq!(update(&session, Effect::Freezing, 1).effect_id, 38);
        assert_eq!(update(&session, Effect::Haste, 2).event, MobEffectEvent::Modify);
        assert_eq!(session.effect_cache().read().haste(), 3);

        let entity_id = session.player_entity().entity_id();
        let remove = ClientboundRemoveMobEffectPacket { entity_id, effect: Effect::Haste };
        JavaRemoveMobEffectTranslator.translate(&session, remove);
        assert_eq!(session.take_sent::<MobEffectPacket>()[0].event, MobEffectEvent::Remove);
        assert_eq!(session.effect_cache().read().haste(), 0);
        assert_eq!(update(&session, Effect::Haste, 0).event, MobEffectEvent::Add);
    }

    #[tokio::test]
    async fn speed_updates_the_attribute_with_it() {
        let session = GeyserSession::for_test().await;
        update(&session, Effect::Speed, 0);
        assert!(session.take_sent::<UpdateAttributesPacket>().is_empty(), "the server didn't send it yet");
        session.player_entity().remember_value(GeyserAttributeType::MovementSpeed, 0.1);
        update(&session, Effect::Speed, 0);
        let attributes = session.take_sent::<UpdateAttributesPacket>();
        assert_eq!(attributes.len(), 1);
        assert_eq!(attributes[0].attributes[0].name, "minecraft:movement");
        update(&session, Effect::Strength, 0);
        assert!(session.take_sent::<UpdateAttributesPacket>().is_empty());
    }
}
