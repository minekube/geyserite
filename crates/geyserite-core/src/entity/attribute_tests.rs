//! What the client knows about the health and the other attributes of its own player.

use std::collections::HashMap;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{AttributeData, PlayerActionPacket, PlayerActionType, UpdateAttributesPacket};
use geyserite_protocol_java::packets::clientbound::{
    ClientboundSetHealthPacket, ClientboundUpdateAttributesPacket, EntityAttribute,
};

use crate::session::GeyserSession;
use crate::translator::protocol::bedrock::player_action::BedrockPlayerActionTranslator;
use crate::translator::protocol::java::set_health::JavaSetHealthTranslator;
use crate::translator::protocol::java::update_attributes::JavaUpdateAttributesTranslator;
use crate::translator::PacketTranslator;

const MAX_HEALTH: i32 = 23;

async fn session() -> Arc<GeyserSession> {
    crate::registry::Registries::load();
    let session = GeyserSession::shared_for_test().await;
    session.player_entity().base().set_valid(true);
    session
}

/// All attributes that were sent, by their name
fn sent(session: &GeyserSession) -> HashMap<String, AttributeData> {
    let packets = session.take_sent::<UpdateAttributesPacket>();
    packets.into_iter().flat_map(|packet| packet.attributes).map(|it| (it.name.clone(), it)).collect()
}

/// The health and the maximum that were sent
fn sent_health(session: &GeyserSession) -> (f32, f32) {
    let health = &sent(session)["minecraft:health"];
    (health.value, health.maximum)
}

fn set_health(session: &GeyserSession, health: f32) {
    JavaSetHealthTranslator.translate(session, ClientboundSetHealthPacket { health, food: 20, saturation: 5.0 });
}

fn set_attribute(session: &GeyserSession, attribute_id: i32, value: f64) {
    let attributes = vec![EntityAttribute { attribute_id, value, modifiers: Vec::new() }];
    let entity_id = session.player_entity().entity_id();
    JavaUpdateAttributesTranslator.translate(session, ClientboundUpdateAttributesPacket { entity_id, attributes });
}

/// What the client gets again after it respawned
fn resent(session: &GeyserSession) -> HashMap<String, AttributeData> {
    sent(session);
    let packet = PlayerActionPacket { action: PlayerActionType::Respawn, ..Default::default() };
    BedrockPlayerActionTranslator.translate(session, packet);
    sent(session)
}

/// The server sends the health before the attributes when a player joins with extra hearts.
#[tokio::test]
async fn health_above_the_known_maximum_is_kept() {
    let session = session().await;
    set_health(&session, 30.0);
    assert_eq!(sent_health(&session), (30.0, 20.0));
    set_attribute(&session, MAX_HEALTH, 40.0);
    assert_eq!(sent_health(&session), (30.0, 40.0));

    // Less room for a moment doesn't take hearts away either
    set_attribute(&session, MAX_HEALTH, 10.0);
    assert_eq!(sent_health(&session), (30.0, 10.0));
    set_attribute(&session, MAX_HEALTH, 40.0);
    assert_eq!(sent_health(&session), (30.0, 40.0));
}

/// The client needs a respawn, and Java Geyser sends it without an id.
#[tokio::test]
async fn a_revived_player_respawns_with_the_id_of_nobody() {
    use bedrock_protocol_rs::packet::{RespawnPacket, RespawnState};

    let session = session().await;
    set_health(&session, 0.0);
    assert!(session.take_sent::<RespawnPacket>().is_empty());
    set_health(&session, 1.0);
    let packets = session.take_sent::<RespawnPacket>();
    let [respawn] = &packets[..] else { panic!("{packets:?}") };
    assert_eq!((respawn.runtime_entity_id, respawn.state), (0, RespawnState::ServerReady));
}

/// Half a heart more than Bedrock can show has to fit too.
#[tokio::test]
async fn the_maximum_health_is_always_whole_hearts() {
    let session = session().await;
    let player = session.player_entity();
    let cx = super::class::Cx::new(&session, player);
    super::class::EntityClass::set_health(cx.class(), cx, 21.0);
    assert_eq!(sent_health(&session), (21.0, 22.0));
    set_attribute(&session, MAX_HEALTH, 25.0);
    assert_eq!(sent_health(&session), (21.0, 26.0));
}

#[tokio::test]
async fn a_respawn_does_not_reset_how_fast_blocks_break() {
    use crate::inventory::GeyserItemStack;
    use crate::level::block::java_block::state;
    use crate::translator::protocol::bedrock::inventory_transaction::can_interact_with_block;
    use crate::util::block_utils::calculate_block_mining_progress_per_tick;

    const BLOCK_BREAK_SPEED: i32 = 7;
    const BLOCK_INTERACTION_RANGE: i32 = 8;
    let session = session().await;
    let stone = state("stone", &[]).block().unwrap();
    let progress = || calculate_block_mining_progress_per_tick(&session, stone, &GeyserItemStack::default());
    let reaches = || can_interact_with_block(&session, super::Vec3f::zero(), (30, 0, 0));

    let usual = progress();
    set_attribute(&session, BLOCK_BREAK_SPEED, 3.0);
    set_attribute(&session, BLOCK_INTERACTION_RANGE, 40.0);
    assert_eq!((progress(), reaches()), (usual * 3.0, true));
    session.player_entity().reset_attributes(&session);
    assert_eq!((progress(), reaches()), (usual * 3.0, false));
}

#[tokio::test]
async fn the_client_gets_every_attribute_again_after_a_respawn() {
    const KNOCKBACK_RESISTANCE: i32 = 20;
    let session = session().await;
    set_attribute(&session, KNOCKBACK_RESISTANCE, 0.5);
    set_health(&session, 0.2);
    let resent = resent(&session);
    assert_eq!(resent["minecraft:knockback_resistance"].value, 0.5);
    // Less than half a heart would be dead
    assert_eq!(resent["minecraft:health"].value, 1.0);
    assert_eq!(resent["minecraft:player.saturation"].value, 5.0);

    session.player_entity().reset_attributes(&session);
    assert!(self::resent(&session).is_empty(), "the server has to send them again");
}
