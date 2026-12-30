//! The same game far away from 0/0, without and with `extras.fix-distance-jitter`, and high up with
//! `extras.show-tall-worlds`. Needs no Docker: `cargo test -p geyserite-test-harness --test far`
//!
//! The client has to see the same world every time and the server the same player, only that nothing jitters with the
//! first option. The client is not a real one, so how it looks there is not proven.

mod tall;

#[path = "../hostile/server.rs"]
#[expect(dead_code, reason = "this only needs a part of it")]
mod server;

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use bedrock_protocol_rs::packet::{BlockPickRequestPacket, SetSpawnPositionPacket};
use bedrock_protocol_rs::types::Vector3i;
use bytes::BytesMut;
use geyserite_core::level::block::java_block::JavaBlock;
use geyserite_protocol_java::data::{BlockEntityType, EntityType};
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::packets::serverbound::*;
use geyserite_protocol_java::{MinecraftPacket, ProtocolState, MINECRAFT_CODEC};
use geyserite_test_harness::client::{Client, ClientState, Keeps, Moment, Options, Player, Transport, NEWEST};
use geyserite_test_harness::{proxy_binary_with_deadlock_detection, Geyserite};
use parking_lot::Mutex;
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc::{channel, Receiver, Sender};
use tokio::time::interval;
use uuid::Uuid;

use server::{chunks_around, Server, Terrain};

/// Where the player joins, in the middle of a chunk
const START: [f64; 3] = [1_000_008.5, -48.0, -1_999_991.5];
/// How far the client gets from its 0/0 until that moves
const LIMIT: f64 = 16_384.0;
/// Teleports that are shorter than this leave the 0/0 where it is
const HOP: f64 = 2_000.0;
/// What the client walks in a tick
const STEP: f64 = 0.2;

/// The world of the server
#[derive(Clone, Copy)]
struct World {
    /// Where players join
    start: [f64; 3],
    /// If the overworld is not as usual. It starts at -64.
    height: Option<i32>,
    terrain: Terrain,
}

/// The Java server, which does what the test says
struct Java {
    address: SocketAddr,
    orders: Sender<RawPacket>,
    received: Arc<Mutex<Vec<RawPacket>>>,
}

impl Java {
    async fn start(world: World) -> Result<Self> {
        // More than the test ever says at once
        let (orders, waiting) = channel(1000);
        let waiting = Arc::new(tokio::sync::Mutex::new(waiting));
        let received = Arc::<Mutex<Vec<RawPacket>>>::default();
        let record = received.clone();
        let game = move |player| play(player, world, waiting.clone(), record.clone());
        let server = Server::with_game(SocketAddr::from(([127, 0, 0, 1], 0)), game).await?;
        Ok(Self { address: server.address, orders, received })
    }

