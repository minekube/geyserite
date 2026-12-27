//! Vehicles that move through a real world

use std::sync::Arc;

use geyserite_protocol_java::data::EntityType;
use geyserite_protocol_java::packets::clientbound::{
    ClientboundEntityPositionSyncPacket, ClientboundMoveEntityPosPacket, ClientboundMoveEntityRotPacket,
    ClientboundTeleportEntityPacket, EntityDelta, PositionElement, SyncedPosition,
};
use geyserite_protocol_java::packets::serverbound::ServerboundMoveVehiclePacket;

use super::*;
use crate::inventory::GeyserItemStack;
use crate::level::java_dimension::JavaDimension;
use crate::translator::protocol::bedrock::player_auth_input::tests::{spawn, standing_player};
use crate::translator::protocol::java::{
    JavaEntityPositionSyncTranslator, JavaMoveEntityPosTranslator, JavaMoveEntityRotTranslator,
    JavaTeleportEntityTranslator,
};
use crate::translator::PacketTranslator;

/// The player steers a vehicle at this place. The ground is at 64.
async fn riding(kind: EntityType, position: (f64, f64, f64)) -> (Arc<GeyserSession>, Arc<dyn Entity>) {
    let session = standing_player().await;
    let id = |name| session.item_mappings().get_by_identifier(name).unwrap().java_id;
    let stick = match kind {
        EntityType::Strider => "minecraft:warped_fungus_on_a_stick",
        _ => "minecraft:carrot_on_a_stick",
    };
    session.player_inventory().write().set_item(36, GeyserItemStack::new(id(stick), 1));

    let vehicle = spawn(&session, 7, kind, position);
    vehicle.base().set_flag(EntityFlag::Saddled, true);
    vehicle.base().set_on_ground(true);
    vehicle.base().set_passengers(vec![session.player_entity().geyser_id()]);
    session.player_entity().base().set_vehicle(Some(vehicle.geyser_id()));
    let kind = VehicleKind::from_java_type(kind).unwrap();
    session.mount_client_vehicle(kind, vehicle.as_ref());
    // The camel stood up long ago
    session.world_cache().set_game_ticks(1000);
    session.take_sent::<MoveEntityDeltaPacket>();
    session.sent_java_packets.lock().clear();
    (session, vehicle)
}

/// Here an `f32` only knows steps of 1/16 block
const FAR: [f64; 3] = [1_000_000.3, 64.1, -1_000_000.7];

/// Where the simulation of the vehicle goes on from
fn feet(session: &GeyserSession) -> [f64; 3] {
    let bounding_box = session.with_mounted_vehicle(|it| it.component().bounding_box).unwrap();
    [bounding_box.middle_x(), bounding_box.min_y(), bounding_box.middle_z()]
}

fn position_sync(entity: &dyn Entity, position: [f64; 3]) -> ClientboundEntityPositionSyncPacket {
    ClientboundEntityPositionSyncPacket {
        id: entity.entity_id(),
        position: SyncedPosition::End(position),
        yaw: 0.0,
        pitch: 0.0,
        head_yaw: 0.0,
        on_ground: true,
    }
}

fn set_speed(session: &GeyserSession, vehicle: &dyn Entity, speed: f64) {
    session.change_vehicle(vehicle, |it| it.set_attribute(VehicleAttribute::MovementSpeed, speed));
}

fn fill(
    session: &GeyserSession,
    (xs, y, zs): (std::ops::RangeInclusive<i32>, i32, std::ops::RangeInclusive<i32>),
    state: &str,
) {
    let state = BlockState::by_identifier(state).unwrap().java_id();
    for x in xs {
        for z in zs.clone() {
            session.chunk_cache().write().update_block(x, y, z, state);
        }
    }
}

fn assert_near(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 1e-4, "expected {expected}, got {actual}");
}

