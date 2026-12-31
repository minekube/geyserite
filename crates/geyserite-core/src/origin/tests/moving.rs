//! The 0/0 of the client moves, and everything goes on as before

use super::super::choice::LIMIT;
use super::*;

/// The chunk around the end of what the client may see
pub(super) const BORDER: Shift = Shift::of_chunks(LIMIT as i32 / 16, 0);
/// Where the player is right after they crossed it
pub(super) const OLD: [f32; 3] = [LIMIT as f32 + 0.5, 64.0, 8.5];
/// The same place as the client has it then
pub(super) const NEW: [f32; 3] = [0.5, 64.0, 8.5];

/// A player who stands one step before the end, in a world that is there already. The 0/0 is the real one.
pub(super) async fn at_the_border() -> Arc<GeyserSession> {
    let session = new_session(Client::NearOrigin).await;
    join(&session, Shift::NONE);
    // Nobody waits here until they have walked so far
    session.player_entity().set_position(&session, Vec3f::new(OLD[0] - 0.75, OLD[1], OLD[2]));
    session.player_entity().base().set_on_ground(true);
    send_chunks_around(&session, BORDER);
    settle(&session);
    session
}

pub(super) fn settle(session: &Arc<GeyserSession>) {
    for _ in 0..12 {
        session.tick();
    }
    answer(session);
    session.sent_packets.lock().clear();
    session.sent_java_packets.lock().clear();
}

pub(super) fn offset(session: &GeyserSession) -> Shift {
    session.origin().unwrap().offset()
}

/// Where the server has the player, in all packets since the last call
pub(super) fn walked(session: &GeyserSession) -> Vec<[f64; 3]> {
    let positions = take_java::<ServerboundMovePlayerPosPacket>(session).into_iter().map(|it| [it.x, it.y, it.z]);
    let with_rotation =
        take_java::<ServerboundMovePlayerPosRotPacket>(session).into_iter().map(|it| [it.x, it.y, it.z]);
    positions.chain(with_rotation).collect()
}

/// Where the client is told to go
pub(super) fn teleports(session: &GeyserSession) -> Vec<[f32; 3]> {
    let own = session.player_entity().geyser_id();
    let packets = session.take_sent::<MovePlayerPacket>().into_iter().filter(|it| it.runtime_entity_id == own);
    packets.map(|it| [it.position.x, it.position.y - crate::entity::player::PLAYER_OFFSET, it.position.z]).collect()
}

pub(super) fn chunks(session: &GeyserSession) -> BTreeMap<(i32, i32), LevelChunkPacket> {
    session.take_sent::<LevelChunkPacket>().into_iter().map(|it| ((it.chunk_x, it.chunk_z), it)).collect()
}

#[track_caller]
pub(super) fn assert_same_chunk(got: &LevelChunkPacket, expected: &LevelChunkPacket) {
    assert_same_bytes(&format!("chunk {} {}", got.chunk_x, got.chunk_z), &got.data, &expected.data);
    let [got, expected] = [got, expected].map(|it| LevelChunkPacket { data: Vec::new(), ..it.clone() });
    assert_eq!(got, expected);
}

/// The server tells some places before the player has one.
#[tokio::test]
async fn whoever_joins_far_away_is_near_the_origin_at_once() {
    use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

    let session = new_session(Client::NearOrigin).await;
    let block = |(x, y, z)| {
        let (x, y, z) = FAR.block((x, y, z));
        BlockPos::new(x, y, z)
    };
    from_server(&session, &login(Some(block((20, 70, -30)))));
    let global_pos = GlobalPos { dimension: "minecraft:overworld".to_owned(), position: block((1, 64, 2)) };
    from_server(&session, &ClientboundSetDefaultSpawnPositionPacket { global_pos, yaw: 0.0, pitch: 0.0 });
    session.set_spawned(false);
    from_server(&session, &teleport_to(FAR.point([8.5, 64.0, 8.5]), &[]));
    assert_eq!(offset(&session), FAR);
    assert_eq!(teleports(&session).last(), Some(&[8.5, 64.0, 8.5]));

    let spawn = session.take_sent::<SetSpawnPositionPacket>().pop().unwrap();
    assert_eq!((spawn.block_position_x, spawn.block_position_y, spawn.block_position_z), (1, 64, 2));
    let mut metadata = session.take_sent::<SetEntityDataPacket>().into_iter().flat_map(|it| it.metadata.entries);
    let died_at = metadata.rfind(|(id, _)| *id == entity_data_id::PLAYER_LAST_DEATH_POS).unwrap().1;
    assert_eq!(died_at, EntityDataValue::Vector3i(20, 70, -30));
    let ground = session.take_sent::<NetworkChunkPublisherUpdatePacket>().pop().unwrap();
    assert_eq!((ground.position.x, ground.position.z), (8, 8));
}

