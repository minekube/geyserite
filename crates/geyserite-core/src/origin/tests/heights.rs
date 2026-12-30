//! A world that is taller than what the client can show, with players who go up and down in it

use geyserite_protocol_java::data::chunk::DataPalette;

use super::moving::{chunks, offset, settle, teleports, walked};
use super::*;
use crate::entity::session_player::PendingBedInteraction;
use crate::level::chunk::PackedChunk;

/// From -64 to 1968, of which the client shows 576 blocks at once
const TALL: Size = (-64, 2032);
const SECTIONS: usize = 127;
const SHOWN: usize = 36;
/// As fast as somebody falls who fell for long, in blocks per tick
const FALL: f64 = 3.92;

/// Whether this section has a chest, a sign and a skull on its floor. Only some chunks have them, as clients that never
/// read anything soon have so much to read that no more chunks come.
fn is_furnished((x, z): (i32, i32), number: usize) -> bool {
    number % 5 == 0 && (x % 8, z % 8) == (0, 0)
}

/// A section that no other one of the chunk looks like
fn section(chunk_position: (i32, i32), number: usize) -> Vec<u8> {
    if is_furnished(chunk_position, number) {
        let furnished = chunk((0, 0), true).chunk_data;
        return furnished[8 * 8..furnished.len() - 15 * 8].to_vec();
    }
    let mut section = BytesMut::new();
    section.put_i16(4096);
    section.put_i16(0);
    section.put_u8(0);
    write_varint(&mut section, state("minecraft:white_wool") + number as i32 % 16);
    section.put_slice(&[0, 1]);
    section.to_vec()
}

/// A chunk with these sections of the world, in a world that starts with them
fn part((x, z): (i32, i32), sections: std::ops::Range<usize>) -> ClientboundLevelChunkWithLightPacket {
    let furniture = chunk((0, 0), true).block_entities;
    let with_furniture = sections.clone().enumerate().filter(|(_, number)| is_furnished((x, z), *number));
    let block_entities = with_furniture.flat_map(|(index, _)| {
        let y = (index as i16 - 4) * 16;
        furniture.iter().map(move |it| BlockEntityInfo { y, ..it.clone() })
    });
    ClientboundLevelChunkWithLightPacket {
        block_entities: block_entities.collect(),
        chunk_data: sections.flat_map(|number| section((x, z), number)).collect(),
        ..chunk((x, z), false)
    }
}

fn send_tall_chunks(session: &Arc<GeyserSession>) {
    for position in (-4..=4).flat_map(|x| (-4..=4).map(move |z| (x, z))) {
        from_server(session, &part(position, 0..SECTIONS));
    }
}

/// A player in the tall world at this height, with everything around them
async fn at_height(client: Client, y: f64) -> Arc<GeyserSession> {
    let session = new_session_in(client, TALL).await;
    from_server(&session, &login(None));
    session.set_spawned(false);
    from_server(&session, &teleport_to([8.5, y, 8.5], &[]));
    confirm(&session);
    send_tall_chunks(&session);
    settle(&session);
    session
}

/// The same player goes up to this height, where the client still sees the ground.
async fn below_the_end(y: f64) -> Arc<GeyserSession> {
    let session = at_height(Client::Tall, 100.0).await;
    session.player_entity().set_position(&session, Vec3f::new(8.5, y as f32, 8.5));
    assert_eq!(offset(&session), Shift::NONE);
    session
}

/// Where the client has something
fn seen(session: &GeyserSession, real: [f64; 3]) -> [f32; 3] {
    session.origin().unwrap().to_client().point(real).map(|it| it as f32)
}

fn sections(session: &GeyserSession) -> i32 {
    offset(session).sections()
}

fn block_update(at: (i32, i32, i32), block: &str) -> ClientboundBlockUpdatePacket {
    let position = BlockPos::new(at.0, at.1, at.2);
    ClientboundBlockUpdatePacket { entry: BlockChangeEntry { position, block: state(block) } }
}

/// The chunks have to be the same as for a client that joins a world which only has these heights.
async fn assert_shows(session: &Arc<GeyserSession>, got: &BTreeMap<(i32, i32), LevelChunkPacket>) {
    let fresh = new_session_in(Client::AsUsual, (-64, SHOWN as i32 * 16)).await;
    from_server(&fresh, &login(None));
    chunks(&fresh);
    let first = sections(session) as usize;
    let by = session.origin().unwrap().to_client();
    let all: Vec<_> = (-4..=4).flat_map(|x| (-4..=4).map(move |z| by.chunk((x, z)))).collect();
    all.iter().for_each(|position| from_server(&fresh, &part(*position, first..first + SHOWN)));
    let expected = chunks(&fresh);
    assert_eq!(got.keys().collect::<Vec<_>>(), expected.keys().collect::<Vec<_>>());
    got.iter().for_each(|(position, chunk)| moving::assert_same_chunk(chunk, &expected[position]));
}

#[tokio::test]
async fn whoever_joins_high_up_sees_the_world_there() {
    for client in [Client::Tall, Client::NearOriginAndTall] {
        let session = new_session_in(client, TALL).await;
        from_server(&session, &login(None));
        session.set_spawned(false);
        from_server(&session, &teleport_to([8.5, 1930.0, 8.5], &[]));
        assert_eq!(sections(&session), 91, "the highest block is the last one it sees");
        assert_eq!(teleports(&session).last(), Some(&seen(&session, [8.5, 1930.0, 8.5])));
        confirm(&session);
        chunks(&session);
        send_tall_chunks(&session);
        assert_shows(&session, &chunks(&session)).await;
        let (x, _, z) = session.origin().unwrap().to_client().block((3, 0, 0));
        let block = |y| session.get_block_at(x, y, z);
        assert_eq!(block(1930 - 91 * 16), state("minecraft:white_wool") + 124 % 16);
    }
}

