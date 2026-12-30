//! What would stay at its old place if a move forgot it, and what a client may not do with the moves

use super::super::choice::LIMIT;
use super::moving::*;
use super::*;

/// The position in a vehicle is what the client says, so it can claim to go back and forth all the time. Every move is
/// at least 25 chunks and all entities for one small packet.
#[tokio::test]
async fn a_client_can_not_move_it_all_the_time() {
    let session = at_the_border().await;
    from_server(&session, &add_entity(100, EntityType::Minecart, BORDER.point([-0.25, 64.0, 8.5])));
    from_server(&session, &ClientboundSetPassengersPacket { entity_id: 100, passenger_ids: vec![1] });
    settle(&session);
    let mut moves = 0;
    let mut chunks_sent = 0;
    for _ in 0..50 {
        // Far away for the client, wherever its 0/0 is
        for x in [LIMIT as f32 + 0.5, -(LIMIT as f32) - 0.5] {
            let before = offset(&session);
            from_client(&session, &input([x, 64.0, 8.5]));
            moves += usize::from(offset(&session) != before);
        }
        session.tick();
        chunks_sent += chunks(&session).len();
    }
    assert!(moves <= 2, "{moves} moves and {chunks_sent} chunks in 50 ticks");
}

/// A chunk with several biomes, and with so many blocks that Java sends them without a palette
fn wild_chunk((x, z): (i32, i32)) -> ClientboundLevelChunkWithLightPacket {
    let mut wild = BytesMut::new();
    wild.put_i16(4096);
    wild.put_i16(0);
    wild.put_u8(15);
    // A server would name those with a block entity
    let is_plain = |state: &i32| {
        crate::level::block::BlockState::from_java_id(*state).block().is_some_and(|it| it.block_entity_type().is_none())
    };
    let states: Vec<_> = (1..).filter(is_plain).take(600).collect();
    let mut blocks = BitStorage::new(15, 4096);
    (0..4096).for_each(|index| blocks.set(index, states[index % 600]));
    blocks.data().iter().for_each(|word| wild.put_i64(*word));
    // Two bits for each of the four biomes
    wild.put_u8(2);
    write_varint(&mut wild, 4);
    (0..4).for_each(|biome| write_varint(&mut wild, biome));
    let mut biomes = BitStorage::new(2, 4096);
    (0..4096).for_each(|index| biomes.set(index, index as i32 % 4));
    biomes.data().iter().for_each(|word| wild.put_i64(*word));
    let mut packet = chunk((x, z), false);
    // A section with one block and one biome has 8 bytes
    packet.chunk_data.splice(8 * 8..packet.chunk_data.len() - 15 * 8, wild);
    packet
}

#[tokio::test]
async fn biomes_and_sections_with_many_blocks_come_again() {
    let session = at_the_border().await;
    from_server(&session, &wild_chunk(BORDER.chunk((1, 0))));
    settle(&session);
    from_client(&session, &input(OLD));
    let got = chunks(&session).remove(&(1, 0)).unwrap();

    let fresh = new_session(Client::AsUsual).await;
    join(&fresh, Shift::NONE);
    chunks(&fresh);
    from_server(&fresh, &wild_chunk((1, 0)));
    assert_same_chunk(&got, &chunks(&fresh)[&(1, 0)]);
}

/// Somebody breaks a block while they go over the border.
#[tokio::test]
async fn a_block_that_is_being_broken_moves_along() {
    let session = at_the_border().await;
    let ground = BORDER.block((1, 63, 8));
    let with = |at: [f32; 3], action, block_position| PlayerAuthInputPacket {
        input_data: [PlayerAuthInputData::VerticalCollision, PlayerAuthInputData::PerformBlockActions].into(),
        player_actions: vec![PlayerBlockActionData { action, block_position, face: 1 }],
        ..input(at)
    };
    from_client(&session, &with([OLD[0] - 0.5, OLD[1], OLD[2]], PlayerActionType::StartBreak, ground));
    assert_eq!(session.block_break_handler().current_block_pos(), Some(ground));
    from_client(&session, &input(OLD));
    assert_eq!(session.block_break_handler().current_block_pos(), Some((1, 63, 8)));
    take_java::<ServerboundPlayerActionPacket>(&session);

    from_client(&session, &with(NEW, PlayerActionType::AbortBreak, (1, 63, 8)));
    let sent = take_java::<ServerboundPlayerActionPacket>(&session);
    assert_eq!(sent.iter().map(|it| (it.x, it.y, it.z)).collect::<Vec<_>>(), [ground]);
}