#[tokio::test]
async fn whoever_walks_too_far_gets_the_world_again() {
    let session = at_the_border().await;
    from_client(&session, &input([OLD[0] - 0.5, OLD[1], OLD[2]]));
    assert_eq!((offset(&session), walked(&session).len()), (Shift::NONE, 1), "the last step before it");

    from_client(&session, &input(OLD));
    assert_eq!(offset(&session), BORDER);
    assert_eq!(walked(&session), [OLD.map(f64::from)], "the server doesn't notice");
    assert_eq!(teleports(&session), [NEW]);
    let ground = session.take_sent::<NetworkChunkPublisherUpdatePacket>();
    assert_eq!((ground[0].position.x, ground[0].position.z), (0, 8));

    // The nearest ones come at once, before the client falls. All are as a client gets them who joins there.
    let mut got = chunks(&session);
    assert_eq!(got.len(), FIRST_CHUNKS);
    assert!((-2..=2).all(|x| (-2..=2).all(|z| got.contains_key(&(x, z)))), "{:?}", got.keys());
    for _ in 0..4 {
        session.tick();
    }
    got.append(&mut chunks(&session));
    let fresh = new_session(Client::AsUsual).await;
    join(&fresh, Shift::NONE);
    let expected = chunks(&fresh);
    assert_eq!(got.keys().collect::<Vec<_>>(), expected.keys().collect::<Vec<_>>());
    got.iter().for_each(|(position, chunk)| assert_same_chunk(chunk, &expected[position]));
}

#[tokio::test]
async fn blocks_that_changed_come_again_too() {
    let session = at_the_border().await;
    let furnished = chunk((0, 0), true);
    from_server(&session, &chunk(BORDER.chunk((0, 0)), false));
    let place = |x: u8| {
        let (x, y, z) = BORDER.block((x.into(), 64, 5));
        BlockPos::new(x, y, z)
    };
    for (x, block, _) in FURNITURE {
        from_server(
            &session,
            &ClientboundBlockUpdatePacket { entry: BlockChangeEntry { position: place(x), block: state(block) } },
        );
    }
    for block_entity in &furnished.block_entities {
        let packet = ClientboundBlockEntityDataPacket {
            position: place(block_entity.x),
            block_entity_type: block_entity.block_entity_type.unwrap() as i32,
            nbt: block_entity.nbt.clone(),
        };
        from_server(&session, &packet);
    }
    from_client(&session, &input(OLD));
    let got = chunks(&session).remove(&(0, 0)).unwrap();
    let fresh = new_session(Client::AsUsual).await;
    join(&fresh, Shift::NONE);
    assert_same_chunk(&got, &chunks(&fresh)[&(0, 0)]);

    // One that is gone doesn't come back
    let gone = BlockChangeEntry { position: { BlockPos::new(place(3).x, 64, 5) }, block: 0 };
    from_server(&session, &ClientboundBlockUpdatePacket { entry: gone });
    let blocks = session.chunk_cache().read().chunk((0, 0)).unwrap();
    let min_y = session.chunk_cache().read().chunk_min_y();
    let again = session.origin().unwrap().state.lock().world.chunk((0, 0), &blocks, min_y, min_y..min_y + 24);
    let left: Vec<_> = again.block_entities.iter().map(|it| it.x).collect();
    assert_eq!(left, [6, 9]);
}