    fn send<P: MinecraftPacket + 'static>(&self, packet: &P) -> Result<()> {
        let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).context("there is a game")?;
        let id = registry.get_clientbound_id::<P>().context("the packet isn't in the game")?;
        let mut data = BytesMut::new();
        packet.serialize(&mut data);
        Ok(self.orders.try_send(RawPacket::new(id, data.freeze()))?)
    }

    /// The packets of a type that came until now
    fn received<P: MinecraftPacket + 'static>(&self) -> Result<Vec<P>> {
        let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).context("there is a game")?;
        let id = registry.get_serverbound_id::<P>().context("the packet isn't in the game")?;
        let received = self.received.lock();
        received.iter().filter(|it| it.id == id).map(|it| Ok(P::deserialize(&mut it.data.clone())?)).collect()
    }

    /// Where the player was, one after the other
    fn positions(&self) -> Result<Vec<[f64; 3]>> {
        let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).context("there is a game")?;
        let with_rotation = registry.get_serverbound_id::<ServerboundMovePlayerPosRotPacket>();
        let without = registry.get_serverbound_id::<ServerboundMovePlayerPosPacket>();
        let mut positions = Vec::new();
        for packet in self.received.lock().iter() {
            let mut data = packet.data.clone();
            if Some(packet.id) == with_rotation {
                let it = ServerboundMovePlayerPosRotPacket::deserialize(&mut data)?;
                positions.push([it.x, it.y, it.z]);
            } else if Some(packet.id) == without {
                let it = ServerboundMovePlayerPosPacket::deserialize(&mut data)?;
                positions.push([it.x, it.y, it.z]);
            }
        }
        Ok(positions)
    }

    fn teleport(&self, [x, y, z]: [f64; 3]) -> Result<()> {
        self.send(&ClientboundPlayerPositionPacket {
            id: 2,
            position: Vec3d::new(x, y, z),
            delta_movement: Vec3d::new(0.0, 0.0, 0.0),
            y_rot: 0.0,
            x_rot: 0.0,
            relatives: PositionFlags::new(0),
        })
    }

    /// Things on the floor around a place: blocks, one with a text, and entities
    fn furnish(&self, [x, y, z]: [f64; 3], first_id: i32) -> Result<()> {
        let at = |by_x: i32, by_z: i32| BlockPos::new(x.floor() as i32 + by_x, y as i32, z.floor() as i32 + by_z);
        for (index, block) in ["minecraft:chest", "minecraft:oak_sign", "minecraft:white_bed"].iter().enumerate() {
            let state = JavaBlock::by_identifier(block).and_then(|it| it.states().next()).context("a block")?;
            let position = at(index as i32 * 3 - 4, -5);
            self.send(&ClientboundBlockUpdatePacket { entry: BlockChangeEntry { position, block: state.java_id() } })?;
        }
        let line = |text: &str| nbtx::Value::String(text.to_owned());
        let lines = nbtx::Value::List(["far", "", "", ""].map(line).to_vec());
        let text = nbtx::Value::Compound([("messages".to_owned(), lines)].into());
        self.send(&ClientboundBlockEntityDataPacket {
            position: at(-1, -5),
            block_entity_type: BlockEntityType::Sign as i32,
            nbt: Some(nbtx::Value::Compound([("front_text".to_owned(), text)].into())),
        })?;
        for (id, kind) in (first_id..).zip([EntityType::Zombie, EntityType::Cow, EntityType::ArmorStand]) {
            let by = f64::from(id - first_id);
            self.send(&ClientboundAddEntityPacket {
                entity_id: id,
                uuid: Uuid::from_u128(id as u128),
                entity_type: kind as i32,
                x: x + by,
                y,
                z: z + 6.0,
                velocity_x: 0.0,
                velocity_y: 0.0,
                velocity_z: 0.0,
                pitch: 0.0,
                yaw: 0.0,
                head_yaw: 0.0,
                data: ObjectData::None,
            })?;
        }
        let global_pos = GlobalPos { dimension: "minecraft:overworld".to_owned(), position: at(20, 20) };
        self.send(&ClientboundSetDefaultSpawnPositionPacket { global_pos, yaw: 0.0, pitch: 0.0 })
    }
}

async fn play(
    mut player: server::Player,
    world: World,
    orders: Arc<tokio::sync::Mutex<Receiver<RawPacket>>>,
    received: Arc<Mutex<Vec<RawPacket>>>,
) -> Result<()> {
    if !player.log_in().await? {
        return Ok(());
    }
    player.terrain = world.terrain;
    player.overworld.data = world.height.map(|height| {
        let size = [("min_y", -64), ("height", height)].map(|(key, it)| (key.to_owned(), nbtx::Value::Int(it)));
        nbtx::Value::Compound(size.into())
    });
    player.configure().await?;
    let [x, y, z] = world.start;
    player.enter_world(Vec3d::new(x, y, z)).await?;
    let mut orders = orders.lock().await;
    let mut keep_alive = interval(Duration::from_secs(5));
    loop {
        tokio::select! {
            packet = player.read() => received.lock().push(packet?),
            Some(order) = orders.recv() => {
                let bytes = player.codec.encode(&order)?;
                player.stream.write_all(&bytes).await?;
            }
            _ = keep_alive.tick() => player.send(ProtocolState::Game, &ClientboundKeepAlivePacket { id: 1 }).await?,
        }
    }
}

/// What the client sees around it, at its place in the world of the server
#[derive(Debug, PartialEq)]
struct View {
    blocks: BTreeMap<[i32; 3], String>,
    /// With everything that they say but where they are
    block_entities: BTreeMap<[i32; 3], BTreeMap<String, nbtx::Value>>,
    entities: BTreeSet<String>,
    spawn: [i32; 3],
}