#[tokio::test]
async fn whoever_climbs_sees_other_heights() {
    for client in [Client::Tall, Client::NearOriginAndTall] {
        let session = at_height(client, 100.0).await;
        assert_eq!(offset(&session), Shift::NONE, "everything is as without the option");
        session.player_entity().set_position(&session, Vec3f::new(8.5, 447.0, 8.5));
        from_client(&session, &input([8.5, 447.9, 8.5]));
        assert_eq!(offset(&session), Shift::NONE);
        walked(&session);

        // The eyes are where the packets say, so not every height can be there
        let height = |session: &GeyserSession| {
            let walked = walked(session);
            assert_eq!((walked.len(), walked[0][0], walked[0][2]), (1, 8.5, 8.5));
            (walked[0][1] * 100.0).round() / 100.0
        };
        from_client(&session, &input([8.5, 448.5, 8.5]));
        assert_eq!(sections(&session), 14);
        assert_eq!(height(&session), 448.5, "the server doesn't notice");
        let new = seen(&session, [8.5, 448.5, 8.5]);
        let to = session.take_sent::<MovePlayerPacket>();
        assert!(to.iter().all(|it| [it.rotation.x, it.rotation.y] == [0.0, 90.0]), "they look elsewhere: {to:?}");
        let feet = |it: &MovePlayerPacket| it.position.y - crate::entity::player::PLAYER_OFFSET;
        let to: Vec<_> = to.iter().map(|it| [it.position.x, feet(it), it.position.z]).collect();
        assert!(to.len() == 1 && (to[0][1] - 224.5).abs() < 0.001, "{to:?}, but the middle of the window is 224");
        assert_eq!([to[0][0], to[0][2]], [new[0], new[2]]);
        assert!(choice::distance([8.5, 8.5], [new[0], new[2]].map(f64::from)) >= choice::SEPARATION);

        let mut got = chunks(&session);
        assert_eq!(got.len(), FIRST_CHUNKS);
        for _ in 0..4 {
            session.tick();
        }
        got.append(&mut chunks(&session));
        assert_shows(&session, &got).await;

        // What the client does there is at the right height for the server
        from_client(&session, &input([new[0], new[1] + 0.5, new[2]]));
        assert_eq!(height(&session), 449.0);
    }
}

/// Changes where the client sees nothing, and then it gets there.
#[tokio::test]
async fn changes_out_of_sight_are_there_later() {
    let session = at_height(Client::Tall, 100.0).await;
    // In sections without furniture, high above what the client has
    let (stone, sign) = ((1, 1001, 1), (2, 1001, 1));
    let entry = |at: (i32, i32, i32), block: &str| BlockChangeEntry {
        position: BlockPos::new(at.0, at.1, at.2),
        block: state(block),
    };
    let text = nbtx::Value::Compound([("is_waxed".to_owned(), nbtx::Value::Byte(1))].into());
    let send_all = |session: &Arc<GeyserSession>, by: Shift| {
        let block = |at| by.block(at);
        let (section_x, section_y, section_z) = by.section((0, 1000 >> 4, 0));
        from_server(session, &block_update(block(stone), "minecraft:stone"));
        from_server(
            session,
            &ClientboundSectionBlocksUpdatePacket {
                section_x,
                section_y,
                section_z,
                entries: vec![
                    entry(block(sign), "minecraft:oak_sign"),
                    entry(block((3, 1001, 1)), "minecraft:dirt"),
                    entry(block((4, 1001, 1)), "minecraft:chest"),
                ],
            },
        );
        let (x, y, z) = block(sign);
        from_server(
            session,
            &ClientboundBlockEntityDataPacket {
                position: BlockPos::new(x, y, z),
                block_entity_type: BlockEntityType::Sign as i32,
                nbt: Some(text.clone()),
            },
        );
        let (x, y, z) = block((4, 1001, 1));
        from_server(
            session,
            &ClientboundBlockEventPacket {
                position: BlockPos::new(x, y, z),
                raw_type: 1,
                raw_value: 1,
                block_id: JavaBlock::by_identifier("minecraft:chest").unwrap().registry_id(),
            },
        );
    };
    send_all(&session, Shift::NONE);
    let sent: Vec<_> = session.sent_packets.lock().iter().filter(|it| !it.is_empty()).cloned().collect();
    assert!(sent.is_empty(), "nobody knows what a client does with blocks that its world doesn't have: {sent:?}");

    from_server(&session, &teleport_to([8.5, 1000.0, 8.5], &[]));
    let by = session.origin().unwrap().to_client();
    let position = by.chunk((0, 0));
    let got = chunks(&session).remove(&position).unwrap();
    assert_eq!(session.get_block_at(position.0 * 16 + 1, 1001 + by.sections() * 16, 1), state("minecraft:stone"));

    let fresh = new_session_in(Client::AsUsual, (-64, SHOWN as i32 * 16)).await;
    from_server(&fresh, &login(None));
    let first = sections(&session) as usize;
    from_server(&fresh, &part(position, first..first + SHOWN));
    chunks(&fresh);
    send_all(&fresh, by);
    let (blocks, min_y) = {
        let cache = fresh.chunk_cache().read();
        (cache.chunk(position).unwrap(), cache.chunk_min_y())
    };
    // The same chunk as the server would send it to somebody who joins now
    let mut world = World::default();
    world.is_kept = true;
    world.chunk_loaded(&part(position, first..first + SHOWN));
    let (x, y, z) = by.block(sign);
    world.block_entity_changed(&ClientboundBlockEntityDataPacket {
        position: BlockPos::new(x, y, z),
        block_entity_type: BlockEntityType::Sign as i32,
        nbt: Some(text),
    });
    from_server(&fresh, &world.chunk(position, &blocks, min_y, min_y..min_y + SHOWN as i32));
    moving::assert_same_chunk(&got, &chunks(&fresh)[&position]);
}