/// A client on a slow line still sends where it was before for a while.
#[tokio::test]
async fn inputs_that_were_on_their_way_do_no_harm() {
    let session = at_the_border().await;
    from_client(&session, &input(OLD));
    settle(&session);

    // It walked on, and used a block there
    for step in 1..RESEND_AFTER {
        from_client(&session, &input([OLD[0] + step as f32 * 0.25, OLD[1], OLD[2]]));
    }
    let pick = |x| ServerboundPickItemFromBlockPacket { x, y: 63, z: 8, include_data: false };
    let click = |x| BlockPickRequestPacket {
        block_position: Vector3i { x, y: 63, z: 8 },
        add_user_data: false,
        hotbar_slot: 0,
    };
    from_client(&session, &click(LIMIT as i32 + 2));
    let picked = |session: &GeyserSession| {
        let packets = take_java::<ServerboundPickItemFromBlockPacket>(session);
        packets.iter().map(|it| (it.x, it.y, it.z)).collect::<Vec<_>>()
    };
    let expected = [(LIMIT as i32 + 2, pick(0).y, pick(0).z)];
    assert_eq!(picked(&session), expected);
    assert!(walked(&session).iter().all(|at| *at == OLD.map(f64::from)), "the server would have to take them back");
    assert_eq!(teleports(&session), [[0.0; 3]; 0], "nothing is lost yet");
    from_client(&session, &input(OLD));
    assert_eq!(teleports(&session), [NEW], "the client may have missed it");
    assert_eq!(walked(&session), [OLD.map(f64::from)]);

    // Now it knows
    from_client(&session, &input([NEW[0] + 0.25, NEW[1], NEW[2]]));
    assert_eq!(walked(&session), [[LIMIT + 0.75, 64.0, 8.5]]);
    from_client(&session, &click(2));
    assert_eq!(picked(&session), expected);
    assert_eq!(teleports(&session), [[0.0; 3]; 0]);
    assert_eq!(offset(&session), BORDER);
}

/// The 0/0 can move while the client has not even answered to the last teleport.
#[tokio::test]
async fn teleports_are_accepted_where_they_were() {
    let session = new_session(Client::NearOrigin).await;
    join(&session, Shift::NONE);
    settle(&session);
    let places = [[1_000_008.5, 64.0, -2_000_007.5], [-3_000_000.5, 70.0, 5.25], [3.5, 64.0, 3.5], [40.5, 64.0, 3.5]];
    let mut offsets = Vec::new();
    let mut last = [8.5; 2];
    for (index, place) in places.into_iter().enumerate() {
        if index == 2 {
            confirm(&session);
        }
        from_server(&session, &teleport_to(place, &[]));
        offsets.push(offset(&session));
        let [_, y, _] = place.map(|it| it as f32);
        let [x, _, z] = offset(&session).inverse().point(place);
        assert_eq!(teleports(&session), [[x as f32, y, z as f32]]);
        assert!(!choice::is_too_far([x, z]));
        assert!(index == 3 || choice::distance([x, z], last) >= choice::SEPARATION, "{index}: {x} {z}");
        last = [x, z];
    }
    assert_eq!(offsets[2..], [Shift::NONE; 2], "at home everything is as without the option");
    assert_ne!(offsets[0], offsets[1]);
    answer(&session);
    let accepted = take_java::<ServerboundAcceptTeleportationPacket>(&session);
    assert_eq!(accepted.iter().map(|it| [it.x, it.y, it.z]).collect::<Vec<_>>(), places);
}

#[tokio::test]
async fn entities_go_along() {
    let session = at_the_border().await;
    let point = |x: i32| BORDER.point([f64::from(x) + 0.5, 65.0, 2.5]);
    let kinds =
        [EntityType::Zombie, EntityType::Arrow, EntityType::Item, EntityType::Minecart, EntityType::TextDisplay];
    for (id, kind) in (100..).zip(kinds) {
        from_server(&session, &add_entity(id, kind, point(id - 100)));
    }
    from_server(&session, &add_entity(110, EntityType::Painting, point(5)));
    from_server(&session, &ClientboundSetEntityDataPacket { entity_id: 110, metadata: painting() });
    from_server(&session, &ClientboundSetEntityDataPacket { entity_id: 102, metadata: item() });
    from_server(&session, &add_entity(111, EntityType::EndCrystal, point(6)));
    let (x, y, z) = BORDER.block((1, 90, 1));
    let beam = EntityMetadataValue::OptionalBlockPos(Some(BlockPos::new(x, y, z)));
    from_server(
        &session,
        &ClientboundSetEntityDataPacket { entity_id: 111, metadata: vec![EntityMetadataEntry { id: 8, value: beam }] },
    );
    settle(&session);
    from_client(&session, &input(OLD));

    let mut seen = BTreeMap::new();
    let mut see = |id: u64, at: [f32; 3]| _ = seen.insert(id, at);
    for it in session.take_sent::<AddEntityPacket>() {
        see(it.runtime_entity_id, it.position.into());
    }
    for it in session.take_sent::<AddItemEntityPacket>() {
        see(it.runtime_entity_id, it.position.into());
    }
    // They would glide there, and get stuck on the way
    assert_eq!(session.take_sent::<MoveEntityAbsolutePacket>().len(), 0);
    assert_eq!(session.take_sent::<MoveEntityDeltaPacket>().len(), 0);
    let paintings = session.take_sent::<AddPaintingPacket>();
    assert_eq!(paintings.len(), 1);
    assert!(paintings[0].position.x < 10.0, "{:?}", paintings[0]);
    let id = |java_id| session.entity_cache().read().get_entity_by_java_id(java_id).unwrap().geyser_id();
    for java_id in [100, 101, 102, 103, 104, 111] {
        let at = seen.get(&id(java_id)).unwrap_or_else(|| panic!("{java_id} is gone"));
        let x = if java_id == 111 { 6.5 } else { (java_id - 100) as f32 + 0.5 };
        assert!((at[0] - x).abs() < 0.1 && (at[2] - 2.5).abs() < 0.1, "{java_id}: {at:?}");
    }
    let beam = session.take_sent::<SetEntityDataPacket>().into_iter().rfind(|it| it.runtime_entity_id == id(111));
    let beam = beam.unwrap().metadata.entries[&entity_data_id::BLOCK_TARGET_POS].clone();
    assert_eq!(beam, EntityDataValue::Vector3i(1, 90, 1));

    // What the server tells afterwards fits
    from_server(
        &session,
        &ClientboundMoveEntityPosPacket { entity_id: 100, delta: EntityDelta::Move([4096, 0, 0]), on_ground: true },
    );
    settle(&session);
    let zombie = session.entity_cache().read().get_entity_by_java_id(100).unwrap();
    assert_eq!(zombie.base().position(), Vec3f::new(1.5, 65.0, 2.5));
}

