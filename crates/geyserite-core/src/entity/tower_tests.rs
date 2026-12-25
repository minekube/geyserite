//! A server can put entities on each other without an end: in circles, or more of them than fit on
//! the stack. That must never end the process, as it would for everybody.

use std::sync::Arc;

use bedrock_protocol_rs::packet::SetEntityDataPacket;
use geyserite_protocol_java::data::EntityType;
use geyserite_protocol_java::packets::clientbound::{
    ClientboundRemoveEntitiesPacket, ClientboundSetEntityLinkPacket, ClientboundUpdateAttributesPacket, EntityAttribute,
    EntityMetadataEntry, EntityMetadataValue,
};
use geyserite_protocol_java::packets::{ClientboundSetEntityDataPacket, ClientboundSetPassengersPacket};

use super::class::Cx;
use super::{Entity, EntityFlag, Vec3f, ENTITY_DEFINITIONS};
use crate::session::GeyserSession;
use crate::translator::protocol::bedrock::player_auth_input::tests::{spawn, standing_player};
use crate::translator::protocol::java::remove_entities::JavaRemoveEntitiesTranslator;
use crate::translator::protocol::java::set_entity_data::JavaSetEntityDataTranslator;
use crate::translator::protocol::java::set_entity_link::JavaSetEntityLinkTranslator;
use crate::translator::protocol::java::set_passengers::JavaSetPassengersTranslator;
use crate::translator::protocol::java::update_attributes::JavaUpdateAttributesTranslator;
use crate::translator::PacketTranslator;

/// The first entity. The ids after a dragon are those of its parts, so there is space between them.
const FIRST: i32 = 100;
const SPACE: i32 = 10;

/// Runs something with less stack than the threads of the server have.
fn on_small_stack(session: &Arc<GeyserSession>, run: impl FnOnce(&GeyserSession) + Send + 'static) {
    const STACK: usize = 1024 * 1024;
    let (session, runtime) = (session.clone(), tokio::runtime::Handle::current());
    let run = move || {
        let _runtime = runtime.enter();
        run(&session);
    };
    std::thread::Builder::new().stack_size(STACK).spawn(run).unwrap().join().unwrap();
}

fn spawn_all(session: &GeyserSession, entity_type: EntityType, count: i32) -> Vec<Arc<dyn Entity>> {
    (0..count).map(|index| spawn(session, FIRST + SPACE * index, entity_type, (8.5, 64.0, 8.5))).collect()
}

fn ride(session: &GeyserSession, vehicle: i32, passenger: i32) {
    ride_all(session, vehicle, vec![passenger]);
}

fn ride_all(session: &GeyserSession, vehicle: i32, passenger_ids: Vec<i32>) {
    let packet = ClientboundSetPassengersPacket { entity_id: vehicle, passenger_ids };
    JavaSetPassengersTranslator.translate(session, packet);
}

fn set_data(session: &GeyserSession, entity_id: i32, id: u8, value: EntityMetadataValue) {
    let metadata = vec![EntityMetadataEntry { id, value }];
    JavaSetEntityDataTranslator.translate(session, ClientboundSetEntityDataPacket { entity_id, metadata });
}

/// Everything that can reach the passengers or the vehicle of an entity
fn change(session: &GeyserSession, entity: &dyn Entity, holder: i32) {
    const FLAGS: u8 = 0;
    const POSE: u8 = 6;
    const SCALE: i32 = 30;
    let entity_id = entity.entity_id();
    set_data(session, entity_id, FLAGS, EntityMetadataValue::Byte(0x02));
    for pose in [5, 0] {
        set_data(session, entity_id, POSE, EntityMetadataValue::Pose(pose));
    }
    let attributes = vec![EntityAttribute { attribute_id: SCALE, value: 2.0, modifiers: Vec::new() }];
    JavaUpdateAttributesTranslator.translate(session, ClientboundUpdateAttributesPacket { entity_id, attributes });
    JavaSetEntityLinkTranslator
        .translate(session, ClientboundSetEntityLinkPacket { entity_id, attached_to_id: holder });
    let cx = Cx::new(session, entity);
    cx.set_dimensions(3.0, 3.0);
    cx.class().move_absolute(cx, Vec3f::new(9.0, 70.0, 9.0), cx.rotation(), true, true);
    cx.class().tick(cx);
    cx.update_bedrock_metadata();
}

/// The upper ones first. The other way round, every removal updates all striders above it, which
/// takes minutes with thousands of them.
fn remove(session: &GeyserSession, entities: &[Arc<dyn Entity>]) {
    let entity_ids = entities.iter().rev().map(|entity| entity.entity_id()).collect();
    JavaRemoveEntitiesTranslator.translate(session, ClientboundRemoveEntitiesPacket { entity_ids });
    session.sent_packets.lock().clear();
}

