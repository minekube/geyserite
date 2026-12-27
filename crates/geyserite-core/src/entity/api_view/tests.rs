//! What extensions see of the entities, and what the client sees of their changes

use bedrock_protocol_rs::packet::{AddEntityPacket, MoveEntityAbsolutePacket, MovePlayerPacket};
use bedrock_protocol_rs::types::entity_data_id::{COLOR as COLOR_ID, HITBOX, SEAT_HAS_ROTATION, WIDTH as WIDTH_ID};
use bedrock_protocol_rs::types::EntityDataValue;
use geyserite_api::geyser_entity_data_types::{
    COLOR, HITBOXES, ROTATION_LOCKED_TO_VEHICLE, SEAT_HAS_ROTATION as HAS_ROTATION, SEAT_OFFSET, VARIANT,
    VERTICAL_OFFSET, WIDTH,
};
use geyserite_api::{
    EntityData, EntityPropertyDescriptor, EntityPropertyValue, EventRegistrar, GeyserEntityDataType, GeyserEntityExt,
    Hitbox, ServerAttachParrotsEvent, ServerMountEntityEvent, ServerSpawnEntityEvent,
    ServerUpdateEntityPassengersEvent,
};
use geyserite_protocol_java::data::EntityType;
use geyserite_protocol_java::packets::clientbound::{
    ClientboundAddEntityPacket, ClientboundSetPassengersPacket, ObjectData,
};
use parking_lot::Mutex;

use super::*;
use crate::entity::{PlayerEntity, Vec3f, PLAYER_OFFSET};
use crate::geyser::Geyser;
use crate::translator::protocol::bedrock::player_auth_input::tests::spawn;
use crate::translator::protocol::java::add_entity::JavaAddEntityTranslator;
use crate::translator::protocol::java::set_passengers::JavaSetPassengersTranslator;
use crate::translator::PacketTranslator;

const PLAYER: i32 = 1;

/// The player and a cow with the id 7
async fn session_with_cow() -> (Arc<GeyserSession>, Arc<dyn GeyserEntity>) {
    let session = GeyserSession::shared_for_test().await;
    let player = session.player_entity().base();
    player.set_entity_id(PLAYER);
    player.set_uuid(Uuid::from_u128(1));
    spawn(&session, 7, EntityType::Cow, (8.5, 64.0, 8.5));
    let cow = session.by_java_id(7).unwrap();
    session.take_sent::<SetEntityDataPacket>();
    (session, cow)
}

fn set_passengers(session: &GeyserSession, vehicle: i32, passengers: &[i32]) {
    let packet = ClientboundSetPassengersPacket { entity_id: vehicle, passenger_ids: passengers.to_vec() };
    JavaSetPassengersTranslator.translate(session, packet);
}

/// The entity data that was sent for an entity since the last time
fn sent_data(session: &GeyserSession, id: u32) -> Vec<EntityDataValue> {
    let packets = session.take_sent::<SetEntityDataPacket>();
    packets.into_iter().filter_map(|mut packet| packet.metadata.entries.remove(&id)).collect()
}

#[tokio::test]
async fn an_entity_knows_who_rides_it_and_what_it_rides() {
    let (session, cow) = session_with_cow().await;
    spawn(&session, 8, EntityType::Pig, (8.5, 64.0, 8.5));
    assert!(cow.vehicle().is_none() && cow.passengers().is_empty());

    set_passengers(&session, 7, &[PLAYER, 8]);
    let ids: Vec<_> = cow.passengers().iter().map(|passenger| passenger.java_id()).collect();
    assert_eq!(ids, [PLAYER, 8]);
    let player = session.by_uuid(Uuid::from_u128(1)).unwrap();
    assert_eq!(player.vehicle().unwrap().geyser_id(), cow.geyser_id());
    assert!(player.as_player().is_some() && cow.as_avatar().is_none());

    set_passengers(&session, 7, &[8]);
    assert!(player.vehicle().is_none());
    assert_eq!(cow.passengers().len(), 1);
}

#[tokio::test]
async fn an_entity_is_seen_as_it_is_now() {
    let (session, cow) = session_with_cow().await;
    assert_eq!((cow.java_id(), cow.uuid()), (7, Some(Uuid::from_u128(7))));
    assert_eq!(cow.definition().identifier().to_string(), "minecraft:cow");
    let entity = session.entity_cache().read().get_entity_by_java_id(7).unwrap();
    entity.base().set_position(Vec3f::new(1.0, 2.0, 3.0));
    assert_eq!(cow.position(), Vector3f::new(1.0, 2.0, 3.0));

    drop(session);
    assert_eq!(cow.java_id(), 7);
    assert!(cow.vehicle().is_none());
    assert!(cow.set_override(&WIDTH, Some(1.0)).is_err(), "the player left");
}

