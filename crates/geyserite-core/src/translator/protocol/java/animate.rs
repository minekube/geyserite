//! Java animate translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaAnimateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaAnimateTranslator.java
//!
//! Handles entity animation events like arm swings, leaving bed, and critical hits.

use bedrockrs_proto::v786::packets::animate::{Action as BedrockAction, AnimatePacket as BedrockAnimatePacket};
use bedrockrs_proto::v786::types::ActorRuntimeID;
use bedrockrs_proto::v786::GamePackets;

use geyserite_protocol_java::packets::clientbound::{Animation, ClientboundAnimatePacket};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java animate packets
///
/// Maps Java entity animations to Bedrock animate packets.
/// Some animations (like offhand swing) require special handling.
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

        let entity_cache = session.entity_cache().read();
        let entity = match entity_cache.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("Received animate for unknown entity {}", packet.entity_id);
                return;
            }
        };

        let geyser_id = entity.geyser_id();
        drop(entity_cache);

        // Map Java animation to Bedrock action
        let bedrock_action = match animation {
            Animation::SwingArm => {
                // TODO: Check if entity should use attack animation instead
                // (LivingEntity with useArmSwingAttack)
                BedrockAction::Swing
            }
            Animation::SwingOffhand => {
                // Offhand swing requires AnimateEntityPacket (optional pack feature)
                // For now, we'll use the basic swing animation
                // TODO: Implement proper offhand animation with AnimateEntityPacket
                tracing::trace!("Offhand swing animation not fully implemented");
                return;
            }
            Animation::CriticalHit => BedrockAction::CriticalHit,
            Animation::EnchantmentCriticalHit => BedrockAction::MagicCriticalHit,
            Animation::LeaveBed => BedrockAction::WakeUp,
        };

        let animate_packet = BedrockAnimatePacket {
            action: bedrock_action,
            target_runtime_id: ActorRuntimeID(geyser_id),
        };

        tracing::debug!(
            "Sending animate {:?} for entity {} (geyser_id={})",
            animation,
            packet.entity_id,
            geyser_id
        );

        if session.is_spawned() {
            session.queue_upstream_packet(GamePackets::Animate(animate_packet));
        } else {
            session.queue_post_start_game_packet(GamePackets::Animate(animate_packet));
        }

        // For arm swing of self, could activate arm animation ticking
        // TODO: Implement arm animation ticking when needed
    }
}
