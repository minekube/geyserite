//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaAddEntityMotionTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundAddEntityMotionPacket;

use super::set_entity_motion::send_motion;
use crate::entity::Vec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Pushes an entity, on top of the motion it already has
pub struct JavaAddEntityMotionTranslator;

impl PacketTranslator<ClientboundAddEntityMotionPacket> for JavaAddEntityMotionTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundAddEntityMotionPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.id) else { return };
        let motion = entity.base().motion();
        let (x, y, z) = packet.impulse;
        let motion = Vec3f::new(motion.x + x as f32, motion.y + y as f32, motion.z + z as f32);
        let cx = entity.cx(session);
        cx.class().set_motion(cx, motion);
        send_motion(session, &entity);
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::SetEntityMotionPacket;
    use geyserite_protocol_java::data::EntityType;
    use geyserite_protocol_java::packets::clientbound::ClientboundSetEntityMotionPacket;

    use super::super::JavaSetEntityMotionTranslator;
    use super::*;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{spawn, standing_player};

    #[tokio::test]
    async fn an_impulse_comes_on_top_of_the_motion() {
        let session = standing_player().await;
        let pig = spawn(&session, 5, EntityType::Pig, (8.5, 64.0, 8.5));
        let entity_id = pig.entity_id();
        JavaSetEntityMotionTranslator.translate(
            &session,
            ClientboundSetEntityMotionPacket {
                entity_id,
                velocity_x: 0.5,
                velocity_y: 0.25,
                velocity_z: 0.0,
            },
        );
        session.take_sent::<SetEntityMotionPacket>();

        let push = |id| {
            let packet = ClientboundAddEntityMotionPacket { id, impulse: (0.5, -1.0, 2.0) };
            JavaAddEntityMotionTranslator.translate(&session, packet);
            session.take_sent::<SetEntityMotionPacket>()
        };
        let sent = push(entity_id);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].runtime_entity_id, pig.geyser_id());
        assert_eq!((sent[0].motion.x, sent[0].motion.y, sent[0].motion.z), (1.0, -0.75, 2.0));
        assert_eq!(pig.base().motion(), Vec3f::new(1.0, -0.75, 2.0));
        assert!(push(entity_id + 1).is_empty());
    }

    #[tokio::test]
    async fn the_client_does_not_hear_about_the_motion_of_items() {
        let session = standing_player().await;
        let item = spawn(&session, 5, EntityType::Item, (8.5, 64.0, 8.5));
        let packet = ClientboundAddEntityMotionPacket { id: item.entity_id(), impulse: (0.5, 0.0, 0.0) };
        JavaAddEntityMotionTranslator.translate(&session, packet);
        assert!(session.take_sent::<SetEntityMotionPacket>().is_empty());
        assert_eq!(item.base().motion().x, 0.5);
    }
}
