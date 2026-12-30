//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaRemoveMobEffectTranslator.java

use bedrock_protocol_rs::packet::MobEffectPacket;
use geyserite_protocol_java::packets::clientbound::ClientboundRemoveMobEffectPacket;

use crate::entity::vehicle::effect_from_java;
use crate::level::effect_type::EffectType;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaRemoveMobEffectTranslator;

impl PacketTranslator<ClientboundRemoveMobEffectPacket> for JavaRemoveMobEffectTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRemoveMobEffectPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let entity = entity.as_entity();
        if packet.entity_id == session.player_entity().entity_id() {
            session.effect_cache().write().remove_effect(packet.effect);
        } else if let Some(effect) = effect_from_java(packet.effect) {
            session.change_vehicle(entity, |it| it.remove_effect(effect));
        }
        let packet =
            MobEffectPacket::remove(entity.geyser_id(), EffectType::from_java_effect(packet.effect).bedrock_id());
        if let Some(origin) = session.origin() {
            origin.effect_sent(&packet);
        }
        session.send_packet(&packet);
    }
}