/// Things that are blocks for the client, but not for the server or not at once
#[tokio::test]
async fn frames_and_pistons_out_of_sight() {
    let session = at_height(Client::Tall, 100.0).await;
    let frame = (1, 1001, 3);
    from_server(&session, &add_entity(100, EntityType::ItemFrame, [1.5, 1001.5, 3.97]));
    from_server(&session, &block_update((5, 1001, 5), "minecraft:piston"));
    from_server(&session, &block_update((5, 1002, 5), "minecraft:stone"));
    // Room to be pushed to
    from_server(&session, &block_update((5, 1003, 5), "minecraft:air"));
    let push = ClientboundBlockEventPacket {
        position: BlockPos::new(5, 1001, 5),
        raw_type: 0,
        raw_value: 1,
        block_id: JavaBlock::by_identifier("minecraft:piston").unwrap().registry_id(),
    };
    from_server(&session, &push);
    assert_eq!(session.get_block_at(5, 1002, 5), 0, "the stone moves");
    for _ in 0..10 {
        session.tick();
    }
    let blocks = session.take_sent::<UpdateBlockPacket>().into_iter().map(|it| it.block_position_y);
    let tags = session.take_sent::<BlockEntityDataPacket>().into_iter().map(|it| it.block_position.y);
    let events = session.take_sent::<BlockEventPacket>().into_iter().map(|it| it.y);
    assert_eq!(blocks.chain(tags).chain(events).collect::<Vec<_>>(), [0; 0]);

    // The frame comes with its chunk
    from_server(&session, &teleport_to([8.5, 1000.0, 8.5], &[]));
    let (x, y, z) = session.origin().unwrap().to_client().block(frame);
    let blocks = session.take_sent::<UpdateBlockPacket>();
    let is_there =
        |it: &UpdateBlockPacket| (it.block_position_x, it.block_position_y, it.block_position_z) == (x, y, z);
    assert!(blocks.iter().any(is_there), "no frame at {x} {y} {z}: {blocks:?}");
}

/// A client on a line with some delay, who moves as the test says
struct Faller {
    session: Arc<GeyserSession>,
    position: [f64; 3],
    /// The teleports that are on their way, with the tick in which they arrive
    coming: Vec<(u32, [f32; 3])>,
    tick: u32,
    delay: u32,
    /// How many ticks of the client one of the server lasts
    ticks_for: u32,
    /// Where the server had the player
    walked: Vec<f64>,
    moves: Vec<u32>,
}

impl Faller {
    fn new(session: Arc<GeyserSession>, real: [f64; 3], delay: u32) -> Self {
        let position = session.origin().unwrap().to_client().point(real);
        Self {
            session,
            position,
            coming: Vec::new(),
            tick: 0,
            delay,
            ticks_for: 1,
            walked: Vec::new(),
            moves: Vec::new(),
        }
    }

    fn step(&mut self, by: f64) {
        self.tick += 1;
        while self.coming.first().is_some_and(|(at, _)| *at <= self.tick) {
            self.position = self.coming.remove(0).1.map(f64::from);
        }
        self.position[1] += by;
        let before = offset(&self.session);
        let input = PlayerAuthInputPacket {
            delta: (0.0, by as f32, 0.0),
            input_data: Default::default(),
            ..input(self.position.map(|it| it as f32))
        };
        from_client(&self.session, &input);
        if self.tick.is_multiple_of(self.ticks_for) {
            self.session.tick();
        }
        if offset(&self.session) != before {
            self.moves.push(self.tick);
        }
        let arrives = self.tick + self.delay;
        self.coming.extend(teleports(&self.session).into_iter().map(|to| (arrives, to)));
        self.walked.extend(walked(&self.session).iter().map(|it| it[1]));
    }

    /// Whether the client has blocks where it is
    fn sees_something(&self) -> bool {
        let shown = self.session.bedrock_dimension_type();
        (f64::from(shown.min_y)..f64::from(shown.max_y())).contains(&self.position[1])
    }
}

/// Nobody falls out of what they see, no matter how fast. A move also comes before the last one is long ago.
#[tokio::test]
async fn a_long_fall_never_leaves_the_window() {
    for client in [Client::Tall, Client::NearOriginAndTall] {
        for delay in [1, 6, 12] {
            let session = at_height(client, 1960.0).await;
            let mut faller = Faller::new(session.clone(), [8.5, 1960.0, 8.5], delay);
            let height = || offset(&session).point(session.player_entity().position().to_f64())[1] as i32;
            while height() > -50 {
                faller.step(-FALL);
                assert!(faller.sees_something(), "{delay}: at {:?} in tick {}", faller.position, faller.tick);
                assert!(faller.tick < 1000);
            }
            assert_eq!(offset(&session), Shift::NONE, "at the ground everything is as usual again");
            assert!((5..=8).contains(&faller.moves.len()), "{:?}", faller.moves);
            let fell = faller.walked.windows(2).all(|it| (0.0..=FALL + 0.01).contains(&(it[0] - it[1])));
            assert!(fell, "the server has to see one fall: {:?}", faller.walked);
        }
    }
}

