//! The same game is played near 0/0 and far away. With the option the client must not see any difference.

use std::collections::BTreeSet;
use std::sync::Arc;

use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::{Vector3f, Vector3i};
use bytes::{BufMut, BytesMut};
use geyserite_protocol_java::data::chunk::BitStorage;
use geyserite_protocol_java::data::particle::WeightedEntry;
use geyserite_protocol_java::data::{
    BlockEntityInfo, BlockEntityType, BlockParticleInfo, EntityType, LightUpdateData, Particle, ParticleData,
    ParticleType, PositionSource, Sound, SoundCategory, WeightedList,
};
use geyserite_protocol_java::packet::write_varint;
use geyserite_protocol_java::packets::clientbound::{BlockPos, *};
use geyserite_protocol_java::packets::serverbound::{CommandBlockMode, *};
use geyserite_protocol_java::packets::*;
use geyserite_protocol_java::MINECRAFT_CODEC;
use uuid::Uuid;

use super::java::WITH_POSITIONS;
use super::{serverbound, *};
use crate::level::block::java_block::JavaBlock;
use crate::network::{JavaPacketHandler, PacketHandler};
use crate::registry::java::JavaRegistries;

mod again;
mod heights;
mod left_behind;
mod moving;
mod numbers;
mod same_game;

/// Where the 0/0 of the client is in these tests, in chunks: at 1,000,000 and -2,000,000
const FAR: Shift = Shift::of_chunks(62_500, -125_000);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Client {
    /// Without the option, as in Geyser
    AsUsual,
    /// With `extras.fix-distance-jitter`
    NearOrigin,
    /// With `extras.show-tall-worlds`
    Tall,
    /// With both
    NearOriginAndTall,
}

/// The lowest block of the overworld and how many there are
type Size = (i32, i32);
const USUAL: Size = (-64, 384);

async fn new_session(client: Client) -> Arc<GeyserSession> {
    new_session_in(client, USUAL).await
}

async fn new_session_in(client: Client, (min_y, height): Size) -> Arc<GeyserSession> {
    let session = GeyserSession::shared_for_test().await;
    let extras = ExtrasConfig {
        fix_distance_jitter: matches!(client, Client::NearOrigin | Client::NearOriginAndTall),
        show_tall_worlds: matches!(client, Client::Tall | Client::NearOriginAndTall),
        ..Default::default()
    };
    if client != Client::AsUsual {
        session.use_origin_for_test(&extras, Shift::NONE);
    }
    let size = [("min_y", min_y), ("height", height)].map(|(key, it)| (key.to_owned(), nbtx::Value::Int(it)));
    let overworld = (min_y != USUAL.0 || height != USUAL.1).then(|| nbtx::Value::Compound(size.into()));
    let dimensions = [("minecraft:overworld", overworld), ("minecraft:the_nether", None)];
    session.java_registry_cache().set_for_test(&[
        (JavaRegistries::DIMENSION_TYPE.name, &dimensions),
        (JavaRegistries::PAINTING_VARIANT.name, &[("alban", None)]),
    ]);
    session.set_logged_in(true);
    session
}

fn clientbound_id<P: MinecraftPacket + 'static>() -> i32 {
    MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap().get_clientbound_id::<P>().unwrap()
}

fn serverbound_id<P: MinecraftPacket + 'static>() -> i32 {
    MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap().get_serverbound_id::<P>().unwrap()
}

fn raw<P: MinecraftPacket + 'static>(packet: &P) -> RawPacket {
    let mut data = BytesMut::new();
    packet.serialize(&mut data);
    RawPacket::new(clientbound_id::<P>(), data.freeze())
}

/// Marks in the packets for the client what belongs together, see [`assert_same_packets`]
fn end_step(session: &GeyserSession) {
    session.sent_packets.lock().push(Bytes::new());
}

/// Sends a packet as the Java server does
fn from_server<P: MinecraftPacket + 'static>(session: &Arc<GeyserSession>, packet: &P) {
    JavaPacketHandler::new(session.clone()).handle_packet(raw(packet));
    end_step(session);
}