#[tokio::test]
async fn an_open_chest_stays_open() {
    let session = at_the_border().await;
    let title = "\"Chest\"".to_owned();
    from_server(&session, &ClientboundOpenScreenPacket { container_id: 1, container_type: 2, title });
    assert!(session.open_inventory().is_some());
    from_client(&session, &input(OLD));
    assert_eq!(offset(&session), Shift::NONE, "the client would close it");

    session.set_current_inventory(None);
    from_client(&session, &input(OLD));
    assert_eq!(offset(&session), BORDER);
}

/// The vehicle would glide to the new place and get stuck on the way, with the player on it. So the client gets it again,
/// and the player is on it at once.
#[tokio::test]
async fn nobody_loses_the_vehicle() {
    let session = at_the_border().await;
    from_server(&session, &add_entity(100, EntityType::OakBoat, BORDER.point([-0.25, 64.0, 8.5])));
    from_server(&session, &ClientboundSetPassengersPacket { entity_id: 100, passenger_ids: vec![1] });
    settle(&session);
    let boat = session.entity_cache().read().get_entity_by_java_id(100).unwrap();
    let steer = |x: f32| {
        let mut input = input([x, 64.0, 8.5]);
        input.position.1 = 64.0 + boat.bedrock_offset();
        input.input_data.insert(PlayerAuthInputData::InClientPredictedInVehicle);
        input.predicted_vehicle = boat.geyser_id() as i64;
        input
    };
    from_client(&session, &steer(OLD[0]));
    assert_eq!(offset(&session), BORDER);
    let moved = take_java::<ServerboundMoveVehiclePacket>(&session);
    assert_eq!((moved.len(), moved[0].x, moved[0].z), (1, LIMIT + 0.5, 8.5));
    assert_eq!(teleports(&session).len(), 1);
    let to: Vec<_> = session.take_sent::<AddEntityPacket>();
    assert_eq!((to.len(), to[0].runtime_entity_id, to[0].position.0), (1, boat.geyser_id(), 0.5));
    let links: Vec<_> =
        session.take_sent::<SetEntityLinkPacket>().into_iter().map(|it| it.entity_link.link_type).collect();
    assert_eq!(links, [EntityLinkType::Remove, EntityLinkType::Rider]);
    assert_eq!(session.take_sent::<MoveEntityAbsolutePacket>().len(), 0);

    from_client(&session, &steer(OLD[0] + 0.25));
    from_client(&session, &steer(NEW[0] + 0.25));
    let moved = take_java::<ServerboundMoveVehiclePacket>(&session);
    assert_eq!(moved.last().unwrap().x, LIMIT + 0.75);
    assert!(moved.iter().all(|it| (LIMIT + 0.5..=LIMIT + 0.75).contains(&it.x)), "{moved:?}");
    assert!(session.player_entity().is_in_vehicle());
}