#[tokio::test]
async fn lava_flows_faster_in_the_nether() {
    let mut pushes = Vec::new();
    for ultrawarm in [false, true] {
        let (session, horse) = riding(EntityType::Horse, (8.5, 64.0, 8.5)).await;
        session.set_dimension_type(Arc::new(JavaDimension {
            min_y: 0,
            height: 256,
            piglin_safe: false,
            ultrawarm,
            bedrock_id: 0,
            is_nether_like: false,
            default_clock: None,
        }));
        for (x, level) in [(7, 1), (8, 2), (9, 3)] {
            fill(&session, (x..=x, 64, 5..=11), &format!("minecraft:lava[level={level}]"));
        }
        // Otherwise it also flows to the side
        fill(&session, (6..=6, 64, 5..=11), "minecraft:stone");
        fill(&session, (10..=10, 64, 5..=11), "minecraft:stone");
        session.tick();
        pushes.push(horse.base().motion().x);
    }
    // Lava takes half of the speed. It is so slow in the overworld that the minimum counts.
    assert_near(pushes[0], 0.0045 / 2.0);
    assert_near(pushes[1], 0.007 / 2.0);
}

#[tokio::test]
async fn falling_water_only_drags_down_next_to_solid_blocks() {
    let mut speeds = Vec::new();
    for wall in
        ["minecraft:air", "minecraft:oak_slab[type=bottom,waterlogged=false]", "minecraft:ice", "minecraft:stone"]
    {
        let (session, horse) = riding(EntityType::Horse, (8.5, 70.0, 8.5)).await;
        for y in 66..=75 {
            fill(&session, (6..=10, y, 6..=10), wall);
            fill(&session, (7..=9, y, 7..=9), "minecraft:water[level=8]");
        }
        session.tick();
        speeds.push(horse.base().motion().y);
    }
    assert_eq!(speeds[0], speeds[1]);
    assert_eq!(speeds[0], speeds[2]);
    // Water leaves four fifths of the push
    assert_near(speeds[3] - speeds[0], -0.014 * 0.8);
}

#[tokio::test]
async fn water_that_flows_past_lava_is_not_steeper() {
    let mut motions = Vec::new();
    for neighbor in ["minecraft:stone", "minecraft:lava[level=0]"] {
        let (session, pig) = riding(EntityType::Pig, (8.5, 70.0, 8.5)).await;
        fill(&session, (8..=8, 70, 8..=8), "minecraft:water[level=4]");
        fill(&session, (9..=9, 70, 8..=8), neighbor);
        fill(&session, (7..=7, 70, 8..=8), "minecraft:water[level=4]");
        session.with_mounted_vehicle(|vehicle| {
            vehicle.push_by_fluid(Cx::new(&session, pig.as_ref()), Fluid::Water, 0.014)
        });
        motions.push(pig.base().motion().x);
    }
    assert_eq!(motions[0], motions[1]);
}

#[tokio::test]
async fn boats_get_stuck_in_cobwebs() {
    let distance = |block| async move {
        let (session, boat) = riding(EntityType::OakBoat, (8.5, 64.0, 8.5)).await;
        fill(&session, (7..=9, 64, 7..=9), block);
        session.set_vehicle_input((0.0, 1.0));
        session.tick();
        (boat.position().z - 8.5, boat.base().motion())
    };
    let (free, motion) = distance("minecraft:air").await;
    assert_near(free, 0.04);
    assert_near(motion.z, 0.04);
    let (stuck, motion) = distance("minecraft:cobweb").await;
    assert_near(stuck, 0.04 * 0.25);
    assert_eq!(motion, Vec3f::zero());
}

#[tokio::test]
async fn boats_slide_down_honey_blocks() {
    let mut speeds = Vec::new();
    for wall in ["minecraft:air", "minecraft:honey_block"] {
        // Honey is smaller than a block, so the boat can be in the block next to it
        let (session, boat) = riding(EntityType::OakBoat, (8.25, 70.0, 8.5)).await;
        for y in 65..=75 {
            fill(&session, (9..=9, y, 8..=8), wall);
        }
        boat.base().set_on_ground(false);
        boat.base().set_motion(Vec3f::new(0.0, -0.5, 0.0));
        session.tick();
        speeds.push(boat.base().motion().y);
    }
    assert_near(speeds[0], -0.54);
    assert_near(speeds[1], -0.05);
}

#[tokio::test]
async fn soul_sand_slows_animals_but_not_boats() {
    for (kind, slowdown) in [(EntityType::Horse, 0.4), (EntityType::OakBoat, 1.0)] {
        let mut speeds = Vec::new();
        for ground in ["minecraft:stone", "minecraft:soul_sand"] {
            let (session, vehicle) = riding(kind, (8.5, 64.0, 8.5)).await;
            fill(&session, (5..=11, 63, 5..=11), ground);
            session.set_vehicle_input((0.0, 1.0));
            // On soul sand it first sinks in a little
            vehicle.base().set_motion(Vec3f::new(0.0, -0.2, 0.0));
            session.tick();
            speeds.push(vehicle.base().motion().z);
        }
        assert_near(speeds[1] / speeds[0], slowdown);
    }
}