/// The position in a vehicle is what the client says, so with two small packets it could get 25 chunks and all entities
/// again. What that costs is limited, no matter how few heights the client has.
#[tokio::test(start_paused = true)]
async fn a_client_that_lies_all_the_time_does_not_cost_much() {
    const SECONDS: usize = 60;
    const ENTITIES: usize = 100;
    const VIEW: usize = 9 * 9;
    // For a tick or a second between two moves, as the farther chunks come then
    for (client, ticks) in [(BedrockDimension::OVERWORLD, 1), (BedrockDimension::THE_NETHER, 1), (USUAL_END, 20)] {
        let session = at_height(Client::Tall, 300.0).await;
        session.origin().unwrap().enter_world(&world(TALL.0, TALL.1), client);
        send_air(&session);
        from_server(&session, &add_entity(100, EntityType::Minecart, [8.5, 300.0, 8.5]));
        from_server(&session, &ClientboundSetPassengersPacket { entity_id: 100, passenger_ids: vec![1] });
        for id in 0..ENTITIES as i32 - 1 {
            from_server(&session, &add_entity(1000 + id, EntityType::Zombie, [5.5, 300.0, 5.5]));
        }
        settle(&session);
        let (mut moves, mut sent, mut shown) = (0, 0, 0);
        for tick in 0..SECONDS * 20 {
            if tick % ticks == 0 {
                let before = offset(&session);
                let y = if before.sections() > 40 { 300.0 } else { 1500.0 };
                from_client(&session, &input(seen(&session, [8.5, y, 8.5])));
                moves += usize::from(offset(&session) != before);
            }
            session.tick();
            tokio::time::advance(TICK).await;
            sent += chunks(&session).len();
            shown += session.take_sent::<AddEntityPacket>().len();
        }
        assert!(moves > 20, "{moves} moves, so this proves nothing");
        // Every five seconds one is free
        let free = SECONDS / 5 + 1;
        let work = |chunks: usize, entities: usize| chunks as f64 + entities as f64 / 20.0;
        let most = 500.0 + 100.0 * SECONDS as f64 + free as f64 * work(VIEW, ENTITIES);
        assert!(work(sent, shown) <= most, "{moves} moves, {sent} chunks and {shown} entities with {client:?}");
    }
}

/// How long a tick is for every client, no matter how many the server has
const TICK: std::time::Duration = std::time::Duration::from_millis(50);
const USUAL_END: BedrockDimension = BedrockDimension::THE_END;

fn send_air(session: &Arc<GeyserSession>) {
    for position in (-4..=4).flat_map(|x| (-4..=4).map(move |z| (x, z))) {
        let chunk_data = [0, 0, 0, 0, 0, 0, 0, 1].repeat(SECTIONS);
        from_server(session, &ClientboundLevelChunkWithLightPacket { chunk_data, ..chunk(position, false) });
    }
}

/// The strongest levitation, on a server that has five ticks in a second. The client doesn't get slower from that. It goes
/// up and down until the budget from the start would be used up.
#[tokio::test(start_paused = true)]
async fn whoever_flies_faster_than_anybody_falls_sees_the_world_too() {
    const LEVITATION: f64 = 11.6;
    let session = at_height(Client::Tall, 64.0).await;
    send_air(&session);
    settle(&session);
    let mut flier = Faller::new(session, [8.5, 64.0, 8.5], 3);
    flier.ticks_for = 4;
    for (by, end) in [(LEVITATION, 1900.0), (-LEVITATION, 0.0)].repeat(3) {
        while flier.walked.last().is_none_or(|y| (end - y) * by > 0.0) {
            tokio::time::advance(TICK).await;
            flier.step(by);
            assert!(flier.sees_something(), "at {:?} in tick {}", flier.position, flier.tick);
            assert!(flier.tick < 2000);
        }
    }
    assert!(flier.moves.len() > 500 / FIRST_CHUNKS, "{:?}", flier.moves);
}

/// The client doesn't cause a teleport of the server, so that comes with all chunks, even if nothing is left of its budget.
#[tokio::test(start_paused = true)]
async fn a_teleport_of_the_server_needs_no_budget() {
    let session = at_height(Client::Tall, 300.0).await;
    send_air(&session);
    settle(&session);
    {
        let mut state = session.origin().unwrap().state.lock();
        state.was_early = true;
        state.budget.moved(1_000_000);
    }
    from_server(&session, &teleport_to([8.5, 1900.0, 8.5], &[]));
    assert_eq!(sections(&session), 91);
    (0..5).for_each(|_| session.tick());
    assert!(chunks(&session).len() >= 9 * 9);
}

/// Soon after a move a plugin puts the vehicle somewhere else, which nobody can ride to in that time.
#[tokio::test(start_paused = true)]
async fn whoever_is_carried_far_up_sees_the_world_there() {
    let session = at_height(Client::Tall, 300.0).await;
    send_air(&session);
    from_server(&session, &add_entity(100, EntityType::Minecart, [8.5, 300.0, 8.5]));
    from_server(&session, &ClientboundSetPassengersPacket { entity_id: 100, passenger_ids: vec![1] });
    settle(&session);
    for (y, first) in [(450.0, 14), (1900.0, 91), (300.0, 0)] {
        // The client follows its vehicle, and then knows of the move
        from_client(&session, &input(seen(&session, [8.5, y, 8.5])));
        assert_eq!(sections(&session), first, "at {y}");
        from_client(&session, &input(seen(&session, [8.5, y, 8.5])));
    }
}

/// While somebody goes to another server, nothing of the old one comes again.
#[tokio::test]
async fn nothing_moves_between_two_servers() {
    let session = below_the_end(440.0).await;
    from_client(&session, &input([8.5, 449.0, 8.5]));
    assert_eq!(sections(&session), 14);
    from_client(&session, &input(seen(&session, [8.5, 449.0, 8.5])));
    assert!(!session.origin().unwrap().state.lock().waiting.is_empty());
    from_server(&session, &ClientboundStartConfigurationPacket);
    // It gets empty ones, so that it sees nothing of the old world
    chunks(&session);
    (0..12).for_each(|_| session.tick());
    assert!(chunks(&session).is_empty());

    let climb = || {
        let [x, y, z] = seen(&session, [8.5, 720.0, 8.5]);
        session.player_entity().set_position(&session, Vec3f::new(x, y, z));
        from_client(&session, &input([x, y + 1.0, z]));
    };
    climb();
    assert_eq!(sections(&session), 14);
    assert!(chunks(&session).is_empty());

    // In the next world it goes on
    session.origin().unwrap().enter_world(&world(TALL.0, TALL.1), session.bedrock_dimension_type());
    climb();
    assert_ne!(sections(&session), 14);
}