#[tokio::test]
async fn an_override_is_shown_until_it_is_taken_back() {
    let (session, cow) = session_with_cow().await;
    let entity = session.entity_cache().read().get_entity_by_java_id(7).unwrap();
    let own_width = entity.base().bounding_box_width();
    assert_eq!(cow.value(&WIDTH), Ok(Some(own_width)));
    assert_eq!(cow.override_of(&WIDTH), Ok(None));

    cow.set_override(&WIDTH, Some(5.0)).unwrap();
    assert!(session.take_sent::<SetEntityDataPacket>().is_empty(), "everything of a tick is sent together");
    session.tick();
    assert_eq!(sent_data(&session, WIDTH_ID), [EntityDataValue::Float(5.0)]);
    session.tick();
    assert_eq!(sent_data(&session, WIDTH_ID), []);

    // The server changes it, but the client doesn't see that
    entity.base().set_bounding_box_width(2.0);
    assert_eq!((cow.value(&WIDTH), cow.override_of(&WIDTH)), (Ok(Some(5.0)), Ok(Some(5.0))));
    cow.set_override(&WIDTH, None).unwrap();
    session.tick();
    assert_eq!(sent_data(&session, WIDTH_ID), [EntityDataValue::Float(2.0)]);
    assert_eq!(cow.value(&WIDTH), Ok(Some(2.0)));
}

#[tokio::test]
async fn the_own_player_can_be_changed_too() {
    let (session, _) = session_with_cow().await;
    session.player_entity().base().set_valid(true);
    let player = EntityApiView::own_player(&session);
    assert_eq!(player.value(&WIDTH), Ok(Some(0.6)));
    player.set_override(&WIDTH, Some(3.0)).unwrap();
    session.tick();
    assert_eq!(sent_data(&session, WIDTH_ID), [EntityDataValue::Float(3.0)]);
    player.set_override(&WIDTH, None).unwrap();
    session.tick();
    assert_eq!(sent_data(&session, WIDTH_ID), [EntityDataValue::Float(0.6)]);

    session.take_sent::<MovePlayerPacket>();
    player.set_override(&VERTICAL_OFFSET, Some(3.0)).unwrap();
    let height = session.player_entity().position().y;
    assert_eq!(session.take_sent::<MovePlayerPacket>()[0].position.y, height + 3.0);
    player.set_override(&VERTICAL_OFFSET, None).unwrap();
    assert_eq!(player.value(&VERTICAL_OFFSET), Ok(Some(PLAYER_OFFSET)));
}

#[tokio::test]
async fn booleans_and_vectors_get_the_form_of_bedrock() {
    let (session, cow) = session_with_cow().await;
    cow.set_override(&HAS_ROTATION, Some(true)).unwrap();
    session.tick();
    assert_eq!(sent_data(&session, SEAT_HAS_ROTATION), [EntityDataValue::Byte(1)]);
    assert_eq!(cow.value(&HAS_ROTATION), Ok(Some(true)));
    let seat = Vector3f::new(0.0, 1.5, -1.0);
    cow.set_override(&SEAT_OFFSET, Some(seat)).unwrap();
    assert_eq!(cow.value(&SEAT_OFFSET), Ok(Some(seat)));
    assert_eq!(cow.value(&ROTATION_LOCKED_TO_VEHICLE), Ok(None));
    assert_eq!(cow.value(&VARIANT), Ok(None));
    cow.set_override(&COLOR, Some(3)).unwrap();
    session.tick();
    assert_eq!(sent_data(&session, COLOR_ID), [EntityDataValue::Byte(3)]);

    let unknown = GeyserEntityDataType::<f32>::new(Identifier::parse("test:size").unwrap());
    let error = cow.set_override(&unknown, Some(1.0)).unwrap_err();
    assert!(error.contains("Unknown entity data type: test:size"), "{error}");
    let wrong = GeyserEntityDataType::<bool>::new(WIDTH.identifier().clone());
    assert!(cow.set_override(&wrong, Some(true)).is_err());
}