/// What isn't bound to a chunk or an entity
#[tokio::test]
async fn the_rest_of_the_world_comes_again() {
    let session = at_the_border().await;
    let (x, y, z) = BORDER.block((100, 65, -100));
    let global_pos = GlobalPos { dimension: "minecraft:overworld".to_owned(), position: BlockPos::new(x, y, z) };
    from_server(&session, &ClientboundSetDefaultSpawnPositionPacket { global_pos, yaw: 0.0, pitch: 0.0 });
    let lodestone = session.lodestone_cache().write().store(x, 70, z, "minecraft:overworld");
    from_client(&session, &PositionTrackingDBClientRequestPacket::new(lodestone));
    from_server(
        &session,
        &ClientboundTrackedWaypointPacket {
            operation: WaypointOperation::Track,
            uuid: Some(Uuid::from_u128(5)),
            id: None,
            icon: WaypointIcon { style: "minecraft:default".to_owned(), color: None },
            data: WaypointData::Vec3i { x, y, z },
        },
    );
    settle(&session);
    from_client(&session, &input(OLD));

    let spawn = session.take_sent::<SetSpawnPositionPacket>().pop().unwrap();
    assert_eq!((spawn.block_position_x, spawn.block_position_y, spawn.block_position_z), (100, 65, -100));
    let compass = session.take_sent::<PositionTrackingDBServerBroadcastPacket>().pop().unwrap();
    let tag: nbtx::Value = nbtx::from_net_bytes(&mut compass.tag.as_slice()).unwrap();
    let nbtx::Value::Compound(tag) = tag else { panic!("{tag:?}") };
    assert_eq!(tag["pos"], nbtx::Value::List([100, 70, -100].map(nbtx::Value::Int).to_vec()));
    session.tick();
    let waypoints = session.take_sent::<LocatorBarPacket>();
    assert!(format!("{waypoints:?}").contains("(100.0, 65.0, -100.0)"), "{waypoints:?}");
}

/// In another world nothing of the last one may come.
#[tokio::test]
async fn another_world_starts_empty() {
    let session = at_the_border().await;
    from_client(&session, &input(OLD));
    assert!(!session.origin().unwrap().state.lock().waiting.is_empty());
    let info = PlayerSpawnInfo { dimension: 1, ..spawn_info("minecraft:the_nether", None) };
    from_server(
        &session,
        &ClientboundRespawnPacket { spawn_info: info, keep_metadata: true, keep_attribute_modifiers: true },
    );
    session.sent_packets.lock().clear();
    for _ in 0..5 {
        session.tick();
    }
    let position = BORDER.point([8.5, 64.0, 8.5]);
    from_server(&session, &teleport_to(position, &[]));
    session.tick();
    // The switch itself sends empty ones, but none of these has the floor of the world before
    let longest = chunks(&session).values().map(|it| it.sub_chunk_count).max();
    assert!(longest.is_none_or(|sections| sections == 0), "{longest:?}");
    let [x, _, z] = offset(&session).inverse().point(position);
    assert!(!choice::is_too_far([x, z]));
}

#[tokio::test]
async fn players_read_the_real_coordinates() {
    let session = new_session(Client::NearOrigin).await;
    let shown = |session: &GeyserSession| {
        let rules = session.take_sent::<GameRulesChangedPacket>().into_iter().flat_map(|it| it.game_rules);
        rules.filter(|it| it.name == "showcoordinates").map(|it| it.value).next_back()
    };
    let text = |session: &GeyserSession| {
        session.take_sent::<SetTitlePacket>().into_iter().map(|it| it.text).collect::<Vec<_>>()
    };
    join(&session, Shift::NONE);
    session.set_reduced_debug_info(false);
    session.update_show_coordinates();
    assert_eq!(shown(&session), Some(GameRuleValue::Bool(true)));
    session.tick();
    assert_eq!(text(&session), [""; 0], "the display of the client is right");

    from_server(&session, &teleport_to(FAR.point([8.5, 64.0, 8.5]), &[]));
    assert_eq!(shown(&session), Some(GameRuleValue::Bool(false)));
    for _ in 0..REPEAT_TICKS {
        session.tick();
    }
    assert_eq!(text(&session), ["1000008, 64, -1999992"]);

    // Somebody else has something to say
    let message = ClientboundSetActionBarTextPacket { text: "\"Welcome\"".to_owned() };
    from_server(&session, &message);
    for _ in 0..59 {
        session.tick();
    }
    assert_eq!(text(&session), ["§rWelcome"]);
    session.tick();
    session.tick();
    assert_eq!(text(&session), ["1000008, 64, -1999992"]);

    // With reduced debug info nobody may see them
    session.set_reduced_debug_info(true);
    session.update_show_coordinates();
    for _ in 0..REPEAT_TICKS {
        session.tick();
    }
    assert_eq!(text(&session), [""; 0]);
}

/// So many ticks the text of the coordinates stays before it is sent again
const REPEAT_TICKS: u32 = 20;