/// So far it looks in every direction
const VIEW: i32 = 40;

/// `offset` is what the client doesn't know of its position, and `floor` where the player stands for the client.
fn view(client: &Client, offset: [i32; 3], floor: i32) -> Result<View> {
    let spawn = client.packets::<SetSpawnPositionPacket>(Moment::START);
    let spawn = spawn.last().context("no spawn")?;
    let real = |x: i32, y: i32, z: i32| [x + offset[0], y + offset[1], z + offset[2]];
    let state = client.state();
    let feet = state.feet();
    let (center_x, center_z) = (feet.x.floor() as i32, feet.z.floor() as i32);
    let is_near = |x: i32, z: i32| (x - center_x).abs() <= VIEW && (z - center_z).abs() <= VIEW;

    let mut blocks = BTreeMap::new();
    for (x, z) in (-VIEW..=VIEW).flat_map(|x| (-VIEW..=VIEW).map(move |z| (center_x + x, center_z + z))) {
        for y in [floor - 1, floor] {
            ensure!(state.chunks.contains_key(&(x >> 4, z >> 4)), "no chunk at {x} {z}, the feet are at {feet:?}");
            // A chunk ends where only air comes above it
            let block = state.block(x, y, z).unwrap_or("minecraft:air");
            blocks.insert(real(x, y, z), block.to_owned());
        }
    }
    let in_chunks = state.chunks.values().flat_map(|chunk| &chunk.block_entities);
    let mut block_entities = BTreeMap::new();
    for nbt in in_chunks.chain(state.block_entities.values()) {
        let at = [nbt.get_int("x"), nbt.get_int("y"), nbt.get_int("z")];
        let [Some(x), Some(y), Some(z)] = at else { continue };
        // A chest only has one if it comes with its chunk, and it says nothing
        let is_plain_chest = nbt.get_string("id").is_some_and(|id| id == "Chest");
        if is_near(x, z) && !is_plain_chest {
            let tags = nbt.iter().filter(|(key, _)| !matches!(key.as_str(), "x" | "y" | "z"));
            block_entities.insert(real(x, y, z), tags.map(|(key, value)| (key.clone(), value.clone())).collect());
        }
    }
    let entities = state.entities.values().map(|entity| {
        let at = [entity.position.x, entity.position.y, entity.position.z].map(f64::from);
        let [x, y, z] = std::array::from_fn(|i| at[i] + f64::from(offset[i]));
        format!("{} at {x} {y} {z}", entity.identifier)
    });
    let spawn = real(spawn.block_position_x, spawn.block_position_y, spawn.block_position_z);
    Ok(View { blocks, block_entities, entities: entities.collect(), spawn })
}

/// What both sides know after each part of the game
#[derive(Debug, Default)]
struct Story {
    views: Vec<View>,
    /// The blocks that the player picked
    picked: Vec<[i32; 3]>,
    /// Where they stood then, in the eyes of the server
    stood: Vec<[f64; 3]>,
}

/// How much the steps of a walk are longer or shorter than they should be
fn jitter(walk: &[[f64; 3]]) -> f64 {
    // The last one only is what was left
    let steps = walk.windows(2).map(|it| it[1][0] - it[0][0]).filter(|it| *it > 0.0).collect::<Vec<_>>();
    steps[..steps.len().saturating_sub(1)].iter().map(|it| (it - STEP).abs()).fold(0.0, f64::max)
}

/// Joins far away, walks, and walks on over the border where the 0/0 of the client moves
async fn game(name: &str, near_origin: bool) -> Result<(Story, f64)> {
    let world = World { start: START, height: None, terrain: |position| chunks_around(position).collect() };
    let option = ("GEYSER_EXTRAS_FIX_DISTANCE_JITTER", if near_origin { "true" } else { "false" });
    let game = async |java: &Java, client: &Client| walk_far(java, client, near_origin).await;
    play_with(&format!("far-{name}"), world, &[option], game).await
}