#[tokio::test]
async fn horses_jump_half_as_high_from_honey() {
    let mut speeds = Vec::new();
    for ground in ["minecraft:stone", "minecraft:honey_block"] {
        let height = if ground == "minecraft:stone" { 64.0 } else { 63.9375 };
        let (session, horse) = riding(EntityType::Horse, (8.5, height, 8.5)).await;
        fill(&session, (5..=11, 63, 5..=11), ground);
        session.jump_with_vehicle(100);
        session.tick();
        speeds.push(horse.base().motion().y);
        assert!(horse.position().y > 64.0);
    }
    assert_near(speeds[0], (0.7 - 0.08) * 0.98);
    assert_near(speeds[1], (0.7 * 0.5 - 0.08) * 0.98);
}

#[tokio::test]
async fn camels_dash_less_far_from_soul_sand() {
    let mut distances = Vec::new();
    for ground in ["minecraft:stone", "minecraft:soul_sand"] {
        let height = if ground == "minecraft:stone" { 64.0 } else { 63.875 };
        let (session, camel) = riding(EntityType::Camel, (8.5, height, 8.5)).await;
        fill(&session, (0..=15, 63, 0..=15), ground);
        set_speed(&session, camel.as_ref(), 0.09);
        session.jump_with_vehicle(100);
        session.tick();
        distances.push(camel.position().z - 8.5);
        assert_near(camel.position().y - height as f32, 1.4285 * 0.42);
    }
    assert_near(distances[0], 22.2222 * 0.09);
    assert_near(distances[1], 22.2222 * 0.09 * 0.4);
}

#[tokio::test]
async fn a_camel_that_sits_does_not_listen() {
    let (session, camel) = riding(EntityType::Camel, (8.5, 64.0, 8.5)).await;
    session.change_vehicle(camel.as_ref(), |it| it.set_last_pose_tick(-1));
    session.player_entity().base().set_yaw(50.0);
    session.set_vehicle_input((0.0, 1.0));
    session.jump_with_vehicle(100);
    for _ in 0..5 {
        session.tick();
    }
    assert_eq!(camel.position(), Vec3f::new(8.5, 64.0, 8.5));
    assert_eq!(camel.base().yaw(), 0.0);
    assert!(!camel.base().get_flag(EntityFlag::CanDash));
}

/// Only commands can put a saddle on a llama. Then the player steers it like a horse, but the server
/// never gets a move that comes from the client.
#[tokio::test]
async fn we_move_llamas_with_a_saddle() {
    use crate::translator::protocol::bedrock::player_auth_input::tests::{standing, tick};
    use bedrock_protocol_rs::packet::PlayerAuthInputData;

    for (kind, client_may_move) in
        [(EntityType::Horse, true), (EntityType::Llama, false), (EntityType::TraderLlama, false)]
    {
        let (session, vehicle) = riding(kind, (8.5, 64.0, 8.5)).await;
        set_speed(&session, vehicle.as_ref(), 0.2);
        session.set_vehicle_input((0.0, 1.0));
        session.tick();
        assert!(vehicle.position().z > 8.5, "{kind:?}");
        session.sent_java_packets.lock().clear();

        let input = standing(&session, &[PlayerAuthInputData::InClientPredictedInVehicle]);
        let has_moved = tick(&session, input).iter().any(|(id, _)| *id == ServerboundMoveVehiclePacket::PACKET_ID);
        assert_eq!(has_moved, client_may_move, "{kind:?}");
    }
}

#[tokio::test]
async fn pigs_walk_up_a_block() {
    let (session, pig) = riding(EntityType::Pig, (8.5, 64.0, 8.5)).await;
    set_speed(&session, pig.as_ref(), 0.25);
    fill(&session, (0..=15, 64, 10..=15), "minecraft:stone");
    for _ in 0..40 {
        session.tick();
    }
    assert_near(pig.position().y, 65.0);
}

