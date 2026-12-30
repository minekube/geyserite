//! The client can't move an entity as far as the 0/0 moves, so it gets all of them again

use geyserite_protocol_java::data::Effect;

use super::super::choice::LIMIT;
use super::moving::*;
use super::*;

fn geyser_id(session: &GeyserSession, java_id: i32) -> u64 {
    session.entity_cache().read().get_entity_by_java_id(java_id).unwrap().geyser_id()
}

/// Where in all packets the first one like this is
fn index_of(session: &GeyserSession, packet: &impl VersionedPacket, sent: &[Bytes]) -> usize {
    session.sent_packets.lock().clear();
    session.send_packet(packet);
    let packet = session.sent_packets.lock().pop().unwrap();
    sent.iter().position(|it| *it == packet).unwrap_or_else(|| panic!("it was not sent"))
}

/// Everything about living entities that doesn't come with [`AddEntityPacket`]
fn looks(session: &GeyserSession) -> (Vec<String>, BTreeMap<String, (f32, f32)>) {
    let armor = session.take_sent::<MobArmorEquipmentPacket>().into_iter().map(|it| format!("{it:?}"));
    let hands = session.take_sent::<MobEquipmentPacket>().into_iter().map(|it| format!("{it:?}"));
    let attributes = session.take_sent::<UpdateAttributesPacket>().into_iter().flat_map(|it| {
        it.attributes
            .into_iter()
            .map(move |at| (format!("{} {}", it.runtime_entity_id, at.name), (at.value, at.maximum)))
    });
    let mut looks: Vec<_> = armor.chain(hands).collect();
    looks.sort();
    looks.dedup();
    (looks, attributes.collect())
}

#[tokio::test]
async fn they_look_as_before() {
    let session = at_the_border().await;
    from_server(&session, &add_entity(100, EntityType::Horse, BORDER.point([4.5, 64.0, 8.5])));
    from_server(&session, &add_entity(101, EntityType::Zombie, BORDER.point([6.5, 64.0, 8.5])));
    let stone = |slot| EquipmentEntryJava {
        slot,
        item: ItemStackJava { item_id: 1, count: 1, data_components: Default::default() },
    };
    use EquipmentSlotJava::{Body, Helmet, MainHand, OffHand};
    from_server(&session, &ClientboundSetEquipmentPacket { entity_id: 100, equipment: vec![stone(Body)] });
    let equipment = vec![stone(Helmet), stone(MainHand), stone(OffHand)];
    from_server(&session, &ClientboundSetEquipmentPacket { entity_id: 101, equipment });
    // Jump strength, movement speed, and the speed once more
    for (attribute_id, value) in [(19, 0.9), (26, 0.3), (26, 0.2)] {
        let attributes = vec![EntityAttribute { attribute_id, value, modifiers: Vec::new() }];
        from_server(&session, &ClientboundUpdateAttributesPacket { entity_id: 100, attributes });
    }
    end_step(&session);
    let before = looks(&session);
    assert!(before.0.len() >= 4 && before.1.len() >= 2, "{before:?}");
    settle(&session);

    from_client(&session, &input(OLD));
    assert_eq!(offset(&session), BORDER);
    let mut after = looks(&session);
    // The empty hands of the horse are new, but look the same
    after.0.retain(|it| {
        before.0.contains(it) || !it.contains(&format!("runtime_entity_id: {}", geyser_id(&session, 100)))
    });
    assert_eq!(after.1, before.1);
    assert_eq!(after.0, before.0);

    from_server(&session, &ClientboundRemoveEntitiesPacket { entity_ids: vec![100, 101] });
    end_step(&session);
    assert!(session.origin().unwrap().state.lock().entities.is_empty());
}

