//! Java update mob effect translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaUpdateMobEffectTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaUpdateMobEffectTranslator.java
//!
//! Handles adding or updating potion effects on entities.
//! Sends a MobEffectPacket with MobEffectEvent::Add or MobEffectEvent::Modify to the Bedrock client.

use bedrock_protocol_rs::packet::{MobEffectEvent, MobEffectPacket};
use geyserite_protocol_java::data::Effect;
use geyserite_protocol_java::packets::clientbound::ClientboundUpdateMobEffectPacket;

use crate::entity::base::Entity;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java update mob effect packets
///
/// When the Java server adds or updates a potion effect on an entity, we send
/// a MobEffectPacket to the Bedrock client.
///
/// For the player entity, we track effects in the EntityEffectCache to properly
/// distinguish between ADD (new effect) and MODIFY (updating existing effect).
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

        // Determine event type and update effect cache for player
        let event = if is_player {
            let mut effect_cache = session.effect_cache().write();

            // Check if effect already exists - use MODIFY if so (matches BDS behavior)
            let event = if effect_cache.has_effect(packet.effect) {
                MobEffectEvent::Modify
            } else {
                MobEffectEvent::Add
            };

            // Update the cache with this effect
            effect_cache.set_effect(packet.effect, packet.amplifier);

            event
        } else {
            // For non-player entities, always use Add
            // (we don't track their effects)
            MobEffectEvent::Add
        };

        // Build the MobEffectPacket
        let mob_effect_packet = MobEffectPacket {
            runtime_entity_id: geyser_id,
            event,
            effect_id: bedrock_effect_id,
            amplifier: packet.amplifier,
            particles: packet.show_particles,
            duration: packet.duration,
            tick: session.world_cache().world_ticks() as u64,
            ambient: packet.ambient,
        };

        session.send_packet(&mob_effect_packet);

        // For player entity, send attribute updates for certain effects
        // to fix Bedrock client issues.
        // See: https://github.com/GeyserMC/Geyser/issues/5347
        // See: https://github.com/GeyserMC/Geyser/issues/5388
        if is_player {
            match packet.effect {
                Effect::Absorption => {
                    // Send absorption attribute update
                    tracing::debug!("Would send ABSORPTION attribute update for effect");
                    // TODO: session.player_entity().attributes().get(GeyserAttributeType::Absorption)
                    // and send UpdateAttributesPacket
                }
                Effect::Speed => {
                    // Send movement speed attribute update
                    tracing::debug!("Would send MOVEMENT_SPEED attribute update for effect");
                    // TODO: session.player_entity().attributes().get(GeyserAttributeType::MovementSpeed)
                    // and send UpdateAttributesPacket
                }
                _ => {}
            }
        }
    }
}