/// The server tells about the bed with a teleport, which is only known by its position.
#[tokio::test]
async fn a_bed_at_the_end_of_the_window_moves_along() {
    let session = below_the_end(440.0).await;
    let bed = PendingBedInteraction { head_position: (8, 448, 9), y_offset: 0.6875 };
    session.player_entity().set_pending_bed_interaction(Some(bed));
    from_client(&session, &input([8.5, 449.0, 8.5]));
    let by = session.origin().unwrap().to_client();
    assert_eq!(by.sections(), -14);
    let expected = PendingBedInteraction { head_position: by.block(bed.head_position), ..bed };
    assert_eq!(session.player_entity().pending_bed_interaction(), Some(expected));
}

/// A server can send the chunks before it tells where the player is. Until then the client has the heights of the last
/// world.
#[tokio::test]
async fn chunks_before_the_position_come_again_with_everything() {
    let session = at_height(Client::Tall, 1900.0).await;
    let spawn_info = PlayerSpawnInfo { dimension: 1, ..spawn_info("minecraft:the_nether", None) };
    from_server(
        &session,
        &ClientboundRespawnPacket { spawn_info, keep_metadata: true, keep_attribute_modifiers: true },
    );
    // One that the client can show
    let origin = session.origin().unwrap();
    assert!(!origin.enter_world(&world(0, 128), BedrockDimension::THE_NETHER));
    assert_eq!(sections(&session), 91);
    let full = chunk((0, 0), true);
    let part = full.chunk_data[4 * 8..full.chunk_data.len() - 4 * 8].to_vec();
    let nether = ClientboundLevelChunkWithLightPacket { chunk_data: part, ..full };
    from_server(&session, &nether);
    let zombie = add_entity(100, EntityType::Zombie, [5.5, 64.0, 5.5]);
    from_server(&session, &zombie);
    settle(&session);

    from_server(&session, &teleport_to([8.5, 64.0, 8.5], &[]));
    assert_eq!(offset(&session), Shift::NONE);
    let again = chunks(&session).remove(&(0, 0)).unwrap();
    from_server(&session, &nether);
    moving::assert_same_chunk(&again, &chunks(&session)[&(0, 0)]);

    // Now nothing moves anymore, so nothing has to be kept
    confirm(&session);
    session.tick();
    from_server(&session, &nether);
    let state = origin.state.lock();
    assert!(!state.world.is_kept && !state.world.has_chunks() && state.entities.is_empty());
}

/// It counts from where the teleport was how far somebody can have fallen since then.
#[tokio::test]
async fn a_fall_after_a_teleport_never_leaves_the_window() {
    let session = below_the_end(447.0).await;
    from_client(&session, &input([8.5, 448.5, 8.5]));
    assert_eq!(sections(&session), 14);
    from_client(&session, &input(seen(&session, [8.5, 448.5, 8.5])));
    from_server(&session, &teleport_to([8.5, 1500.0, 8.5], &[]));
    confirm(&session);
    settle(&session);
    let mut faller = Faller::new(session, [8.5, 1500.0, 8.5], 1);
    for _ in 0..MOVE_INTERVAL {
        faller.step(-FALL);
        assert!(faller.sees_something(), "at {:?} in tick {}", faller.position, faller.tick);
    }
    assert!(!faller.moves.is_empty());
}

/// After a death the client keeps the world, so other heights of it have to be somewhere else.
#[tokio::test]
async fn whoever_lives_again_at_another_height_is_at_another_place() {
    let session = at_height(Client::Tall, 1900.0).await;
    let before = seen(&session, [8.5, 1900.0, 8.5]);
    session.set_spawned(false);
    from_server(&session, &teleport_to([8.5, 700.0, 8.5], &[]));
    let after = seen(&session, [8.5, 700.0, 8.5]);
    assert_eq!(teleports(&session).pop(), Some(after));
    let [before, after] = [before, after].map(|[x, _, z]| [x, z].map(f64::from));
    assert!(choice::distance(before, after) >= choice::SEPARATION, "{before:?} and {after:?}");
}

/// Somebody whose real x and z were not free when they came down gets them back later.
#[tokio::test]
async fn a_long_teleport_brings_the_usual_place_back() {
    let session = at_height(Client::Tall, 64.0).await;
    move_offset(&session, session.origin().unwrap(), Shift::of_chunks(256, 0));
    confirm(&session);
    from_server(&session, &teleport_to([500.5, 64.0, 8.5], &[]));
    assert_ne!(offset(&session), Shift::NONE, "that is too near to load the world again for it");
    confirm(&session);
    from_server(&session, &teleport_to([5000.5, 64.0, 8.5], &[]));
    assert_eq!(offset(&session), Shift::NONE);
}

/// What the client did before it knew of other heights is still where it did it.
#[tokio::test]
async fn clicks_from_before_a_move_keep_their_height() {
    let session = below_the_end(440.0).await;
    from_server(&session, &block_update((9, 449, 9), "minecraft:oak_sign"));
    from_client(&session, &input([8.5, 449.0, 8.5]));
    assert_eq!(sections(&session), 14);
    settle(&session);

    let block_position = Vector3i { x: 7, y: 448, z: 9 };
    from_client(&session, &BlockPickRequestPacket { block_position, add_user_data: false, hotbar_slot: 0 });
    let picked = take_java::<ServerboundPickItemFromBlockPacket>(&session);
    assert_eq!(picked.iter().map(|it| (it.x, it.y, it.z)).collect::<Vec<_>>(), [(7, 448, 9)]);

    let text = nbtx::Value::Compound([("Text".to_owned(), nbtx::Value::String("Hi".to_owned()))].into());
    let sign = [
        ("id", nbtx::Value::String("Sign".to_owned())),
        ("x", nbtx::Value::Int(9)),
        ("y", nbtx::Value::Int(449)),
        ("z", nbtx::Value::Int(9)),
        ("FrontText", text),
    ];
    let sign = nbtx::Value::Compound(sign.map(|(key, value)| (key.to_owned(), value)).into());
    let data = nbtx::to_net_bytes(&sign).unwrap();
    from_client(&session, &BlockEntityDataPacket { block_position: Vector3i { x: 9, y: 449, z: 9 }, data });
    let signs = take_java::<ServerboundSignUpdatePacket>(&session);
    let at = signs.iter().map(|it| (it.x, it.y, it.z));
    assert_eq!(at.collect::<Vec<_>>(), [(9, 449, 9)]);
}