#[tokio::test]
async fn hitboxes_can_be_changed_removed_and_restored() {
    let (session, cow) = session_with_cow().await;
    let sent = |hitboxes| {
        cow.set_override(&HITBOXES, hitboxes).unwrap();
        session.tick();
        let [EntityDataValue::Nbt(tag)] = &sent_data(&session, HITBOX)[..] else { panic!("no hitbox was sent") };
        let Ok(nbtx::Value::Compound(tag)) = nbtx::from_net_bytes(&mut std::io::Cursor::new(tag.as_slice())) else {
            panic!("it is no compound")
        };
        tag
    };
    let hitbox =
        Hitbox::new(Vector3f::new(-1.0, 0.0, -1.0), Vector3f::new(1.0, 2.0, 1.0), Vector3f::new(0.0, 1.0, 0.0));
    let tag = sent(Some(vec![hitbox, Hitbox::default()]));
    let nbtx::Value::List(list) = &tag["Hitboxes"] else { panic!("{tag:?}") };
    let nbtx::Value::Compound(first) = &list[0] else { panic!("{list:?}") };
    assert_eq!((&first["MinX"], &first["MaxY"]), (&nbtx::Value::Float(-1.0), &nbtx::Value::Float(2.0)));
    assert_eq!((first.len(), &first["PivotY"]), (9, &nbtx::Value::Float(1.0)));
    assert_eq!(cow.value(&HITBOXES), Ok(Some(vec![hitbox, Hitbox::default()])));

    let tag = sent(Some(Vec::new()));
    assert_eq!((tag.len(), &tag["MaxX"]), (9, &nbtx::Value::Float(0.0)));
    assert_eq!(cow.value(&HITBOXES), Ok(Some(Vec::new())));

    assert!(sent(None).is_empty());
    assert_eq!(cow.value(&HITBOXES), Ok(None));
}

#[tokio::test]
async fn an_entity_can_be_shown_higher_without_turning_it() {
    let (session, cow) = session_with_cow().await;
    let entity = session.entity_cache().read().get_entity_by_java_id(7).unwrap();
    entity.base().set_rotation(90.0, 45.0, 90.0);
    session.take_sent::<MoveEntityAbsolutePacket>();
    assert_eq!(cow.value(&VERTICAL_OFFSET), Ok(Some(0.0)));

    cow.set_override(&VERTICAL_OFFSET, Some(1.5)).unwrap();
    let moved = session.take_sent::<MoveEntityAbsolutePacket>();
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].position.y, 65.5);
    assert!((moved[0].rotation.y - 90.0).abs() < 2.0, "{:?}", moved[0].rotation);
    assert_eq!(entity.base().yaw(), 90.0);
    assert_eq!(cow.position().y, 64.0, "nothing changes on Java");
    assert_eq!((cow.value(&VERTICAL_OFFSET), cow.override_of(&VERTICAL_OFFSET)), (Ok(Some(1.5)), Ok(Some(1.5))));

    cow.set_override(&VERTICAL_OFFSET, None).unwrap();
    assert_eq!(session.take_sent::<MoveEntityAbsolutePacket>()[0].position.y, 64.0);
}

#[tokio::test]
async fn properties_are_sent_with_the_tick_or_at_once() {
    let (session, _) = session_with_cow().await;
    let entity = spawn(&session, 20, EntityType::Zombie, (8.5, 64.0, 8.5));
    let zombie = session.by_java_id(20).unwrap();
    session.take_sent::<SetEntityDataPacket>();
    let id = |name: &str| Identifier::parse(name).unwrap();
    let (age, happy) = (id("test:age"), id("test:happy"));
    let error = zombie.update_property(&age, None).unwrap_err();
    assert!(error.contains("no registered properties"), "{error}");

    entity.base().register_entity_properties(
        [
            EntityPropertyDescriptor::Int { identifier: age.clone(), default: 1, min: 0, max: 10 },
            EntityPropertyDescriptor::Boolean { identifier: happy.clone(), default: false },
        ]
        .into(),
    );
    entity.base().drain_registered_entity_properties();
    let sent = || {
        let packets = session.take_sent::<SetEntityDataPacket>();
        let properties = packets.into_iter().flat_map(|packet| packet.properties.int_properties);
        properties.map(|property| (property.index, property.value)).collect::<Vec<_>>()
    };

    zombie.update_property(&age, Some(EntityPropertyValue::Int(4))).unwrap();
    assert_eq!(sent(), []);
    session.tick();
    assert_eq!(sent(), [(0, 4)]);

    let update = |age_value, immediate| {
        zombie.update_properties_batched(
            |updater| {
                updater
                    .update(&happy, Some(EntityPropertyValue::Boolean(true)))
                    .update(&age, Some(EntityPropertyValue::Int(age_value)));
            },
            immediate,
        )
    };
    assert!(update(11, true).is_err());
    session.tick();
    assert_eq!(sent(), [], "one wrong value stops all of them");
    update(5, true).unwrap();
    assert_eq!(sent(), [(0, 5), (1, 1)]);
    zombie.update_property(&age, None).unwrap();
    session.tick();
    assert_eq!(sent(), [(0, 1)]);
}

