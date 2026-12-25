//! Leashes
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityLinkTranslator.java

use geyserite_protocol_java::packets::ClientboundSetEntityLinkPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaSetEntityLinkTranslator;

impl PacketTranslator<ClientboundSetEntityLinkPacket> for JavaSetEntityLinkTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetEntityLinkPacket) {
        let Some(leashed) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let cx = leashed.cx(session);
        if !cx.is_leashable() {
            return;
        }
        // 0 is nobody
        let holder_id = packet.attached_to_id;
        let holder = session.get_entity_by_java_id(holder_id).filter(|_| holder_id != 0);
        // The holder can spawn after this packet
        let awaited = if holder.is_none() { holder_id } else { 0 };
        session.entity_cache().read().set_delayed_leash_holder(packet.entity_id, awaited);
        cx.set_leash_holder(holder.map(|holder| holder.geyser_id()));
    }
}

/// The tests of `JavaSetEntityLinkTranslatorTest`
#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use bedrock_protocol_rs::packet::{EntityEventPacket, EntityEventType};
    use geyserite_protocol_java::data::EntityType;

    use super::*;
    use crate::entity::Entity;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{spawn, standing_player};

    const PIG: i32 = 12;
    const KNOT: i32 = 13;

    fn spawn_pig(session: &GeyserSession, id: i32) -> Arc<dyn Entity> {
        spawn(session, id, EntityType::Pig, (8.5, 64.0, 8.5))
    }

    fn spawn_knot(session: &GeyserSession) -> i64 {
        spawn(session, KNOT, EntityType::LeashKnot, (8.5, 65.0, 8.5)).geyser_id() as i64
    }

    fn link(session: &GeyserSession, entity_id: i32, attached_to_id: i32) {
        JavaSetEntityLinkTranslator.translate(session, ClientboundSetEntityLinkPacket { entity_id, attached_to_id });
    }

    fn holder(pig: &Arc<dyn Entity>) -> i64 {
        pig.base().leash_holder_bedrock_id()
    }

    #[tokio::test]
    async fn holder_spawned_after_link() {
        let session = standing_player().await;
        let pig = spawn_pig(&session, PIG);
        link(&session, PIG, KNOT);
        assert_eq!(holder(&pig), -1);
        let knot = spawn_knot(&session);
        assert_eq!(holder(&pig), knot);

        // The client removes the rope only once
        session.take_sent::<EntityEventPacket>();
        for expected in [1, 0] {
            link(&session, PIG, 0);
            assert_eq!(holder(&pig), -1);
            let events = session.take_sent::<EntityEventPacket>();
            let is_removal = |event: &&EntityEventPacket| event.event_type == EntityEventType::RemoveLeash;
            assert_eq!(events.iter().filter(is_removal).count(), expected);
        }
    }

    #[tokio::test]
    async fn unleash_before_holder_spawns() {
        let session = standing_player().await;
        let pig = spawn_pig(&session, PIG);
        link(&session, PIG, KNOT);
        link(&session, PIG, 0);
        spawn_knot(&session);
        assert_eq!(holder(&pig), -1);
    }

    #[tokio::test]
    async fn two_mobs_wait_for_one_holder() {
        let session = standing_player().await;
        let pigs = [PIG, 14].map(|id| {
            let pig = spawn_pig(&session, id);
            link(&session, id, KNOT);
            pig
        });
        let knot = spawn_knot(&session);
        assert_eq!(pigs.each_ref().map(holder), [knot, knot]);
    }

    /// Another mob with the same Java id must not get the link
    #[tokio::test]
    async fn leashed_mob_removed_before_holder_spawns() {
        let session = standing_player().await;
        let pig = spawn_pig(&session, PIG);
        link(&session, PIG, KNOT);
        session.remove_entity(&pig);

        let pig = spawn_pig(&session, PIG);
        spawn_knot(&session);
        assert_eq!(holder(&pig), -1);
    }
}
