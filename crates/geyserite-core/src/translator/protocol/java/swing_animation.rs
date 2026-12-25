//! Entities that swing one of their arms
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSwingAnimationTranslator.java

use bedrock_protocol_rs::packet::{AnimateAction, AnimateEntityPacket, AnimatePacket, EntityEventType};
use geyserite_protocol_java::packets::clientbound::ClientboundSwingAnimationPacket;
use geyserite_protocol_java::packets::serverbound::Hand;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaSwingAnimationTranslator;

impl PacketTranslator<ClientboundSwingAnimationPacket> for JavaSwingAnimationTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSwingAnimationPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let runtime_entity_id = entity.geyser_id();
        let cx = entity.cx(session);
        match packet.hand {
            Hand::MainHand if cx.class().use_arm_swing_attack(cx) => {
                cx.play_entity_event(EntityEventType::AttackStart, 0);
            }
            Hand::MainHand => {
                if entity.is_session_player() {
                    session.activate_arm_animation_ticking();
                }
                let action = AnimateAction::SwingArm;
                session.send_packet(&AnimatePacket { action, runtime_entity_id, ..Default::default() });
            }
            // Only the optional pack of Geyser has this animation
            Hand::OffHand => {
                session.send_packet(&AnimateEntityPacket::offhand_swing(runtime_entity_id));
            }
        }
    }
}