/// Lets somebody join through a proxy with these options, and play. Nothing may be wrong with what the client got.
async fn play_with<T>(
    name: &str,
    world: World,
    options: &[(&str, &str)],
    game: impl AsyncFnOnce(&Java, &Client) -> Result<T>,
) -> Result<T> {
    let java = Java::start(world).await?;
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let binary = proxy_binary_with_deadlock_detection()?;
    let mut proxy = Geyserite::start_with(&binary, &directory, java.address.port(), options).await?;
    let player = Options {
        server: proxy.address,
        transport: Transport::RakNet,
        version: NEWEST,
        keeps: Keeps::AllButChunks,
        keeps_blocks: true,
        downloads_packs: false,
        is_original: false,
        answers_at_once: false,
    };
    let client = Box::pin(Client::join(Player::new("Alex"), &player)).await?;
    let result = Box::pin(game(&java, &client)).await;
    let problems = client.state().problems();
    client.leave().await;
    proxy.save_log(&directory.join("proxy.log"))?;
    proxy.ensure_running()?;
    ensure!(problems.is_empty(), "{}", problems.join("\n"));
    let is_expected = |line: &String| {
        // Nobody signs in here
        ["XBOX AUTH", "While this allows using Bedrock", "validate-bedrock-login"].iter().any(|it| line.contains(it))
    };
    let is_error = |line: &String| (line.contains("ERROR") || line.contains("panicked")) && !is_expected(line);
    let errors: Vec<_> = proxy.log_since(0).into_iter().filter(is_error).collect();
    ensure!(errors.is_empty(), "{}", errors.join("\n"));
    result.with_context(|| format!("in the game {name}"))
}

async fn walk_far(java: &Java, client: &Client, near_origin: bool) -> Result<(Story, f64)> {
    let mut story = Story::default();
    // Whole chunks, so that the player is in the first one
    let mut offset = if near_origin { [START[0], START[2]].map(|it| (it / 16.0).floor() as i32 * 16) } else { [0, 0] };
    let seen =
        |[x, _, z]: [f64; 3], offset: [i32; 2]| [(x - f64::from(offset[0])) as f32, (z - f64::from(offset[1])) as f32];
    let is_at = |[x, z]: [f32; 2]| {
        move |state: &ClientState| (state.feet().x - x).abs() < 0.07 && (state.feet().z - z).abs() < 0.07
    };

    client.until("they are at the start", is_at(seen(START, offset))).await?;
    java.furnish(START, 100)?;
    let everything = |state: &ClientState| {
        state.entities.len() == 3 && state.knows_chunk_of_player() && !state.block_entities.is_empty()
    };
    client.until("the furniture is there", everything).await?;
    let walked_to = [START[0] + 3.0, START[1], START[2]];
    let from = java.positions()?.len();
    walk_and_look(java, client, offset, walked_to, &mut story).await?;
    let jitter = jitter(&java.positions()?[from..]);

    // To the border, in hops that don't move the 0/0
    let border = f64::from((START[0] / 16.0).floor() as i32 * 16) + LIMIT;
    let last = [border - 1.5, START[1], START[2]];
    let mut position = walked_to;
    for _ in 0..=(LIMIT / HOP) as usize {
        position[0] = (position[0] + HOP).min(last[0]);
        java.teleport(position)?;
        client.until(&format!("they are teleported to {position:?}"), is_at(seen(position, offset))).await?;
    }
    java.send(&ClientboundRemoveEntitiesPacket { entity_ids: vec![100, 101, 102] })?;
    let center = Vec3d::new(last[0], last[1], last[2]);
    let [chunk_x, chunk_z] = [center.x, center.z].map(|it| it.floor() as i32 >> 4);
    java.send(&ClientboundSetChunkCacheCenterPacket { chunk_x, chunk_z })?;
    chunks_around(center).try_for_each(|chunk| java.send(&chunk))?;
    java.furnish(last, 200)?;
    client.until("the furniture is there", |state| state.entities.len() == 3 && state.knows_chunk_of_player()).await?;

    // Some steps too far. If their 0/0 moves, they never get to where they wanted, as that is another place now.
    let from = java.positions()?.len();
    let teleports = client.state().teleports;
    let [x, z] = seen([border + 0.25, START[1], START[2]], offset);
    if near_origin {
        let moved = client.until("their 0/0 moves", |state| state.teleports > teleports);
        tokio::select! {
            it = client.walk_to(x, z) => bail!("they walked over the border as if there were none: {it:?}"),
            it = moved => it?,
        }
        offset[0] = border as i32;
        let chunks = |state: &ClientState| (-3..=3).all(|x| (-3..=3).all(|z| state.chunks.contains_key(&(x, z))));
        client.until("the world is there again", chunks).await?;
    } else {
        client.walk_to(x, z).await?;
    }
    ensure!(client.state().entities.len() == 3, "the entities are the same ones");
    walk_and_look(java, client, offset, [border + 3.5, START[1], START[2]], &mut story).await?;

    // The server never saw anything of it
    let walk = java.positions()?.split_off(from);
    for step in walk.windows(2) {
        let length = step[1][0] - step[0][0];
        ensure!((0.0..STEP + 0.07).contains(&length) && step[0][1..] == step[1][1..], "a jump from {step:?}");
    }
    Ok((story, jitter))
}