#[tokio::test]
async fn boosts_make_pigs_faster_until_they_end() {
    let mut speeds = Vec::new();
    for boost in [0, 4] {
        let (session, pig) = riding(EntityType::Pig, (8.5, 64.0, 2.5)).await;
        set_speed(&session, pig.as_ref(), 0.25);
        session.change_vehicle(pig.as_ref(), |it| it.start_boost(boost));
        let mut last = pig.position().z;
        let steps: Vec<f32> = (0..30)
            .map(|_| {
                session.tick();
                let step = pig.position().z - last;
                last = pig.position().z;
                step
            })
            .collect();
        speeds.push(steps);
    }
    // A quarter of the boost is over in the first tick
    let first = 1.0 + 1.15 * std::f32::consts::FRAC_PI_4.sin();
    assert_near(speeds[1][0] / speeds[0][0], first);
    assert_near(speeds[1][29], speeds[0][29]);
}

#[tokio::test]
async fn striders_walk_on_lava() {
    let (session, strider) = riding(EntityType::Strider, (8.5, 64.5, 4.5)).await;
    set_speed(&session, strider.as_ref(), 0.175);
    fill(&session, (0..=15, 64, 0..=15), "minecraft:lava[level=0]");
    for _ in 0..20 {
        session.tick();
    }
    let position = strider.position();
    assert_near(position.y, 64.5);
    assert!(position.z > 5.0, "{position:?}");
}

#[tokio::test]
async fn open_trapdoors_continue_the_ladder_below() {
    let mut speeds = Vec::new();
    for facing in ["north", "south"] {
        // The trapdoor is at the south side of its block
        let (session, pig) = riding(EntityType::Pig, (8.5, 70.5, 8.36)).await;
        let trapdoor = "minecraft:oak_trapdoor[facing=north,half=bottom,open=true,powered=false,waterlogged=false]";
        let ladder = format!("minecraft:ladder[facing={facing},waterlogged=false]");
        fill(&session, (8..=8, 70, 8..=8), trapdoor);
        fill(&session, (8..=8, 69, 8..=8), &ladder);
        session.player_entity().base().set_yaw(180.0);
        pig.base().set_on_ground(false);
        pig.base().set_motion(Vec3f::new(0.0, -0.4, 0.0));
        session.tick();
        speeds.push(pig.base().motion().y);
    }
    assert_near(speeds[0], (-0.15 - 0.08) * 0.98);
    assert_near(speeds[1], (-0.4 - 0.08) * 0.98);
}

#[tokio::test]
async fn the_client_only_hears_what_changed() {
    let (session, boat) = riding(EntityType::OakBoat, (8.5, 64.0, 8.5)).await;
    session.tick();
    let packets = session.take_sent::<MoveEntityDeltaPacket>();
    let [packet] = &packets[..] else { panic!("{packets:?}") };
    assert!(packet.has_flag(MoveEntityDeltaFlag::OnGround));
    for flag in [
        MoveEntityDeltaFlag::HasX,
        MoveEntityDeltaFlag::HasY,
        MoveEntityDeltaFlag::HasZ,
        MoveEntityDeltaFlag::HasYaw,
        MoveEntityDeltaFlag::HasHeadYaw,
        MoveEntityDeltaFlag::HasPitch,
    ] {
        assert!(!packet.has_flag(flag), "{flag:?}");
    }

    boat.base().set_motion(Vec3f::new(0.0, 0.5, 0.0));
    session.sent_java_packets.lock().clear();
    session.tick();
    let packets = session.take_sent::<MoveEntityDeltaPacket>();
    let [packet] = &packets[..] else { panic!("{packets:?}") };
    assert!(packet.has_flag(MoveEntityDeltaFlag::HasY));
    assert!(!packet.has_flag(MoveEntityDeltaFlag::OnGround));
    // Boats are higher on Bedrock
    assert_near(packet.y, 64.46 + boat.bedrock_offset());

    // Java gets the exact position, and the boat is not turned there
    let mut expected = bytes::BytesMut::new();
    let y = session.with_mounted_vehicle(|it| it.component().bounding_box.min_y()).unwrap();
    ServerboundMoveVehiclePacket::new(8.5, y, 8.5, 0.0, 0.0, false).encode(&mut expected);
    let sent = session.sent_java_packets.lock();
    let expected = (ServerboundMoveVehiclePacket::PACKET_ID, expected.freeze());
    assert!(sent.contains(&expected), "{sent:?}");
}