/// Sends a packet as the client does
fn from_client<P: VersionedPacket>(session: &Arc<GeyserSession>, packet: &P) {
    let mut data = BytesMut::new();
    packet.serialize(&mut data, session.protocol_version()).unwrap();
    PacketHandler::new(session.clone()).handle_packet_raw(P::packet_id(), data.freeze());
    end_step(session);
}

/// The packets of one type that the Java server got since the last call
fn take_java<P: MinecraftPacket + 'static>(session: &GeyserSession) -> Vec<P> {
    let id = serverbound_id::<P>();
    let mut sent = session.sent_java_packets.lock();
    let (taken, others): (Vec<_>, Vec<_>) = std::mem::take(&mut *sent).into_iter().partition(|(it, _)| *it == id);
    *sent = others;
    taken.into_iter().map(|(_, mut data)| P::deserialize(&mut data).unwrap()).collect()
}

fn state(block: &str) -> i32 {
    JavaBlock::by_identifier(block).unwrap().states().next().unwrap().java_id()
}

fn login(last_death: Option<BlockPos>) -> ClientboundLoginPacket {
    ClientboundLoginPacket {
        entity_id: 1,
        is_hardcore: false,
        world_names: vec!["minecraft:overworld".to_owned()],
        max_players: 20,
        view_distance: 4,
        simulation_distance: 4,
        // Without the coordinates both clients get the same
        reduced_debug_info: true,
        enable_respawn_screen: true,
        do_limited_crafting: false,
        spawn_info: spawn_info("minecraft:overworld", last_death),
        online_mode: false,
        enforces_secure_chat: false,
    }
}

fn spawn_info(world: &str, last_death: Option<BlockPos>) -> PlayerSpawnInfo {
    PlayerSpawnInfo {
        dimension: 0,
        world_name: world.to_owned(),
        game_mode: GameMode::Survival,
        previous_gamemode: None,
        is_flat: false,
        last_death_pos: last_death.map(|position| GlobalPos { dimension: world.to_owned(), position }),
        portal_cooldown: 0,
        sea_level: 63,
    }
}

fn teleport_to([x, y, z]: [f64; 3], relatives: &[PositionElement]) -> ClientboundPlayerPositionPacket {
    ClientboundPlayerPositionPacket {
        id: 7,
        position: Vec3d::new(x, y, z),
        delta_movement: Vec3d::new(0.0, 0.0, 0.0),
        y_rot: 90.0,
        x_rot: 0.0,
        relatives: PositionFlags::new(relatives.iter().map(|it| it.bit()).sum()),
    }
}

/// What stands on the floor of the first chunk, by its x. The z is 5.
const FURNITURE: [(u8, &str, Option<BlockEntityType>); 4] = [
    (3, "minecraft:chest", Some(BlockEntityType::Chest)),
    (6, "minecraft:oak_sign", Some(BlockEntityType::Sign)),
    (9, "minecraft:skeleton_skull", Some(BlockEntityType::Skull)),
    // Only a block entity for the client
    (12, "minecraft:white_bed", None),
];

