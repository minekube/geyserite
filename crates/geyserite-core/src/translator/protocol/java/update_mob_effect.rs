//! Java update mob effect translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaUpdateMobEffectTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaUpdateMobEffectTranslator.java
//!
//! Handles adding or updating potion effects on entities.
//! Sends a MobEffectPacket with Event::Add or Event::Update to the Bedrock client.

use bedrockrs_proto::v786::packets::mob_effect::{Event, MobEffectPacket};
use bedrockrs_proto::v786::types::ActorRuntimeID;
use bedrockrs_proto::v786::GamePackets;
use geyserite_protocol_java::packets::clientbound::ClientboundUpdateMobEffectPacket;

use crate::entity::base::Entity;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java update mob effect packets
///
/// When the Java server adds or updates a potion effect on an entity, we send
/// a MobEffectPacket to the Bedrock client.
pub struct JavaUpdateMobEffectTranslator;

impl PacketTranslator<ClientboundUpdateMobEffectPacket> for JavaUpdateMobEffectTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateMobEffectPacket) {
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

        // Determine event type
        // TODO: Track effects in EntityEffectCache to differentiate ADD vs MODIFY
        let event = if is_player {
            // For now, always use Add. A proper implementation would check
            // if the effect already exists in the cache and use Modify instead.
            Event::Add
        } else {
            Event::Add
        };

        // Send the effect packet to Bedrock client
        let mob_effect_packet = MobEffectPacket {
            target_runtime_id: ActorRuntimeID(geyser_id),
            event_id: event,
            effect_id: bedrock_effect_id,
            effect_amplifier: packet.amplifier,
            show_particles: packet.show_particles,
            effect_duration_ticks: packet.duration,
            tick: 0,
        };

        session.queue_upstream_packet(GamePackets::MobEffect(mob_effect_packet));

        // TODO: For player entity, send attribute updates for certain effects
        // (absorption, speed) to fix Bedrock client issues.
        // See: https://github.com/GeyserMC/Geyser/issues/5347
        // See: https://github.com/GeyserMC/Geyser/issues/5388
    }
}