/// A part of a chunk has the biomes of its own heights.
#[test]
fn biomes_are_at_their_height() {
    let state = |number: usize| state("minecraft:white_wool") + number as i32 % 16;
    let section = |number: usize| {
        let mut section = BytesMut::from(&[16, 0, 0, 0, 0][..]);
        write_varint(&mut section, state(number));
        // Some that are the same follow each other
        section.put_slice(&[0, (number / 3 % 4) as u8]);
        section.to_vec()
    };
    let all: Vec<_> = (0..SECTIONS).map(section).collect();
    let mut world = World::default();
    world.is_kept = true;
    world.chunk_loaded(&ClientboundLevelChunkWithLightPacket { chunk_data: all.concat(), ..chunk((0, 0), false) });
    let blocks: Vec<_> = (0..SECTIONS).map(|it| DataPalette::create_for_block_state(state(it), 1)).collect();
    let part = world.chunk((0, 0), &PackedChunk::new(&blocks), -4, 30..51);
    assert_eq!(part.chunk_data, all[34..55].concat());
}

/// What is open is closed by the client in a teleport, so that waits as long as there is time.
#[tokio::test]
async fn an_open_chest_only_closes_if_it_has_to() {
    let session = below_the_end(440.0).await;
    let title = "\"Chest\"".to_owned();
    from_server(&session, &ClientboundOpenScreenPacket { container_id: 1, container_type: 2, title });
    assert!(session.open_inventory().is_some());
    let mut y = 440.0;
    while offset(&session).is_none() {
        y += 2.0;
        from_client(&session, &input([8.5, y, 8.5]));
        assert!(y < 512.0, "there the client has no blocks anymore");
    }
    assert!(y > 512.0 - 33.0, "it could have waited longer than at {y}");
}

#[tokio::test]
async fn teleports_between_top_and_bottom() {
    for client in [Client::Tall, Client::NearOriginAndTall] {
        let session = at_height(client, 100.0).await;
        // More than there are places, and the client answers to none of them
        let heights = [1900.0, -60.0, 1000.0, 64.0, 1950.0, 500.0, 1300.0, -64.0, 1960.0, 64.0, 700.0, 1200.0];
        for real in heights {
            from_server(&session, &teleport_to([8.5, real, 8.5], &[]));
            let at = teleports(&session).pop().unwrap();
            assert_eq!(at, seen(&session, [8.5, real, 8.5]));
            assert!((-64.0..512.0).contains(&at[1]), "{real} is at {at:?}");
            let got = chunks(&session);
            let position = (at[0] as i32 >> 4, at[2] as i32 >> 4);
            assert!(got.contains_key(&position), "{real}: nothing to stand on at {position:?}, only {:?}", got.keys());
        }
        confirm(&session);
        let accepted = take_java::<ServerboundAcceptTeleportationPacket>(&session);
        assert_eq!(accepted.iter().map(|it| it.y).collect::<Vec<_>>(), heights);
        // A relative one
        from_server(
            &session,
            &teleport_to([0.0, 500.0, 0.0], &[PositionElement::X, PositionElement::Y, PositionElement::Z]),
        );
        assert_eq!(teleports(&session).pop(), Some(seen(&session, [8.5, 1700.0, 8.5])));
        // At home again, everything is as without the option, also at the spawn after one more way
        for places in [&[[7000.5, 64.0]][..], &[[100_000.5, 1900.0], [8.5, 64.0]]] {
            for [x, y] in places {
                confirm(&session);
                from_server(&session, &teleport_to([*x, *y, 8.5], &[]));
            }
            assert_eq!(offset(&session), Shift::NONE, "{places:?}");
        }
    }
}

#[tokio::test]
async fn everything_goes_along() {
    let session = below_the_end(440.0).await;
    from_server(&session, &add_entity(100, EntityType::Zombie, [5.5, 440.0, 2.5]));
    from_server(&session, &add_entity(101, EntityType::EndCrystal, [6.5, 440.0, 2.5]));
    let beam = EntityMetadataValue::OptionalBlockPos(Some(BlockPos::new(1, 460, 1)));
    from_server(
        &session,
        &ClientboundSetEntityDataPacket { entity_id: 101, metadata: vec![EntityMetadataEntry { id: 8, value: beam }] },
    );
    let global_pos = GlobalPos { dimension: "minecraft:overworld".to_owned(), position: BlockPos::new(1, 65, 2) };
    from_server(&session, &ClientboundSetDefaultSpawnPositionPacket { global_pos, yaw: 0.0, pitch: 0.0 });
    settle(&session);
    from_client(&session, &input([8.5, 449.0, 8.5]));
    let by = session.origin().unwrap().to_client();
    assert_eq!(by.sections(), -14);

    let entity = |id| session.entity_cache().read().get_entity_by_java_id(id).unwrap();
    assert_eq!(entity(100).position(), by.vec(Vec3f::new(5.5, 440.0, 2.5)));
    let zombie = entity(100).geyser_id();
    // It is there again or moved, that is the same here
    let moved =
        session.take_sent::<MoveEntityAbsolutePacket>().into_iter().map(|it| (it.runtime_entity_id, it.position.y));
    let added = session.take_sent::<AddEntityPacket>().into_iter().map(|it| (it.runtime_entity_id, it.position.1));
    let at = moved.chain(added).find(|(id, _)| *id == zombie).map(|(_, y)| y);
    assert_eq!(at, Some(440.0 - 224.0));
    let spawn = session.take_sent::<SetSpawnPositionPacket>().pop().unwrap();
    assert_eq!(spawn.block_position_y, 65 - 224);
    let crystal = entity(101).geyser_id();
    let beam = session.take_sent::<SetEntityDataPacket>().into_iter().rfind(|it| it.runtime_entity_id == crystal);
    let beam = beam.unwrap().metadata.entries[&entity_data_id::BLOCK_TARGET_POS].clone();
    let (x, y, z) = by.block((1, 460, 1));
    assert_eq!(beam, EntityDataValue::Vector3i(x, y, z));

    // Things that fall out of the world are gone 64 blocks below it, not below the window
    assert_eq!(session.dimension_min_y(), -64 - 224);
    assert_eq!(session.chunk_cache().read().min_y(), -64 - 224);
}

