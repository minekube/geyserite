//! Java remove mob effect translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaRemoveMobEffectTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaRemoveMobEffectTranslator.java
//!
//! Handles potion effect removal from entities.
//! Sends a MobEffectPacket with MobEffectEvent::Remove to the Bedrock client.

use bedrock_protocol_rs::packet::MobEffectPacket;
use geyserite_protocol_java::packets::clientbound::ClientboundRemoveMobEffectPacket;

use crate::entity::vehicle::VehicleTrait;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java remove mob effect packets
///
/// When the Java server removes a potion effect from an entity, we send
/// a MobEffectPacket with MobEffectEvent::Remove to the Bedrock client.
///
/// For the player entity, we also remove the effect from the EntityEffectCache.
pub struct JavaRemoveMobEffectTranslator;

impl PacketTranslator<ClientboundRemoveMobEffectPacket> for JavaRemoveMobEffectTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRemoveMobEffectPacket) {
        // Look up the entity by Java ID
        let (geyser_id, is_player) = {
            let entity_cache = session.entity_cache();
            let cache = entity_cache.read();

            // Check if this is the player entity
            if packet.entity_id == session.player_entity().entity_id() {
                (Some(session.player_entity().geyser_id()), true)
            } else {
                (
                    cache.get_entity_by_java_id(packet.entity_id).map(|e| e.geyser_id()),
                    false,
                )
            }
        };

        let Some(geyser_id) = geyser_id else {
            // Entity not found, ignore
            return;
        };

        // Convert Java effect to Bedrock effect ID
        let bedrock_effect_id = packet.effect.to_bedrock_id();

        // If the effect has no Bedrock equivalent (returns 0), skip
        if bedrock_effect_id == 0 {
            return;
        }

        // Remove from effect cache for player entity
        if is_player {
            let mut effect_cache = session.effect_cache().write();
            effect_cache.remove_effect(packet.effect);
        } else if let Some(effect) = crate::entity::vehicle::effect_from_java(packet.effect) {
            if let Some(vehicle) = session.get_entity_by_java_id(packet.entity_id) {
                    session.change_vehicle_trait(vehicle.as_entity(), VehicleTrait::Effect(effect, None));
                }
        }

        // Send the remove effect packet to Bedrock client
        let mob_effect_packet = MobEffectPacket::remove(geyser_id, bedrock_effect_id);

        session.send_packet(&mob_effect_packet);
    }
}