/// The client stops in a teleport.
#[tokio::test]
async fn nobody_stops_because_of_a_move() {
    let session = at_the_border().await;
    from_client(&session, &PlayerAuthInputPacket { delta: (0.25, -0.0784, 0.0), ..input(OLD) });
    assert_eq!(offset(&session), BORDER);
    let own = session.player_entity().geyser_id();
    let motion = session.take_sent::<SetEntityMotionPacket>();
    assert!(motion.iter().any(|it| it.runtime_entity_id == own), "{motion:?}");
}

/// Everything that is known by its block
#[tokio::test]
async fn what_is_known_by_its_block_moves_along() {
    let session = at_the_border().await;
    let old = BORDER.block((2, 65, 8));
    let new = (2, 65, 8);
    session.item_frame_cache().write().insert(old, 7);
    session.block_break_handler().set_last_mined_position(Some(old));
    session.block_break_handler().add_restored(old);
    {
        use crate::level::physics::Direction;
        use crate::session::cache::piston_cache::PistonState;
        let mut pistons = session.piston_cache().write();
        pistons.set_piston(old, PistonState::new(old, Direction::Up, false, true));
        pistons.add_moving_block(old, old);
    }
    from_client(&session, &input(OLD));
    assert_eq!(offset(&session), BORDER);

    assert_eq!(session.item_frame_cache().read().get(&new), Some(&7));
    assert_eq!(session.block_break_handler().last_mined_position(), Some(new));
    assert!(session.block_break_handler().is_restored(&new));
    let pistons = session.piston_cache().read();
    assert_eq!(pistons.get_piston(&new).map(|it| it.position), Some(new));
    assert_eq!(pistons.get_moving_block_piston(&new), Some(&new));
}

#[tokio::test]
async fn a_dragon_moves_along() {
    let session = at_the_border().await;
    from_server(&session, &add_entity(100, EntityType::EnderDragon, BORDER.point([20.5, 80.0, 2.5])));
    settle(&session);
    let ids = || -> Vec<_> {
        let cache = session.entity_cache().read();
        (100..=108).map(|id| cache.get_entity_by_java_id(id).unwrap().geyser_id()).collect()
    };
    let before = ids();
    from_client(&session, &input(OLD));
    assert_eq!(offset(&session), BORDER);
    assert_eq!(ids(), before);
    let id = before[0];
    let all: Vec<_> = session.take_sent::<AddEntityPacket>();
    assert!(all.iter().any(|it| it.runtime_entity_id == id && it.position.0 == 20.5), "{all:?}");
    // Each of its parts comes again, and only once
    assert_eq!(all.len(), session.entity_cache().read().all_entities().len());

    // They go on with it, and also go away with it
    session.take_sent::<RemoveEntityPacket>();
    let dragon = session.entity_cache().read().get_entity_by_java_id(100).unwrap();
    dragon.base().set_position(Vec3f::new(24.5, 80.0, 2.5));
    session.tick();
    let part = session.entity_cache().read().get_entity_by_java_id(101).unwrap();
    assert!((part.position().x - 24.5).abs() < 10.0 && part.base().is_valid());
    from_server(&session, &ClientboundRemoveEntitiesPacket { entity_ids: vec![100] });
    let mut gone: Vec<_> =
        session.take_sent::<RemoveEntityPacket>().iter().map(|it| it.unique_entity_id as u64).collect();
    gone.sort();
    assert_eq!(gone, before);
    assert!(session.entity_cache().read().all_entities().is_empty());
}
