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

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::EntityEventPacket;
    use geyserite_protocol_java::data::{EntityType, SwingAnimation, SwingAnimationType};

    use super::*;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{spawn, standing_player};

    #[tokio::test]
    async fn each_arm_and_kind_of_entity_swings_in_its_own_way() {
        let session = standing_player().await;
        session.player_entity().base().set_entity_id(1);
        let armor_stand = spawn(&session, 5, EntityType::ArmorStand, (8.5, 64.0, 8.5));
        spawn(&session, 6, EntityType::Zombie, (8.5, 64.0, 8.5));
        session.sent_packets.lock().clear();
        let swing = |entity_id, hand| {
            let animation = SwingAnimation { animation_type: SwingAnimationType::Whack, duration: 6 };
            let packet = ClientboundSwingAnimationPacket { entity_id, hand, animation };
            JavaSwingAnimationTranslator.translate(&session, packet);
            (
                session.take_sent::<AnimatePacket>().iter().map(|it| it.runtime_entity_id).collect::<Vec<_>>(),
                session.take_sent::<EntityEventPacket>().len(),
                session.take_sent::<AnimateEntityPacket>().len(),
            )
        };
        assert_eq!(swing(5, Hand::MainHand), (vec![armor_stand.geyser_id()], 0, 0));
        assert_eq!(swing(5, Hand::OffHand), (vec![], 0, 1));
        assert_eq!(swing(99, Hand::MainHand), (vec![], 0, 0));
        assert_eq!(swing(6, Hand::MainHand), (vec![], 1, 0));

        assert!(session.arm_animation_ticks() < 0);
        swing(1, Hand::OffHand);
        assert!(session.arm_animation_ticks() < 0);
        swing(1, Hand::MainHand);
        assert!(session.arm_animation_ticks() >= 0);
    }
}