#[tokio::test]
async fn a_vehicle_that_grows_keeps_its_feet_on_the_ground() {
    let (session, horse) = riding(EntityType::Horse, (8.5, 64.0, 8.5)).await;
    Cx::new(&session, horse.as_ref()).set_dimensions(2.0, 3.0);
    let bounding_box = session.with_mounted_vehicle(|it| it.component().bounding_box).unwrap();
    assert_eq!((bounding_box.size_x(), bounding_box.size_y()), (2.0, 3.0));
    assert!((bounding_box.min_y() - 64.0).abs() < 1e-6);
}

#[tokio::test]
async fn dashes_of_a_nautilus_have_a_cooldown() {
    let (session, nautilus) = riding(EntityType::Nautilus, (8.5, 70.0, 8.5)).await;
    let cooldown = || nautilus.base().get_flag(EntityFlag::HasDashCooldown);
    session.jump_with_vehicle(100);
    session.tick();
    // Out of the water, and it goes where the player looks
    assert_near(nautilus.position().z - 8.5, 0.5);
    assert!(cooldown());
    for _ in 0..39 {
        session.tick();
        assert!(cooldown());
    }
    session.tick();
    assert!(!cooldown());
}

/// The server moves a vehicle that rides something. When that is gone, the player goes on from there.
#[tokio::test]
async fn vehicles_that_ride_something_are_not_steered() {
    use crate::translator::protocol::java::set_passengers::{
        ClientboundSetPassengersPacket, JavaSetPassengersTranslator,
    };

    const MINECART: i32 = 8;
    for is_removed in [false, true] {
        let (session, pig) = riding(EntityType::Pig, (8.5, 64.0, 2.5)).await;
        set_speed(&session, pig.as_ref(), 0.25);
        let minecart = spawn(&session, MINECART, EntityType::Minecart, (8.5, 64.0, 2.5));
        let set_passengers = |passenger_ids: Vec<i32>| {
            JavaSetPassengersTranslator
                .translate(&session, ClientboundSetPassengersPacket { entity_id: MINECART, passenger_ids });
        };
        set_passengers(vec![pig.entity_id()]);
        session.sent_java_packets.lock().clear();
        session.tick();
        assert_eq!(pig.position(), Vec3f::new(8.5, 64.0, 2.5));
        let is_move = |(id, _): &(i32, bytes::Bytes)| *id == ServerboundMoveVehiclePacket::PACKET_ID;
        assert!(!session.sent_java_packets.lock().iter().any(is_move));

        minecart.base().set_position(Vec3f::new(8.5, 64.0, 12.5));
        if is_removed {
            session.remove_entity(&minecart);
        } else {
            set_passengers(Vec::new());
        }
        assert_eq!(pig.position(), Vec3f::new(8.5, 64.0, 12.5));
        session.tick();
        let position = pig.position();
        assert!(position.z > 12.5 && position.z < 13.0, "{position:?}");
        assert!(session.sent_java_packets.lock().iter().any(is_move));
    }
}

/// The server keeps the cooldown, so the client may not show that the player can dash again
#[tokio::test]
async fn a_cooldown_goes_on_after_the_player_got_off() {
    for (kind, counts_while_nobody_rides) in [(EntityType::Camel, true), (EntityType::Nautilus, false)] {
        let (session, vehicle) = riding(kind, (8.5, 70.0, 8.5)).await;
        let has_cooldown = || vehicle.base().get_flag(EntityFlag::HasDashCooldown);
        let ride = || {
            let kind = VehicleKind::from_java_type(vehicle.java_entity_type()).unwrap();
            session.mount_client_vehicle(kind, vehicle.as_ref());
            session.player_entity().base().set_vehicle(Some(vehicle.geyser_id()));
        };
        let get_off = || {
            session.dismount_client_vehicle(vehicle.as_ref());
            session.player_entity().base().set_vehicle(None);
        };
        session.change_vehicle(vehicle.as_ref(), |it| it.start_dash(session.ticks()));
        session.tick();
        assert!(has_cooldown());

        get_off();
        assert!(!has_cooldown());
        session.tick();
        assert!(!has_cooldown());
        ride();
        session.tick();
        assert!(has_cooldown(), "{kind:?}");

        get_off();
        for _ in 0..60 {
            session.tick();
        }
        ride();
        session.tick();
        assert_eq!(has_cooldown(), !counts_while_nobody_rides, "{kind:?}");
    }
}

