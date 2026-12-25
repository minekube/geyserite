//! Java animate translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaAnimateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaAnimateTranslator.java
//!
//! Handles entity animation events like arm swings, leaving bed, and critical hits.

use bedrock_protocol_rs::packet::{
    AnimateAction, AnimateEntityPacket, AnimatePacket, EntityEventPacket, EntityEventType,
    SpawnParticleEffectPacket,
};
use bedrock_protocol_rs::types::Vector3f;

use geyserite_protocol_java::packets::clientbound::{Animation, ClientboundAnimatePacket};

use crate::entity::Pose;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java animate packets
///
/// Maps Java entity animations to Bedrock animate packets.
/// Some animations require special handling:
/// - SwingOffhand: Uses AnimateEntityPacket for custom animation
/// - SwingArm for LivingEntity with useArmSwingAttack: Uses EntityEventPacket
/// - EnchantmentCriticalHit: Spawns custom particle effect
pub struct JavaAnimateTranslator;

impl PacketTranslator<ClientboundAnimatePacket> for JavaAnimateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundAnimatePacket) {
        let animation = match packet.animation {
            Some(a) => a,
            None => {
                tracing::debug!("Received animate packet with no animation");
                return;
            }
        };

        // Look up the entity
        let (geyser_id, is_self, use_attack_animation) = {
            let entity_cache = session.entity_cache().read();

            // Check if this is the player entity
            if packet.entity_id == session.player_entity().entity_id() {
                (session.player_entity().geyser_id(), true, false)
            } else {
                match entity_cache.get_entity_by_java_id(packet.entity_id) {
                    Some(e) => {
                        // Check if this entity should use attack animation instead of swing
                        // (LivingEntity with useArmSwingAttack - like Iron Golems, Wardens)
                        let use_attack = e.use_arm_swing_attack();
                        (e.geyser_id(), false, use_attack)
                    }
                    None => {
                        tracing::trace!("Received animate for unknown entity {}", packet.entity_id);
                        return;
                    }
                }
            }
        };

        match animation {
            Animation::SwingArm => {
                // For entities that use attack animation instead of swing (Iron Golem, Warden, etc.)
                if use_attack_animation {
                    let entity_event = EntityEventPacket {
                        runtime_entity_id: geyser_id,
                        event_type: EntityEventType::AttackStart,
                        data: 0,
                        fire_at_position: None,
                    };
                    session.send_packet(&entity_event);
                    return;
                }

                // Normal swing arm animation
                let animate_packet = AnimatePacket {
                    action: AnimateAction::SwingArm,
                    runtime_entity_id: geyser_id,
                    ..Default::default()
                };
                session.send_packet(&animate_packet);

                // If this is the player swinging, activate arm animation ticking
                if is_self {
                    session.activate_arm_animation_ticking();
                }
            }
            Animation::SwingOffhand => {
                // Offhand swing uses AnimateEntityPacket with a custom animation
                // This animation is part of the GeyserOptionalPack resource pack
                let offhand_packet = AnimateEntityPacket::offhand_swing(geyser_id);
                session.send_packet(&offhand_packet);
            }
            Animation::CriticalHit => {
                let mut animate_packet = AnimatePacket {
                    action: AnimateAction::CriticalHit,
                    runtime_entity_id: geyser_id,
                    ..Default::default()
                };
                // Java uses data=55 for critical hits
                animate_packet.data = 55.0;
                session.send_packet(&animate_packet);
            }
            Animation::EnchantmentCriticalHit => {
                let mut animate_packet = AnimatePacket {
                    action: AnimateAction::MagicCriticalHit,
                    runtime_entity_id: geyser_id,
                    ..Default::default()
                };
                // Java uses data=15 for enchantment critical hits
                animate_packet.data = 15.0;
                session.send_packet(&animate_packet);

                // Spawn custom particle effect "geyseropt:enchanted_hit_multiple"
                // This particle is defined in the GeyserOptionalPack resource pack
                let particle_packet = SpawnParticleEffectPacket::attached_to_entity(
                    session.bedrock_dimension() as u8,
                    geyser_id as i64,
                    Vector3f::new(0.0, 0.0, 0.0),
                    "geyseropt:enchanted_hit_multiple",
                );
                session.send_packet(&particle_packet);
            }
            Animation::LeaveBed => {
                // Otherwise the offset of a sleeping player stays
                session.player_entity().set_pose(session, Pose::Standing);
                let animate_packet = AnimatePacket {
                    action: AnimateAction::WakeUp,
                    runtime_entity_id: geyser_id,
                    ..Default::default()
                };
                session.send_packet(&animate_packet);
            }
        }

        tracing::debug!(
            "Sent animate {:?} for entity {} (geyser_id={})",
            animation,
            packet.entity_id,
            geyser_id
        );
    }
}