#[tokio::test]
async fn emotes_are_announced_unless_nobody_has_a_name() {
    let (session, _) = session_with_cow().await;
    spawn(&session, 9, EntityType::Mannequin, (8.5, 64.0, 8.5));
    let alex = Arc::new(PlayerEntity::new(70, Uuid::from_u128(70), Some("Alex".to_owned()), None));
    alex.base().set_entity_id(70);
    assert!(session.entity_cache().read().cache_entity(alex));

    let flags = |java_id, silent| {
        let entity = session.by_java_id(java_id).unwrap();
        entity.as_avatar().unwrap().show_emote("wave", silent);
        let packet = session.take_sent::<EmotePacket>().pop().unwrap();
        assert_eq!((packet.runtime_entity_id, packet.emote_id.as_str()), (entity.geyser_id(), "wave"));
        packet.flags.into_iter().collect::<Vec<_>>()
    };
    assert_eq!(flags(PLAYER, false), []);
    assert_eq!(flags(PLAYER, true), [EmoteFlag::MuteEmoteChat]);
    assert_eq!(flags(70, false), []);
    assert_eq!(flags(9, false), [EmoteFlag::MuteEmoteChat], "the mannequin has no name");
    assert!(session.by_java_id(9).unwrap().as_player().is_none());
}

#[tokio::test]
async fn events_tell_which_player_sees_the_entity() {
    let session = GeyserSession::shared_for_test().await;
    let uuid = Uuid::new_v4();
    session.player_entity().base().set_uuid(uuid);
    session.player_entity().base().set_entity_id(PLAYER);
    let log = Arc::new(Mutex::new(Vec::new()));
    // Other tests use the same event bus
    let bus = Geyser::instance().event_bus();
    let lines = log.clone();
    bus.subscribe(move |event: &mut ServerSpawnEntityEvent| {
        if event.connection().uuid() == uuid {
            let java_type = event.entity_type();
            let bedrock = java_type.default_bedrock_definition().unwrap();
            lines.lock().push(format!("{} is {} wide", java_type.identifier(), java_type.width()));
            assert_eq!(bedrock.identifier(), event.definition().unwrap().identifier());
            let is_second = event.entity_id() == 8;
            event.set_cancelled(is_second);
            event.pre_spawn_consumer(|entity| entity.set_override(&WIDTH, Some(5.0)).unwrap());
        }
    });
    let lines = log.clone();
    bus.subscribe(move |event: &mut ServerMountEntityEvent| {
        if event.connection().uuid() == uuid {
            lines.lock().push(format!("{} mounts {}", event.added_passenger().java_id(), event.vehicle().java_id()));
        }
    });
    let lines = log.clone();
    bus.subscribe(move |event: &mut ServerAttachParrotsEvent| {
        if event.connection().uuid() == uuid {
            lines.lock().push(format!("a parrot {} sits on {}", event.variant(), event.player().java_id()));
            let is_left = !event.right();
            event.set_cancelled(is_left);
        }
    });

    let spawn_only = |id| {
        let packet = ClientboundAddEntityPacket {
            entity_id: id,
            uuid: Uuid::from_u128(id as u128),
            entity_type: EntityType::Cow as i32,
            x: 0.0,
            y: 64.0,
            z: 0.0,
            velocity_x: 0.0,
            velocity_y: 0.0,
            velocity_z: 0.0,
            pitch: 0.0,
            yaw: 0.0,
            head_yaw: 0.0,
            data: ObjectData::None,
        };
        JavaAddEntityTranslator.translate(&session, packet);
        session.by_java_id(id)
    };
    assert_eq!(spawn_only(7).unwrap().override_of(&WIDTH), Ok(Some(5.0)));
    assert!(spawn_only(8).is_none());
    set_passengers(&session, 7, &[PLAYER]);

    let player = session.player_entity();
    let cx = Cx::new(&session, player);
    session.take_sent::<AddEntityPacket>();
    cx.class().find::<PlayerClass>().unwrap().set_left_parrot(cx, Some(1));
    assert!(session.take_sent::<AddEntityPacket>().is_empty());
    cx.class().find::<PlayerClass>().unwrap().set_right_parrot(cx, Some(2));
    assert_eq!(session.take_sent::<AddEntityPacket>().len(), 1);

    let cow = "minecraft:cow is 0.9 wide";
    assert_eq!(*log.lock(), [cow, cow, "1 mounts 7", "a parrot 1 sits on 1", "a parrot 2 sits on 1"]);
}