/// The coordinates that the player reads are those of the server, and the next world is a usual one.
#[tokio::test]
async fn another_world_has_the_usual_heights() {
    let session = at_height(Client::Tall, 1900.0).await;
    session.set_reduced_debug_info(false);
    for _ in 0..20 {
        session.tick();
    }
    let text = session.take_sent::<SetTitlePacket>().into_iter().map(|it| it.text).next_back();
    assert_eq!(text.as_deref(), Some("8, 1900, 8"));

    let respawn = |dimension, world: &str| ClientboundRespawnPacket {
        spawn_info: PlayerSpawnInfo { dimension, ..spawn_info(world, None) },
        keep_metadata: true,
        keep_attribute_modifiers: true,
    };
    from_server(&session, &respawn(1, "minecraft:the_nether"));
    from_server(&session, &teleport_to([8.5, 64.0, 8.5], &[]));
    assert_eq!(offset(&session), Shift::NONE);
    assert_eq!(session.chunk_cache().read().min_y(), 0);
    confirm(&session);

    from_server(&session, &respawn(0, "minecraft:overworld"));
    from_server(&session, &teleport_to([8.5, 1900.0, 8.5], &[]));
    assert_eq!(sections(&session), 91);
    confirm(&session);
    send_tall_chunks(&session);
    settle(&session);

    // Dying doesn't take the world away from the client, so the same places must not get other heights
    let before = session.player_entity().position().to_f64();
    from_server(&session, &respawn(0, "minecraft:overworld"));
    from_server(&session, &teleport_to([8.5, 64.0, 8.5], &[]));
    assert_eq!(sections(&session), 0);
    let after = session.player_entity().position().to_f64();
    let is_apart = choice::distance([before[0], before[2]], [after[0], after[2]]) >= choice::SEPARATION;
    assert!(is_apart, "{before:?} {after:?}");
    assert!(!chunks(&session).is_empty());
}

/// The nether of the client ends at its roof, and that of the server goes on for as much again.
#[tokio::test]
async fn above_the_roof_of_the_nether() {
    let session = new_session(Client::Tall).await;
    from_server(&session, &login(None));
    let spawn_info = PlayerSpawnInfo { dimension: 1, ..spawn_info("minecraft:the_nether", None) };
    from_server(
        &session,
        &ClientboundRespawnPacket { spawn_info, keep_metadata: true, keep_attribute_modifiers: true },
    );
    // Also for who arrives just below the roof
    from_server(&session, &teleport_to([8.5, 122.0, 8.5], &[]));
    assert_eq!(offset(&session), Shift::NONE);
    confirm(&session);
    let go_to = |y: f64| {
        from_server(&session, &teleport_to([8.5, y, 8.5], &[]));
        confirm(&session);
        sections(&session)
    };
    for below in [1.0, 31.0, 64.0, 100.0, 125.0] {
        assert_eq!(go_to(below), 0, "{below}: nobody has to load the nether twice who stays in it");
    }
    assert_eq!(go_to(128.0), 4);
    assert_eq!(go_to(200.0), 8);
    assert_eq!(go_to(125.0), 0);
}

fn world(min_y: i32, height: i32) -> JavaDimension {
    JavaDimension {
        min_y,
        height,
        piglin_safe: false,
        ultrawarm: false,
        bedrock_id: 0,
        is_nether_like: false,
        default_clock: None,
    }
}

fn heights(min_y: i32, height: i32, client: BedrockDimension) -> Option<Heights> {
    Heights::new(&world(min_y, height), client)
}

#[test]
fn only_worlds_that_do_not_fit_have_a_window() {
    let extended = |min_y: i32, max_y: i32| BedrockDimension::new(min_y, max_y - min_y, true, 0);
    assert_eq!(heights(-64, 384, BedrockDimension::OVERWORLD), None);
    assert_eq!(heights(0, 256, BedrockDimension::THE_END), None);
    assert_eq!(heights(-512, 1024, extended(-512, 512)), None);
    assert_eq!(heights(0, 128, BedrockDimension::OVERWORLD), None);
    assert!(heights(-64, 400, BedrockDimension::OVERWORLD).is_some());
    assert!(heights(0, 256, BedrockDimension::THE_NETHER).is_some());
}