/// Somebody else dashed with it before
#[tokio::test]
async fn a_dash_counts_before_the_player_gets_on() {
    let (session, _) = riding(EntityType::Pig, (8.5, 64.0, 8.5)).await;
    let camel = spawn(&session, 9, EntityType::Camel, (8.5, 64.0, 8.5));
    session.change_vehicle(camel.as_ref(), |it| it.start_dash(session.ticks()));
    session.player_entity().base().set_vehicle(Some(camel.geyser_id()));
    session.mount_client_vehicle(VehicleKind::Camel, camel.as_ref());
    session.tick();
    assert!(camel.base().get_flag(EntityFlag::HasDashCooldown));
}

#[tokio::test]
async fn a_boost_and_a_moved_vehicle_are_known_when_the_player_gets_on_again() {
    let (session, pig) = riding(EntityType::Pig, (8.5, 64.0, 2.5)).await;
    session.change_vehicle(pig.as_ref(), |it| it.start_boost(20));
    session.dismount_client_vehicle(pig.as_ref());
    session.player_entity().base().set_vehicle(None);
    pig.base().set_passengers(Vec::new());
    JavaEntityPositionSyncTranslator.translate(&session, position_sync(pig.as_ref(), [4.5, 64.0, 4.5]));
    set_speed(&session, pig.as_ref(), 0.4);
    session.mount_client_vehicle(VehicleKind::Pig, pig.as_ref());
    let (speed, center, boost) = session
        .with_mounted_vehicle(|it| {
            (it.component().move_speed, it.component().bounding_box.bottom_center(), it.is_boosting())
        })
        .unwrap();
    assert_eq!((speed, center, boost), (0.4, (4.5, 64.0, 4.5), true));
}

/// Otherwise the animal would be too fast once more for the player who gets on afterwards
#[tokio::test]
async fn a_boost_runs_out_while_somebody_else_rides() {
    use crate::entity::PlayerEntity;
    use crate::translator::protocol::java::set_equipment::JavaSetEquipmentTranslator;
    use geyserite_protocol_java::packets::{
        ClientboundSetEquipmentPacket, EquipmentEntryJava, EquipmentSlotJava, ItemStackJava,
    };
    use uuid::Uuid;

    const OTHER: i32 = 9;
    for (kind, stick) in
        [(EntityType::Pig, "minecraft:carrot_on_a_stick"), (EntityType::Strider, "minecraft:warped_fungus_on_a_stick")]
    {
        for (rider, has_stick, saddled, runs_out) in [
            (EntityType::Player, true, true, true),
            (EntityType::Player, false, true, false),
            (EntityType::Player, true, false, false),
            (EntityType::Zombie, true, true, false),
        ] {
            let (session, animal) = riding(kind, (8.5, 64.0, 8.5)).await;
            session.dismount_client_vehicle(animal.as_ref());
            session.player_entity().base().set_vehicle(None);

            let rider_id = if rider == EntityType::Player {
                let alex = Arc::new(PlayerEntity::new(OTHER as u64, Uuid::from_u128(1), Some("Alex".to_owned()), None));
                alex.base().set_entity_id(OTHER);
                assert!(session.entity_cache().read().cache_entity(alex.clone()));
                alex.geyser_id()
            } else {
                spawn(&session, OTHER, rider, (8.5, 65.0, 8.5)).geyser_id()
            };
            if has_stick {
                let item = ItemStackJava {
                    item_id: session.item_mappings().get_by_identifier(stick).unwrap().java_id,
                    count: 1,
                    data_components: geyserite_protocol_java::data::DataComponents::new(),
                };
                let equipment = vec![EquipmentEntryJava { slot: EquipmentSlotJava::OffHand, item }];
                JavaSetEquipmentTranslator
                    .translate(&session, ClientboundSetEquipmentPacket { entity_id: OTHER, equipment });
            }
            animal.base().set_flag(EntityFlag::Saddled, saddled);
            animal.base().set_passengers(vec![rider_id]);
            session.change_vehicle(animal.as_ref(), |it| it.start_boost(5));
            for _ in 0..5 {
                session.tick();
            }
            let mut is_boosting = true;
            session.change_vehicle(animal.as_ref(), |it| is_boosting = it.is_boosting());
            assert_eq!(!is_boosting, runs_out, "{kind:?} {rider:?} {has_stick} {saddled}");
        }
    }
}

