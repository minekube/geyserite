//! Java remove mob effect translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaRemoveMobEffectTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaRemoveMobEffectTranslator.java
//!
//! Handles potion effect removal from entities.
//! Sends a MobEffectPacket with Event::Remove to the Bedrock client.

use bedrockrs_proto::v786::packets::mob_effect::{Event, MobEffectPacket};
use bedrockrs_proto::v786::types::ActorRuntimeID;
use bedrockrs_proto::v786::GamePackets;
use geyserite_protocol_java::packets::clientbound::ClientboundRemoveMobEffectPacket;

use crate::entity::base::Entity;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java remove mob effect packets
///
/// When the Java server removes a potion effect from an entity, we send
/// a MobEffectPacket with Event::Remove to the Bedrock client.
pub struct JavaRemoveMobEffectTranslator;

impl PacketTranslator<ClientboundRemoveMobEffectPacket> for JavaRemoveMobEffectTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRemoveMobEffectPacket) {
        // Look up the entity by Java ID
        let geyser_id = {
            let entity_cache = session.entity_cache();
            let cache = entity_cache.read();

            // Check if this is the player entity
            if packet.entity_id == session.player_entity().entity_id() {
                Some(session.player_entity().geyser_id())
            } else {
                cache.get_entity_by_java_id(packet.entity_id).map(|e| e.geyser_id())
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

        // Send the remove effect packet to Bedrock client
        let mob_effect_packet = MobEffectPacket {
            target_runtime_id: ActorRuntimeID(geyser_id),
            event_id: Event::Remove,
            effect_id: bedrock_effect_id,
            effect_amplifier: 0,
            show_particles: false,
            effect_duration_ticks: 0,
            tick: 0,
        };

        session.queue_upstream_packet(GamePackets::MobEffect(mob_effect_packet));
    }
}