#[tokio::test]
async fn they_belong_together_as_before() {
    let session = at_the_border().await;
    for (id, kind) in [(100, EntityType::Minecart), (101, EntityType::Zombie), (102, EntityType::Cow)] {
        from_server(&session, &add_entity(id, kind, BORDER.point([f64::from(id - 96), 64.0, 8.5])));
    }
    from_server(&session, &ClientboundSetPassengersPacket { entity_id: 100, passenger_ids: vec![101] });
    from_server(&session, &ClientboundSetEntityLinkPacket { entity_id: 102, attached_to_id: 101 });
    settle(&session);
    from_client(&session, &input(OLD));
    assert_eq!(offset(&session), BORDER);

    let sent = session.sent_packets.lock().clone();
    let [cart, zombie, cow] = [100, 101, 102].map(|id| geyser_id(&session, id));
    let added: Vec<_> = session.take_sent::<AddEntityPacket>();
    let leashes: Vec<_> = session.take_sent::<SetEntityDataPacket>();
    let last_add = added.iter().map(|it| index_of(&session, it, &sent)).max().unwrap();
    for id in [cart, zombie, cow] {
        let add = added.iter().find(|it| it.runtime_entity_id == id).unwrap_or_else(|| panic!("{id} is gone"));
        let remove = index_of(&session, &RemoveEntityPacket::new(id as i64), &sent);
        assert!(remove < index_of(&session, add, &sent), "{id} is removed at last");
    }
    let link = EntityLinkData::new(cart as i64, zombie as i64, EntityLinkType::Rider);
    assert!(index_of(&session, &SetEntityLinkPacket::new(link), &sent) > last_add);
    let holder = entity_data_id::LEASH_HOLDER;
    let leash = leashes.iter().find(|it| it.runtime_entity_id == cow && it.metadata.entries.contains_key(&holder));
    assert!(index_of(&session, leash.expect("the cow is loose"), &sent) > last_add);
}

/// The armor stands of the names and the parrots aren't in the entity cache
#[tokio::test]
async fn what_belongs_to_one_entity_comes_with_it() {
    let session = at_the_border().await;
    from_server(&session, &add_entity(100, EntityType::Interaction, BORDER.point([4.5, 64.0, 8.5])));
    let name = EntityMetadataValue::OptionalComponent(Some(Default::default()));
    let metadata = vec![
        EntityMetadataEntry { id: 2, value: name },
        EntityMetadataEntry { id: 3, value: EntityMetadataValue::Boolean(true) },
    ];
    from_server(&session, &ClientboundSetEntityDataPacket { entity_id: 100, metadata });
    end_step(&session);
    let before = session.take_sent::<AddEntityPacket>();
    settle(&session);
    from_client(&session, &input(OLD));
    let after = session.take_sent::<AddEntityPacket>();
    assert_eq!(after.len(), before.len());
    for (after, before) in after.iter().zip(&before) {
        let difference = f64::from(before.position.0) - f64::from(after.position.0);
        assert!((difference - BORDER.point([0.0; 3])[0]).abs() < 0.01, "{before:?} {after:?}");
    }
}