/// `count` entities in a circle, or one on the other
fn stack(session: &GeyserSession, entity_type: EntityType, count: i32, is_circle: bool) {
    let entities = spawn_all(session, entity_type, count);
    let id = |index: i32| FIRST + SPACE * (index % count);
    for index in 0..if is_circle { count } else { count - 1 } {
        ride(session, id(index), id(index + 1));
    }
    let last = entities.len() - 1;
    for index in [0, last / 2, last] {
        change(session, entities[index].as_ref(), id(index as i32 + 1));
    }
    remove(session, &entities);
}

/// The upper striders are as warm as the lowest one, and are sent before it, as in Java.
#[tokio::test]
async fn striders_on_a_cold_strider_shake_with_it() {
    const COLD: u8 = 19;
    let session = standing_player().await;
    let striders = spawn_all(&session, EntityType::Strider, 5);
    let id = |index: usize| striders[index].entity_id();
    // The second one sits on the first one beside the third, with the fourth and the fifth on it
    ride_all(&session, id(0), vec![id(1), id(2)]);
    ride(&session, id(1), id(3));
    ride(&session, id(3), id(4));
    for is_cold in [true, false] {
        session.take_sent::<SetEntityDataPacket>();
        set_data(&session, id(0), COLD, EntityMetadataValue::Boolean(is_cold));
        let sent: Vec<_> =
            session.take_sent::<SetEntityDataPacket>().iter().map(|packet| packet.runtime_entity_id).collect();
        assert_eq!(sent, [4, 3, 1, 2, 0].map(|index: usize| striders[index].geyser_id()));
        for strider in &striders {
            let flags = (strider.base().get_flag(EntityFlag::Shaking), strider.base().get_flag(EntityFlag::Breathing));
            assert_eq!(flags, (is_cold, !is_cold));
        }
    }
}

#[tokio::test]
async fn striders_ride_each_other_without_an_end() {
    const MANY: i32 = 10_000;
    let session = standing_player().await;
    on_small_stack(&session, |session| {
        for count in [1, 2, 3] {
            stack(session, EntityType::Strider, count, true);
        }
        stack(session, EntityType::Strider, MANY, false);
    });
}

/// Nobody may be updated once for every way that leads to them, as these double with every layer.
#[tokio::test]
async fn striders_with_many_ways_to_them_are_updated_once() {
    const LAYERS: usize = 40;
    let session = standing_player().await;
    let striders = spawn_all(&session, EntityType::Strider, 2 * LAYERS as i32);
    let layers: Vec<Vec<i32>> =
        striders.chunks(2).map(|layer| layer.iter().map(|strider| strider.entity_id()).collect()).collect();
    let update = || {
        session.take_sent::<SetEntityDataPacket>();
        for strider in &striders {
            strider.base().force_flag_update();
        }
        Cx::new(&session, striders[0].as_ref()).update_bedrock_metadata();
        let sent = session.take_sent::<SetEntityDataPacket>();
        let mut updated: Vec<_> = sent.iter().map(|packet| packet.runtime_entity_id).collect();
        updated.sort();
        updated
    };

    // The same passenger twice
    for pair in layers.windows(2) {
        ride_all(&session, pair[0][0], vec![pair[1][0]; 2]);
    }
    let mut expected: Vec<_> = striders.iter().step_by(2).map(|strider| strider.geyser_id()).collect();
    expected.sort();
    assert_eq!(update(), expected);

    // Two vehicles that both say that they have the same two passengers
    for pair in layers.windows(2) {
        for vehicle in &pair[0] {
            ride_all(&session, *vehicle, pair[1].clone());
        }
    }
    let mut expected: Vec<_> = striders.iter().map(|strider| strider.geyser_id()).collect();
    // The second one of the lowest layer is nobody's passenger
    expected.remove(1);
    expected.sort();
    assert_eq!(update(), expected);
}

#[tokio::test]
async fn no_other_entity_follows_its_passengers_or_vehicles_without_an_end() {
    // Many of them would not fit on the stack either, if anything called itself for each of them
    const MANY: i32 = 1_000;
    let not_spawned = [EntityType::Player, EntityType::FishingBobber, EntityType::Marker, EntityType::Mannequin];
    let session = standing_player().await;
    on_small_stack(&session, move |session| {
        for definition in ENTITY_DEFINITIONS.values() {
            let entity_type = definition.entity_type;
            if not_spawned.contains(&entity_type) {
                continue;
            }
            for count in [1, 2] {
                stack(session, entity_type, count, true);
            }
            stack(session, entity_type, MANY, false);
        }
    });
}

/// The player is no entity of the cache, so they get there on another way.
#[tokio::test]
async fn the_player_can_be_part_of_a_circle() {
    let session = standing_player().await;
    on_small_stack(&session, |session| {
        let player = session.player_entity().entity_id();
        ride(session, player, player);
        for entity_type in [EntityType::Strider, EntityType::OakBoat, EntityType::Camel, EntityType::ArmorStand] {
            let entities = spawn_all(session, entity_type, 1);
            ride(session, FIRST, player);
            ride(session, player, FIRST);
            change(session, session.player_entity(), FIRST);
            change(session, entities[0].as_ref(), player);
            remove(session, &entities);
        }
    });
}