/// Walks to a place, picks a block there and looks around.
async fn walk_and_look(java: &Java, client: &Client, offset: [i32; 2], to: [f64; 3], story: &mut Story) -> Result<()> {
    let [x, z] = [(to[0] - f64::from(offset[0])) as f32, (to[2] - f64::from(offset[1])) as f32];
    client.walk_to(x, z).await?;
    let picked = java.received::<ServerboundPickItemFromBlockPacket>()?.len();
    let block_position = Vector3i { x: x.floor() as i32 + 1, y: -49, z: z.floor() as i32 };
    client.send(&BlockPickRequestPacket { block_position, add_user_data: false, hotbar_slot: 0 }).await?;
    client
        .until("the server knows the block", |_| {
            java.received::<ServerboundPickItemFromBlockPacket>().is_ok_and(|it| it.len() > picked)
        })
        .await?;
    let block = java.received::<ServerboundPickItemFromBlockPacket>()?.pop().context("it was just there")?;
    story.picked.push([block.x, block.y, block.z]);
    story.stood.push(java.positions()?.pop().context("they walked")?);
    story.views.push(view(client, [offset[0], 0, offset[1]], START[1] as i32)?);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_million_blocks_away_it_is_the_same_game() -> Result<()> {
    let ((usual, usual_jitter), (near, near_jitter)) = tokio::try_join!(game("off", false), game("on", true))?;
    let border = 1_000_000 + LIMIT as i32;
    ensure!(usual.picked == [[1_000_012, -49, -1_999_992], [border + 4, -49, -1_999_992]], "{:?}", usual.picked);
    ensure!(
        usual.stood == [[1_000_011.5, -48.0, START[2]], [f64::from(border) + 3.5, -48.0, START[2]]],
        "{:?}",
        usual.stood
    );
    for view in &usual.views {
        ensure!(
            view.entities.len() == 3 && view.block_entities.len() == 2,
            "{:?} {:?}",
            view.entities,
            view.block_entities
        );
        let kinds: BTreeSet<_> = view.blocks.values().collect();
        ensure!(kinds.len() == 5, "{kinds:?}");
    }
    for (usual, near) in usual.views.iter().zip(&near.views) {
        ensure!(usual.blocks == near.blocks, "the blocks are other ones");
        ensure!(usual.block_entities == near.block_entities, "{:?}\n{:?}", usual.block_entities, near.block_entities);
        ensure!((&usual.entities, usual.spawn) == (&near.entities, near.spawn), "{usual:?}\n{near:?}");
    }
    ensure!(usual.picked == near.picked, "{:?}\n{:?}", usual.picked, near.picked);
    // Not the same numbers: without the option the client rounds them to 1/16 of a block here
    ensure!(usual.stood.len() == near.stood.len(), "{:?}", near.stood);
    for (usual, near) in usual.stood.iter().zip(&near.stood) {
        ensure!(usual.iter().zip(near).all(|(a, b)| (a - b).abs() < 0.0001), "{usual:?} {near:?}");
    }

    println!("steps of {STEP} blocks are off by {usual_jitter:.4} without the option and by {near_jitter:.4} with it");
    ensure!(usual_jitter > 0.01, "nothing jitters here, so the test proves nothing");
    ensure!(near_jitter < 0.0001, "it still jitters");
    Ok(())
}