/// A chunk with a floor of stone up to y 63
fn chunk((x, z): (i32, i32), is_furnished: bool) -> ClientboundLevelChunkWithLightPacket {
    let uniform = |blocks: i16, state: u8| [&blocks.to_be_bytes()[..], &[0, 0, 0, state, 0, 1]].concat();
    let furniture: &[_] = if is_furnished { &FURNITURE } else { &[] };
    let mut section = BytesMut::new();
    section.put_i16(furniture.len() as i16);
    section.put_i16(0);
    section.put_u8(4);
    write_varint(&mut section, 1 + FURNITURE.len() as i32);
    write_varint(&mut section, 0);
    FURNITURE.iter().for_each(|(_, block, _)| write_varint(&mut section, state(block)));
    let mut blocks = BitStorage::new(4, 4096);
    for (id, (x, ..)) in (1..).zip(furniture) {
        blocks.set(5 << 4 | usize::from(*x), id);
    }
    blocks.data().iter().for_each(|word| section.put_i64(*word));
    section.put_slice(&[0, 1]);

    let name = nbtx::Value::Compound([("CustomName".to_owned(), nbtx::Value::String("Mine".to_owned()))].into());
    let block_entity =
        |x: u8, it| BlockEntityInfo { x, y: 64, z: 5, block_entity_type: Some(it), nbt: Some(name.clone()) };
    ClientboundLevelChunkWithLightPacket {
        x,
        z,
        chunk_data: [uniform(4096, 1).repeat(8), section.to_vec(), uniform(0, 0).repeat(15)].concat(),
        heightmaps: Default::default(),
        block_entities: furniture.iter().filter_map(|(x, _, it)| Some(block_entity(*x, (*it)?))).collect(),
        light_data: LightUpdateData::empty(),
    }
}

fn add_entity(id: i32, kind: EntityType, [x, y, z]: [f64; 3]) -> ClientboundAddEntityPacket {
    ClientboundAddEntityPacket {
        entity_id: id,
        uuid: Uuid::from_u128(id as u128),
        entity_type: kind as i32,
        x,
        y,
        z,
        velocity_x: 0.0,
        velocity_y: 0.0,
        velocity_z: 0.0,
        pitch: 0.0,
        yaw: 0.0,
        head_yaw: 0.0,
        data: match kind {
            EntityType::Painting | EntityType::ItemFrame => ObjectData::Direction(Direction::North),
            _ => ObjectData::None,
        },
    }
}

/// Without it the client gets no item
fn item() -> Vec<EntityMetadataEntry> {
    let stone = ItemStackJava { item_id: 1, count: 1, data_components: Default::default() };
    vec![EntityMetadataEntry { id: 8, value: EntityMetadataValue::ItemStack(stone) }]
}

/// Without it the client gets no painting
fn painting() -> Vec<EntityMetadataEntry> {
    vec![EntityMetadataEntry {
        id: 9,
        value: EntityMetadataValue::PaintingVariant(Box::new(PaintingVariantHolder::Id(0))),
    }]
}

/// Joins a world with 9x9 chunks around the player, who stands at 8.5 64 8.5 of this place
fn join(session: &Arc<GeyserSession>, at: Shift) {
    from_server(session, &login(None));
    session.set_spawned(false);
    from_server(session, &teleport_to(at.point([8.5, 64.0, 8.5]), &[]));
    confirm(session);
    send_chunks_around(session, at);
}

fn send_chunks_around(session: &Arc<GeyserSession>, at: Shift) {
    let (chunk_x, chunk_z) = at.chunks();
    from_server(session, &ClientboundSetChunkCacheCenterPacket { chunk_x, chunk_z });
    for position in (-4..=4).flat_map(|x| (-4..=4).map(move |z| (x, z))) {
        from_server(session, &chunk(at.chunk(position), position == (0, 0)));
    }
}

/// The client answers everything that it was asked
fn answer(session: &Arc<GeyserSession>) {
    while let Some(answer) = session.poll_latency_ping() {
        answer(session);
    }
}

/// The client is where it was told to go
fn confirm(session: &Arc<GeyserSession>) {
    answer(session);
    let position = session.player_entity().position();
    from_client(session, &input([position.x, position.y, position.z]));
    assert!(session.unconfirmed_teleport().is_none());
}

/// Everything the client got since the last call. One id is another one in every session, and the pitch of some sounds is
/// random.
fn take_all(session: &GeyserSession) -> (Vec<StartGamePacket>, Vec<Bytes>) {
    let mut start = session.take_sent::<StartGamePacket>();
    start.iter_mut().for_each(|it| it.world_template_id = Uuid::nil());
    let mut packets = std::mem::take(&mut *session.sent_packets.lock());
    for packet in &mut packets {
        if packet.first().is_some_and(|id| u32::from(*id) == PlaySoundPacket::packet_id()) {
            let version = session.protocol_version();
            let mut sound = PlaySoundPacket::deserialize(&mut packet.slice(1..), version).unwrap();
            sound.pitch = 1.0;
            let mut bytes = BytesMut::from(&packet[..1]);
            sound.serialize(&mut bytes, version).unwrap();
            *packet = bytes.freeze();
        }
    }
    (start, packets)
}