/// For every height in many worlds: the player sees something around them, nothing has to move at once again, and as much
/// as possible of the window is in the world.
#[test]
fn every_height_has_a_window() {
    let extended = |min_y: i32, max_y: i32| BedrockDimension::new(min_y, max_y - min_y, true, 0);
    let worlds = [
        (-64, 2032, extended(-64, 512)),
        (-2032, 4064, extended(-512, 512)),
        (-2032, 2352, extended(-512, 320)),
        (-64, 592, extended(-64, 512)),
        (0, 4064 / 2, BedrockDimension::THE_END),
        (0, 256, BedrockDimension::THE_NETHER),
        (-64, 2032, BedrockDimension::OVERWORLD),
    ];
    for (min_y, height, client) in worlds {
        let window = heights(min_y, height, client).unwrap();
        for y in min_y..min_y + height {
            let real = f64::from(y) + 0.5;
            let best = window.best(real);
            let place = format!("{y} in the world from {min_y} on with {height} blocks, seen {best} sections up");
            assert!(window.shows(y - best * 16), "{place}");
            assert_eq!(window.need(best, real), Need::No, "{place}");
            let shown = client.min_y + best * 16..client.max_y() + best * 16;
            assert!(best == 0 || shown.start >= min_y && shown.end <= min_y + height, "{place}: {shown:?}");
        }
        for wrong in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300] {
            window.best(wrong);
        }
        assert_eq!(window.need(0, f64::NAN), Need::No);
    }
}

/// All numbers of an offset are kept, up to the ends of the world.
#[tokio::test]
async fn an_offset_is_what_was_set() {
    let session = new_session(Client::NearOriginAndTall).await;
    let origin = session.origin().unwrap();
    const END: i32 = 30_000_000 / 16 + 256;
    for (x, y, z) in [(1, -1, 1), (-1, 1, -1), (END, -254, -END), (-END, 254, END), (0, -1, 0), (-1, 0, 0), (0, 0, -1)]
    {
        let offset = Shift::of_chunks(x, z).with_sections(y);
        origin.set_offset(offset);
        assert_eq!(origin.offset(), offset);
        assert_eq!(origin.to_client().then(offset), Shift::NONE);
    }
}

/// Rock with ores in a section, and in some chunks the border between two biomes, with others in caves
fn natural_section(number: usize, chunk: (i32, i32)) -> Vec<u8> {
    let mut section = BytesMut::new();
    section.put_i16(4096);
    section.put_i16(0);
    section.put_slice(&[4, 8]);
    (0..8).for_each(|block| write_varint(&mut section, 1 + block * 5));
    let seed = (number as u64) << 32 ^ (chunk.0 as u64) << 16 ^ chunk.1 as u64;
    for row in 0..256u64 {
        // Any numbers from 0 to 7, four bits for each block
        section.put_u64((seed.wrapping_add(row)).wrapping_mul(0x9E37_79B9_7F4A_7C15) & 0x7777_7777_7777_7777);
    }
    if chunk.0 % 5 == 0 {
        let is_cave = number < 10 && number % 4 == 0;
        section.put_slice(if is_cave { &[1, 2, 1, 0] } else { &[1, 2, 0, 1] });
        (0..64).for_each(|_| section.put_u64(0x00FF_00FF_00FF_00FF));
    } else {
        section.put_slice(&[0, 1]);
    }
    section.to_vec()
}

/// As far as somebody sees with a view of two chunks. More of them only take longer.
fn natural_chunks() -> Vec<ClientboundLevelChunkWithLightPacket> {
    let around = (-2..=2).flat_map(|x| (-2..=2).map(move |z| (x, z)));
    let chunk = |position| ClientboundLevelChunkWithLightPacket {
        chunk_data: (0..SECTIONS).flat_map(|number| natural_section(number, position)).collect(),
        ..chunk(position, position.0 % 2 == 0)
    };
    around.map(chunk).collect()
}

/// The blocks outside of the window are in memory without the option too. What comes to that is little.
#[tokio::test]
async fn a_tall_world_needs_little_more_memory() {
    let chunks = natural_chunks();
    let mut kept = Vec::new();
    for client in [Client::AsUsual, Client::Tall] {
        let session = new_session_in(client, TALL).await;
        from_server(&session, &login(None));
        *session.sent_packets.lock() = Vec::new();
        kept.push(crate::test_allocator::kept(|| {
            for chunk in &chunks {
                from_server(&session, chunk);
                *session.sent_packets.lock() = Vec::new();
            }
        }));
        assert_eq!(session.chunk_cache().read().positions().count(), chunks.len());
    }
    let [without, with] = [kept[0], kept[1]].map(|bytes| bytes / 1024);
    println!("{} chunks: {without} KiB without the option and {with} KiB with it", chunks.len());
    assert!(with - without < 100, "{with} KiB instead of {without}");
}

/// What the client knows of an entity is only remembered where it can have to come again.
#[tokio::test]
async fn a_world_that_fits_remembers_no_entity() {
    use geyserite_protocol_java::data::Effect;
    for size in [USUAL, TALL] {
        let session = new_session_in(Client::Tall, size).await;
        from_server(&session, &login(None));
        from_server(&session, &add_entity(100, EntityType::Horse, [4.5, 64.0, 8.5]));
        let attributes = vec![EntityAttribute { attribute_id: 26, value: 0.2, modifiers: Vec::new() }];
        from_server(&session, &ClientboundUpdateAttributesPacket { entity_id: 100, attributes });
        let known = |session: &GeyserSession| {
            let state = session.origin().unwrap().state.lock();
            state.entities.values().fold([0, 0], |[attributes, effects], it| {
                [attributes + it.attributes.len(), effects + it.effects.len()]
            })
        };
        let with_attributes = known(&session);
        let effect = ClientboundUpdateMobEffectPacket {
            entity_id: 100,
            effect: Effect::Speed,
            amplifier: 2,
            duration: 100,
            ambient: false,
            show_particles: true,
            show_icon: true,
            blend: false,
        };
        from_server(&session, &effect);
        let is_kept = size == TALL;
        assert_eq!([with_attributes[0] > 0, known(&session)[1] > 0], [is_kept; 2], "{size:?}");
    }
}