/// The server may tell about the new vehicle before it tells that the player left the old one. Java then forgets the
/// new one as well, as `Entity.stopRiding` doesn't look which one it is.
#[tokio::test]
async fn a_direct_change_to_another_vehicle_leaves_the_old_one() {
    use crate::translator::protocol::java::set_passengers::{
        ClientboundSetPassengersPacket, JavaSetPassengersTranslator,
    };
    use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

    const OLD: i32 = 7;
    const NEW: i32 = 9;
    for (kind, new_one_first) in [
        (EntityType::Camel, true),
        (EntityType::Camel, false),
        (EntityType::Nautilus, true),
        (EntityType::HappyGhast, true),
        (EntityType::HappyGhast, false),
    ] {
        let (session, old) = riding(kind, (8.5, 64.0, 8.5)).await;
        let camera = || session.player_entity().base().get_entity_data(entity_data_id::SEAT_THIRD_PERSON_CAMERA_RADIUS);
        if kind == EntityType::HappyGhast {
            assert_eq!(camera(), Some(EntityDataValue::Float(8.0)));
        } else {
            session.change_vehicle(old.as_ref(), |it| it.start_dash(session.ticks()));
            session.tick();
            assert!(old.base().get_flag(EntityFlag::HasDashCooldown));
        }

        let pig = spawn(&session, NEW, EntityType::Pig, (8.5, 64.0, 8.5));
        let player = session.player_entity().entity_id();
        let mut packets = [(NEW, vec![player]), (OLD, vec![])];
        if !new_one_first {
            packets.reverse();
        }
        for (entity_id, passenger_ids) in packets {
            JavaSetPassengersTranslator
                .translate(&session, ClientboundSetPassengersPacket { entity_id, passenger_ids });
        }
        let vehicle = (!new_one_first).then(|| pig.geyser_id());
        assert_eq!(session.player_entity().vehicle(), vehicle, "{kind:?} {new_one_first}");
        assert_eq!(session.mounted_vehicle_id(), vehicle, "{kind:?} {new_one_first}");
        assert!(!old.base().get_flag(EntityFlag::HasDashCooldown), "{kind:?} {new_one_first}");
        if kind == EntityType::HappyGhast {
            assert_eq!(camera(), Some(EntityDataValue::Float(4.0)), "{new_one_first}");
        }
    }
}

/// Otherwise the server says far away from the center of the world that the vehicle moved wrongly
#[tokio::test]
async fn a_vehicle_is_exactly_where_the_server_put_it() {
    use crate::translator::protocol::java::move_vehicle::{ClientboundMoveVehiclePacket, JavaMoveVehicleTranslator};

    let (session, pig) = riding(EntityType::Pig, (8.5, 64.0, 8.5)).await;
    let feet = || feet(&session);
    let [x, y, z] = FAR;
    JavaMoveVehicleTranslator.translate(&session, ClientboundMoveVehiclePacket { x, y, z, y_rot: 0.0, x_rot: 0.0 });
    let is_exact = |feet: [f64; 3]| (0..3).all(|i| (feet[i] - FAR[i]).abs() < 1e-9);
    assert!(is_exact(feet()), "{:?}", feet());

    // Without the stick the server moves the pig
    session.player_inventory().write().set_item(36, GeyserItemStack::EMPTY);
    session.sync_client_vehicle_position(pig.as_ref(), [0.0; 3]);
    JavaEntityPositionSyncTranslator.translate(&session, position_sync(pig.as_ref(), FAR));
    assert!(is_exact(feet()), "{:?}", feet());

    session.sync_client_vehicle_position(pig.as_ref(), [0.0; 3]);
    let mut packet = ClientboundTeleportEntityPacket {
        id: pig.entity_id(),
        x,
        y,
        z,
        delta_x: 0.0,
        delta_y: 0.0,
        delta_z: 0.0,
        y_rot: 0.0,
        x_rot: 0.0,
        relatives: 0,
        on_ground: true,
    };
    JavaTeleportEntityTranslator.translate(&session, packet.clone());
    assert!(is_exact(feet()), "{:?}", feet());

    // This is less than a step of an `f32` there
    (packet.x, packet.relatives) = (0.02, PositionElement::X.bit() as i32);
    JavaTeleportEntityTranslator.translate(&session, packet);
    let moved = feet()[0] - x;
    assert!((moved - 0.02).abs() < 1e-9, "it moved {moved} blocks");
}