/// The same bytes with the tags of each compound in one order, which is another one every time
fn sorted(mut bytes: &[u8]) -> Vec<u8> {
    fn write(value: &nbtx::Value, to: &mut Vec<u8>) {
        match value {
            nbtx::Value::Compound(tags) => {
                let tags: BTreeMap<_, _> = tags.iter().collect();
                to.push(b'{');
                for (key, value) in tags {
                    to.extend(key.bytes());
                    to.push(b'=');
                    write(value, to);
                }
                to.push(b'}');
            }
            nbtx::Value::List(values) => {
                to.push(b'[');
                values.iter().for_each(|value| write(value, to));
                to.push(b']');
            }
            other => to.extend(format!("{other:?},").bytes()),
        }
    }
    let mut all = Vec::new();
    while let Some(first) = bytes.first() {
        let mut rest = bytes;
        // How a compound without a name starts
        let tag = bytes.starts_with(&[10, 0]).then(|| nbtx::from_net_bytes::<nbtx::Value, _>(&mut rest));
        if let Some(Ok(tag)) = tag {
            write(&tag, &mut all);
            bytes = rest;
        } else {
            all.push(*first);
            bytes = &bytes[1..];
        }
    }
    all
}

/// Tells the first difference, as whole packets are too much to read
#[track_caller]
fn assert_same_bytes(what: &str, got: &[u8], expected: &[u8]) {
    let (got, expected) = (&sorted(got)[..], &sorted(expected)[..]);
    let at = got.iter().zip(expected).take_while(|(a, b)| a == b).count();
    let near = |bytes: &[u8]| Bytes::copy_from_slice(&bytes[at.saturating_sub(32)..bytes.len().min(at + 32)]);
    assert!(got == expected, "{what} at byte {at}: {:?} instead of {:?}", near(got), near(expected));
}

/// In each step the client has to get the same, but the order of the entities is another one every time.
#[track_caller]
fn assert_same_packets(got: &[Bytes], expected: &[Bytes]) {
    // This one has a compound without its start, after the ids of the packet and of the event
    const EVENT: usize = 3;
    let sorted = |packet: &Bytes| match u32::from(packet[0]) == LevelEventGenericPacket::packet_id() {
        true => sorted(&[&packet[..EVENT], &[10, 0], &packet[EVENT..]].concat()),
        false => sorted(packet),
    };
    let steps = |packets: &[Bytes]| {
        let steps = packets.split(Bytes::is_empty).map(|step| step.iter().map(sorted).collect::<Vec<_>>());
        steps
            .map(|mut step| {
                step.sort_unstable();
                step
            })
            .collect::<Vec<_>>()
    };
    let (got, expected) = (steps(got), steps(expected));
    for (index, (got, expected)) in got.iter().zip(&expected).enumerate() {
        for (got, expected) in got.iter().zip(expected) {
            let id = u32::from(got[0] & 0x7F) | u32::from(got[1]) << 7;
            assert_same_bytes(&format!("step {index}, maybe packet {id},"), got, expected);
        }
        assert_eq!(got.len(), expected.len(), "step {index}");
    }
    assert_eq!(got.len(), expected.len());
}

/// What the client sends in every tick, at this position of its feet
fn input([x, y, z]: [f32; 3]) -> PlayerAuthInputPacket {
    PlayerAuthInputPacket {
        position: (x, y + crate::entity::player::PLAYER_OFFSET, z),
        rotation: (0.0, 90.0, 90.0),
        delta: (0.0, -0.0784, 0.0),
        input_mode: InputMode::Mouse,
        input_data: [PlayerAuthInputData::VerticalCollision].into(),
        ..Default::default()
    }
}