/// The player isn't one of the entities that come again, but others can sit on them
#[tokio::test]
async fn who_sits_on_the_player_stays_there() {
    let session = at_the_border().await;
    from_server(&session, &add_entity(100, EntityType::TextDisplay, BORDER.point([0.5, 66.0, 8.5])));
    let text = EntityMetadataValue::Component(r#""Hello""#.to_string());
    let metadata = vec![EntityMetadataEntry { id: 23, value: text }];
    from_server(&session, &ClientboundSetEntityDataPacket { entity_id: 100, metadata });
    // The first one isn't there on the client, so the other doesn't steer
    from_server(&session, &ClientboundSetPassengersPacket { entity_id: 1, passenger_ids: vec![99, 100] });
    end_step(&session);
    let shown = session.take_sent::<DebugDrawerPacket>().pop().expect("the text is shown").shapes;
    settle(&session);
    from_client(&session, &input(OLD));
    assert_eq!(offset(&session), BORDER);
    let links: Vec<_> = session.take_sent::<SetEntityLinkPacket>().into_iter().map(|it| it.entity_link).collect();
    let (player, text) = (session.player_entity().geyser_id(), geyser_id(&session, 100));
    assert_eq!(links, [EntityLinkData::new(player as i64, text as i64, EntityLinkType::Passenger)]);
    let sent = session.sent_packets.lock().clone();
    let add = session.take_sent::<AddEntityPacket>().into_iter().find(|it| it.runtime_entity_id == text).unwrap();
    let again = session.take_sent::<DebugDrawerPacket>();
    let last = again.last().expect("the text is gone");
    assert_eq!(last.shapes[0].attached_to_entity_id, shown[0].attached_to_entity_id);
    assert!(index_of(&session, last, &sent) > index_of(&session, &add, &sent));
}

#[tokio::test]
async fn effects_last_as_long_as_before() {
    let session = at_the_border().await;
    from_server(&session, &add_entity(100, EntityType::Horse, BORDER.point([4.5, 64.0, 8.5])));
    let effect = |effect, duration| ClientboundUpdateMobEffectPacket {
        entity_id: 100,
        effect,
        amplifier: 2,
        duration,
        ambient: false,
        show_particles: true,
        show_icon: true,
        blend: false,
    };
    for (kind, duration) in [
        (Effect::JumpBoost, 100),
        (Effect::SlowFalling, -1),
        (Effect::Speed, 5),
        (Effect::Speed, 11),
        (Effect::Poison, 100),
    ] {
        from_server(&session, &effect(kind, duration));
    }
    from_server(&session, &ClientboundRemoveMobEffectPacket { entity_id: 100, effect: Effect::Poison });
    let before = session.take_sent::<MobEffectPacket>();
    // That are 12 ticks
    settle(&session);
    from_client(&session, &input(OLD));
    assert_eq!(offset(&session), BORDER);
    let after: Vec<_> = session.take_sent::<MobEffectPacket>().iter().map(|it| (it.effect_id, it.duration)).collect();
    assert_eq!(after, [(before[0].effect_id, 88), (before[1].effect_id, -1)]);
}

/// The server mostly tells about a vehicle before the player gets on
#[tokio::test]
async fn a_vehicle_that_waits_for_its_rider_moves_too() {
    let session = at_the_border().await;
    from_server(&session, &add_entity(100, EntityType::Strider, BORDER.point([4.5, 64.0, 8.5])));
    let attributes = vec![EntityAttribute { attribute_id: 26, value: 0.2, modifiers: Vec::new() }];
    from_server(&session, &ClientboundUpdateAttributesPacket { entity_id: 100, attributes });
    settle(&session);
    from_client(&session, &input(OLD));
    assert_eq!(offset(&session), BORDER);
    let strider = session.entity_cache().read().get_entity_by_java_id(100).unwrap();
    let x = strider
        .base()
        .parked_vehicle()
        .lock()
        .as_ref()
        .expect("nothing is known of it")
        .component()
        .bounding_box
        .middle_x();
    assert_eq!(x, 4.5);
}

/// The client can move them that far, and would show them without their skin if they came again
#[tokio::test]
async fn who_looks_like_a_player_is_teleported() {
    let session = at_the_border().await;
    from_server(&session, &add_entity(100, EntityType::Mannequin, BORDER.point([4.5, 64.0, 8.5])));
    settle(&session);
    from_client(&session, &input(OLD));
    assert_eq!(offset(&session), BORDER);
    let id = geyser_id(&session, 100);
    let moves = session.take_sent::<MovePlayerPacket>();
    let its = moves.iter().find(|it| it.runtime_entity_id == id).expect("it stays behind");
    assert_eq!((its.position.x, its.mode), (4.5, MoveMode::Teleport));
    assert_eq!(session.take_sent::<RemoveEntityPacket>().len(), 0);
}

/// A client that is slower to read the chunks lets a horse fall through the ground, with the player on it
#[tokio::test]
async fn a_vehicle_waits_for_the_ground() {
    let session = at_the_border().await;
    // Lower, there is nothing in the chunks of the test
    let ground = (0..128).rev().find(|y| session.get_block_at(LIMIT as i32, *y, 8) != 0).expect("a floor") as f32 + 1.0;
    let at = |x: f32| BORDER.point([f64::from(x), f64::from(ground), 8.5]);
    from_server(&session, &add_entity(100, EntityType::OakBoat, at(-0.25)));
    from_server(&session, &ClientboundSetPassengersPacket { entity_id: 100, passenger_ids: vec![1] });
    settle(&session);
    let boat = session.entity_cache().read().get_entity_by_java_id(100).unwrap();
    let steer = |x: f32, y: f32| {
        let mut input = input([x, y, 8.5]);
        input.position.1 = y + boat.bedrock_offset();
        input.input_data.insert(PlayerAuthInputData::InClientPredictedInVehicle);
        input.predicted_vehicle = boat.geyser_id() as i64;
        input
    };
    from_client(&session, &steer(OLD[0], ground));
    assert_eq!(offset(&session), BORDER);
    from_client(&session, &steer(NEW[0], ground));
    session.take_sent::<AddEntityPacket>();
    take_java::<ServerboundMoveVehiclePacket>(&session);

    let mut again = 0;
    let (mut y, mut speed) = (ground, 0.0);
    for _ in 0..10 {
        speed += 0.08;
        y -= speed;
        from_client(&session, &steer(NEW[0], y));
        again += session.take_sent::<AddEntityPacket>().len();
    }
    let lowest = take_java::<ServerboundMoveVehiclePacket>(&session).iter().map(|it| it.y).fold(f64::MAX, f64::min);
    assert!(lowest > f64::from(ground) - 0.3, "the server believes {lowest}");
    assert_eq!(again, 1, "the client has to get it back");

    // Where there is no ground, or later, it can fall
    session.origin().unwrap().state.lock().holds_for = 0;
    from_client(&session, &steer(NEW[0], y));
    assert_eq!(take_java::<ServerboundMoveVehiclePacket>(&session).last().unwrap().y, f64::from(y));
}