/// Each step would be rounded otherwise, also while the player doesn't ride it yet
#[tokio::test]
async fn a_vehicle_stays_exact_when_the_server_moves_and_turns_it() {
    const STEPS: i16 = 10;
    for is_ridden in [true, false] {
        for is_near in [true, false] {
            let (session, pig) = riding(EntityType::Pig, (8.5, 64.0, 8.5)).await;
            session.player_inventory().write().set_item(36, GeyserItemStack::EMPTY);
            if !is_ridden {
                session.dismount_client_vehicle(pig.as_ref());
            }
            // Only animals close to the player move smoothly
            if is_near {
                session.player_entity().base().set_position(Vec3f::new(FAR[0] as f32, FAR[1] as f32, FAR[2] as f32));
            }
            JavaEntityPositionSyncTranslator.translate(&session, position_sync(pig.as_ref(), FAR));
            let entity_id = pig.entity_id();
            for step in 1..=STEPS {
                let delta = EntityDelta::Move([410, 0, -410]);
                let packet = ClientboundMoveEntityPosPacket { entity_id, delta, on_ground: true };
                JavaMoveEntityPosTranslator.translate(&session, packet);
                let yaw = f32::from(step);
                let packet = ClientboundMoveEntityRotPacket { entity_id, yaw, pitch: 0.0, on_ground: true };
                JavaMoveEntityRotTranslator.translate(&session, packet);
            }
            if !is_ridden {
                session.mount_client_vehicle(VehicleKind::Pig, pig.as_ref());
            }

            let way = f64::from(STEPS) * 410.0 / 4096.0;
            let expected = [FAR[0] + way, FAR[1], FAR[2] - way];
            let feet = feet(&session);
            let is_exact = (0..3).all(|i| (feet[i] - expected[i]).abs() < 1e-6);
            assert!(is_exact, "ridden: {is_ridden}, near: {is_near}, {feet:?} instead of {expected:?}");
        }
    }
}

/// Every vehicle that nobody steers follows the server, and the client hears where it is
#[tokio::test]
async fn only_what_the_player_steers_does_not_follow_the_server() {
    for definition in crate::entity::ENTITY_DEFINITIONS.values() {
        let kind = definition.entity_type;
        if VehicleKind::from_java_type(kind).is_none() {
            continue;
        }
        let position = (900.5, 64.0, 2.5);
        for is_steered in [true, false] {
            let (session, vehicle) = riding(kind, position).await;
            if !is_steered {
                vehicle.base().set_passengers(Vec::new());
            }
            // Nobody steers a happy ghast without a harness
            let is_steered = is_steered && kind != EntityType::HappyGhast;
            assert_eq!(session.should_simulate_vehicle(vehicle.geyser_id()), is_steered, "{kind:?}");
            assert_eq!(Cx::new(&session, vehicle.as_ref()).is_simulated(), is_steered, "{kind:?}");
            let delta = EntityDelta::Move([4096, 0, -2048]);
            let packet = ClientboundMoveEntityPosPacket { entity_id: vehicle.entity_id(), delta, on_ground: true };
            JavaMoveEntityPosTranslator.translate(&session, packet);
            let moved = Vec3f::new(901.5, 64.0, 2.0);
            assert_eq!(vehicle.position() == moved, !is_steered, "{kind:?}");
            let sent = session.take_sent::<MoveEntityDeltaPacket>();
            let expected = (!is_steered).then(|| vehicle.bedrock_position());
            assert_eq!(sent.first().map(|it| (it.x, it.z)), expected.map(|it| (it.x, it.z)), "{kind:?}");
        }
    }
}

#[tokio::test]
async fn a_boat_stays_where_the_server_put_it() {
    use crate::translator::protocol::java::teleport_entity::JavaTeleportEntityTranslator;
    use crate::translator::PacketTranslator;
    use geyserite_protocol_java::packets::clientbound::ClientboundTeleportEntityPacket;

    let (session, boat) = riding(EntityType::OakBoat, (8.5, 64.0, 8.5)).await;
    let packet = ClientboundTeleportEntityPacket {
        id: boat.entity_id(),
        x: 4.5,
        y: 64.0,
        z: 6.5,
        delta_x: 0.0,
        delta_y: 0.0,
        delta_z: 0.0,
        y_rot: 90.0,
        x_rot: 0.0,
        relatives: 0,
        on_ground: true,
    };
    JavaTeleportEntityTranslator.translate(&session, packet);
    session.tick();
    let position = boat.position();
    assert_near(position.x, 4.5);
    assert_near(position.z, 6.5);
}
