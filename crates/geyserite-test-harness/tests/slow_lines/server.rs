//! A Java server that sends its chunks as the real ones do. How is in the name of the player, such as `Paper1`.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use bytes::BytesMut;
use geyserite_protocol_java::codec::PacketCodec;
use geyserite_protocol_java::data::LightUpdateData;
use geyserite_protocol_java::minecraft_codec::PROTOCOL_VERSION;
use geyserite_protocol_java::packet::{write_string, RawPacket};
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::packets::handshake::{ClientIntentionPacket, HandshakeIntent};
use geyserite_protocol_java::packets::login::*;
use geyserite_protocol_java::packets::serverbound::{ServerboundChunkBatchReceivedPacket, ServerboundKeepAlivePacket};
use geyserite_protocol_java::{MinecraftPacket, ProtocolState, MINECRAFT_CODEC};
use rand::{Rng, RngCore};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};
use tokio::task::spawn_blocking;
use tokio::time::{interval, Instant};
use uuid::Uuid;

use super::setting;

/// The usual `network-compression-threshold`
const COMPRESSED_FROM: i32 = 256;
const TICK: Duration = Duration::from_millis(50);
const SECTIONS: usize = 24;
/// Chunks around the start that everybody gets before the lines become slow
const NEAR: i32 = 4;
/// How far a player is teleported, in chunks
const FAR_AWAY: i32 = 1000;

/// How a server sends its chunks, and how long it waits for the answer to a keep alive packet
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// All at once
    Hostile,
    /// `RegionizedPlayerChunkLoader` of Paper 26.4.1: 75 a second (`player-max-chunk-send-rate`), whatever the player
    /// does, and more after a pause
    Paper,
    /// `PlayerChunkSender` of the vanilla server: in batches, and only so many without an answer
    Vanilla,
}

impl Kind {
    fn of(name: &str) -> Result<Self> {
        let mut kinds = [Self::Hostile, Self::Paper, Self::Vanilla].into_iter();
        kinds
            .find(|kind| name.starts_with(&format!("{kind:?}")))
            .with_context(|| format!("{name} is no kind of server"))
    }

    /// The ticks between two keep alive packets, and how long an answer may take
    fn keep_alive(self) -> (u64, Duration) {
        match self {
            Self::Vanilla => (15 * 20, Duration::from_secs(15)),
            _ => (20, Duration::from_secs(30)),
        }
    }
}

/// What happened to all players
#[derive(Default)]
pub struct Counts {
    /// The longest time until a keep alive packet was answered, in milliseconds, also of those that still wait
    pub latest_answer: AtomicUsize,
    /// Who did not answer in time
    pub kicked: AtomicUsize,
    pub chunks: AtomicUsize,
    /// Players whose first chunks are made
    pub ready: AtomicUsize,
    /// Chunks of the place where the player was before, that were sent already
    pub forgotten: AtomicUsize,
}

pub struct Server {
    pub address: SocketAddr,
    pub counts: Arc<Counts>,
    /// The chunks start with 1. Every higher number teleports everybody.
    pub place: watch::Sender<i32>,
}

impl Server {
    pub async fn start() -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let counts = Arc::<Counts>::default();
        let place = watch::Sender::new(0);
        let (counting, places) = (counts.clone(), place.clone());
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let player = Player {
                    stream,
                    received: BytesMut::new(),
                    codec: PacketCodec::new(),
                    counts: counting.clone(),
                    place: places.subscribe(),
                };
                // Ends with an error if the player leaves
                tokio::spawn(player.play());
            }
        });
        Ok(Self { address, counts, place })
    }
}

struct Player {
    stream: TcpStream,
    received: BytesMut,
    codec: PacketCodec,
    counts: Arc<Counts>,
    place: watch::Receiver<i32>,
}

impl Player {
    async fn play(mut self) -> Result<()> {
        self.stream.set_nodelay(true)?;
        let intention = ClientIntentionPacket::deserialize(&mut self.read().await?.data)?;
        if intention.intent == HandshakeIntent::Status {
            return self.tell_status().await;
        }
        let name = ServerboundLoginHelloPacket::deserialize(&mut self.read().await?.data)?.username;
        // As every server does unless it is behind a proxy
        self.send(ProtocolState::Login, &ClientboundSetupCompressionPacket { threshold: COMPRESSED_FROM }).await?;
        let options = ConnectionOptions(ConnectionOptions::COMPRESSION);
        self.send(ProtocolState::Login, &ClientboundApplyOptionsPacket { options }).await?;
        self.read().await?;
        self.codec = compressing();
        let finished = ClientboundLoginFinishedPacket {
            profile_id: Uuid::new_v4(),
            username: name.clone(),
            properties: Vec::new(),
            session_id: Uuid::new_v4(),
            options: ConnectionOptions::default(),
        };
        self.send(ProtocolState::Login, &finished).await?;
        self.read().await?;
        // Without data it is that of the game
        for (registry, entry) in [("dimension_type", "overworld"), ("worldgen/biome", "plains")] {
            let entries = vec![RegistryEntry { id: format!("minecraft:{entry}"), data: None }];
            let registry_id = format!("minecraft:{registry}");
            self.send(ProtocolState::Configuration, &ClientboundRegistryDataPacket { registry_id, entries }).await?;
        }
        self.send(ProtocolState::Configuration, &ClientboundFinishConfigurationPacket).await?;
        // The answer has no content, everything before it does
        while !self.read().await?.data.is_empty() {}
        self.enter_world().await?;
        self.send_chunks(Kind::of(&name)?).await
    }

    async fn tell_status(&mut self) -> Result<()> {
        self.read().await?;
        let status = format!(
            "{{\"version\":{{\"name\":\"test\",\"protocol\":{PROTOCOL_VERSION}}},\
             \"players\":{{\"max\":20,\"online\":0}},\"description\":\"Test\"}}"
        );
        let mut data = BytesMut::new();
        write_string(&mut data, &status);
        const STATUS_RESPONSE: i32 = 0;
        self.stream.write_all(&PacketCodec::new().encode(&RawPacket::new(STATUS_RESPONSE, data.freeze()))?).await?;
        let ping = self.read().await?;
        Ok(self.stream.write_all(&PacketCodec::new().encode(&ping)?).await?)
    }

    async fn enter_world(&mut self) -> Result<()> {
        let game = ProtocolState::Game;
        let login = ClientboundLoginPacket {
            entity_id: 1,
            is_hardcore: false,
            world_names: vec!["minecraft:overworld".to_owned()],
            max_players: 20,
            view_distance: distance(),
            simulation_distance: NEAR,
            reduced_debug_info: false,
            enable_respawn_screen: true,
            do_limited_crafting: false,
            spawn_info: PlayerSpawnInfo {
                dimension: 0,
                world_name: "minecraft:overworld".to_owned(),
                game_mode: GameMode::Survival,
                previous_gamemode: None,
                is_flat: true,
                last_death_pos: None,
                portal_cooldown: 0,
                sea_level: 63,
            },
            online_mode: false,
            enforces_secure_chat: false,
        };
        self.send(game, &login).await?;
        self.send(game, &position(0)).await?;
        const LEVEL_CHUNKS_LOAD_START: u8 = 13;
        self.send(game, &ClientboundGameEventPacket { event: LEVEL_CHUNKS_LOAD_START, value: 0.0 }).await?;
        self.send(game, &ClientboundSetChunkCacheCenterPacket { chunk_x: 0, chunk_z: 0 }).await?;
        for (x, z) in around(NEAR) {
            self.send(game, &flat_chunk(x, z)).await?;
        }
        Ok(())
    }

    /// Sends the chunks in the way of that server, a chat message each second, and keep alive packets. It never waits
    /// with writing, as Netty doesn't.
    async fn send_chunks(mut self, kind: Kind) -> Result<()> {
        let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).context("the game has packets")?;
        let keep_alive = registry.get_serverbound_id::<ServerboundKeepAlivePacket>();
        let batch_received = registry.get_serverbound_id::<ServerboundChunkBatchReceivedPacket>();
        let (keep_alive_ticks, patience) = kind.keep_alive();
        let (mut reader, mut writer) = self.stream.split();
        #[expect(clippy::disallowed_methods, reason = "as Netty, which has no limit either")]
        let (queue, mut waiting) = mpsc::unbounded_channel::<Vec<u8>>();
        let writing = async {
            while let Some(bytes) = waiting.recv().await {
                writer.write_all(&bytes).await?;
            }
            anyhow::Ok(())
        };
        let playing = async {
            let send = |bytes| _ = queue.send(bytes);
            let mut place = 0;
            let mut chunks = Vec::new().into_iter();
            // Making them takes long, so it happens before they are needed
            let mut next_chunks = spawn_blocking(|| chunks_of(1));
            self.counts.ready.fetch_add(1, Ordering::Relaxed);
            let mut sent = Vec::new();
            let mut asked = HashMap::new();
            let mut sender = ChunkSender::default();
            let mut tick = interval(TICK);
            let mut ticks = 0u64;
            loop {
                tokio::select! {
                    size = reader.read_buf(&mut self.received) => {
                        ensure!(size? > 0, "the player left");
                        while let Some(mut packet) = self.codec.decode(&mut self.received)? {
                            if Some(packet.id) == keep_alive {
                                let id = ServerboundKeepAlivePacket::deserialize(&mut packet.data)?.id;
                                let since: Instant = asked.remove(&id).context("nobody asked that")?;
                                self.counts.latest_answer.fetch_max(since.elapsed().as_millis() as usize, Ordering::Relaxed);
                            } else if Some(packet.id) == batch_received {
                                sender.received(ServerboundChunkBatchReceivedPacket::deserialize(&mut packet.data)?.desired_chunks_per_tick);
                            }
                        }
                        continue;
                    }
                    _ = tick.tick() => ticks += 1,
                }
                if ticks.is_multiple_of(keep_alive_ticks) {
                    send(encoded(&ClientboundKeepAlivePacket { id: ticks as i64 })?);
                    asked.insert(ticks as i64, Instant::now());
                }
                if ticks.is_multiple_of(20) {
                    send(encoded(&ClientboundSystemChatPacket { content: "\"Hello\"".to_owned(), overlay: false })?);
                }
                let oldest = asked.values().map(Instant::elapsed).max().unwrap_or_default();
                self.counts.latest_answer.fetch_max(oldest.as_millis() as usize, Ordering::Relaxed);
                if oldest > patience {
                    self.counts.kicked.fetch_add(1, Ordering::Relaxed);
                    bail!("no answer to a keep alive packet");
                }

                let wanted = *self.place.borrow_and_update();
                if wanted != place {
                    if wanted > 1 {
                        // What was not sent yet is never sent
                        send(encoded(&position(wanted - 1))?);
                        send(encoded(&ClientboundSetChunkCacheCenterPacket {
                            chunk_x: (wanted - 1) * FAR_AWAY,
                            chunk_z: 0,
                        })?);
                        self.counts.forgotten.fetch_add(sent.len(), Ordering::Relaxed);
                        for (x, z) in sent.drain(..) {
                            send(encoded(&ClientboundForgetLevelChunkPacket { x, z })?);
                        }
                    }
                    place = wanted;
                    chunks = next_chunks.await??.into_iter();
                    next_chunks = spawn_blocking(move || chunks_of(wanted + 1));
                }
                let count = sender.next(kind, chunks.len());
                if count == 0 {
                    continue;
                }
                if kind == Kind::Vanilla {
                    send(encoded(&ClientboundChunkBatchStartPacket)?);
                }
                for (place, chunk) in chunks.by_ref().take(count) {
                    send(chunk);
                    sent.push(place);
                }
                self.counts.chunks.fetch_add(count, Ordering::Relaxed);
                if kind == Kind::Vanilla {
                    send(encoded(&ClientboundChunkBatchFinishedPacket { batch_size: count as i32 })?);
                }
            }
        };
        tokio::select! {
            result = writing => result,
            result = playing => result,
        }
    }

    async fn read(&mut self) -> Result<RawPacket> {
        loop {
            if let Some(packet) = self.codec.decode(&mut self.received)? {
                return Ok(packet);
            }
            ensure!(self.stream.read_buf(&mut self.received).await? > 0, "the player left");
        }
    }

    async fn send<P: MinecraftPacket + 'static>(&mut self, state: ProtocolState, packet: &P) -> Result<()> {
        let bytes = self.codec.encode(&raw(state, packet)?)?;
        Ok(self.stream.write_all(&bytes).await?)
    }
}

/// How many chunks the next tick sends
struct ChunkSender {
    unanswered: usize,
    most_unanswered: usize,
    per_tick: f32,
    quota: f32,
    /// What Paper may send now, for each of [`LIMITS`]
    allowed: [f64; LIMITS.len()],
}

/// `player-max-chunk-send-rate`
const PAPER_RATE: f64 = 75.0;
/// `PlayerChunkLoaderData.createChunkLimiter`: over so many seconds, so many times the rate. All of them hold at once.
const LIMITS: [(f64, f64); 4] = [(0.1, 4.0), (0.5, 2.0), (1.0, 1.25), (3.0, 1.0)];

impl Default for ChunkSender {
    /// As in `PlayerChunkSender`
    fn default() -> Self {
        Self { unanswered: 0, most_unanswered: 1, per_tick: 9.0, quota: 0.0, allowed: [0.0; LIMITS.len()] }
    }
}

impl ChunkSender {
    fn next(&mut self, kind: Kind, left: usize) -> usize {
        match kind {
            Kind::Hostile => left,
            Kind::Paper => self.next_of_paper(left),
            Kind::Vanilla if self.unanswered >= self.most_unanswered => 0,
            Kind::Vanilla => {
                self.quota = (self.quota + self.per_tick).min(self.per_tick.max(1.0));
                let count = (self.quota as usize).min(left);
                self.quota -= count as f32;
                self.unanswered += usize::from(count > 0);
                count
            }
        }
    }

    /// `StaggeredRateLimiter`. What isn't used is saved up, for each limit as much as fits into its time.
    fn next_of_paper(&mut self, left: usize) -> usize {
        for (allowed, (seconds, factor)) in self.allowed.iter_mut().zip(LIMITS) {
            let rate = PAPER_RATE * factor;
            *allowed = allowed.min(rate * seconds) + rate * TICK.as_secs_f64();
        }
        let count = self.allowed.iter().fold(left as f64, |least, allowed| least.min(allowed.floor()));
        self.allowed.iter_mut().for_each(|allowed| *allowed -= count);
        count as usize
    }

    /// `PlayerChunkSender.onChunkBatchReceivedByClient`
    fn received(&mut self, wanted: f32) {
        self.unanswered = self.unanswered.saturating_sub(1);
        self.per_tick = if wanted.is_nan() { 0.01 } else { wanted.clamp(0.01, 64.0) };
        if self.unanswered == 0 {
            self.quota = 1.0;
        }
        self.most_unanswered = 10;
    }
}

fn compressing() -> PacketCodec {
    let mut codec = PacketCodec::new();
    codec.enable_compression(COMPRESSED_FROM);
    codec
}

fn encoded<P: MinecraftPacket + 'static>(packet: &P) -> Result<Vec<u8>> {
    Ok(compressing().encode(&raw(ProtocolState::Game, packet)?)?.to_vec())
}

fn raw<P: MinecraftPacket + 'static>(state: ProtocolState, packet: &P) -> Result<RawPacket> {
    let registry = MINECRAFT_CODEC.get_registry(state).context("every state has packets")?;
    let id = registry.get_clientbound_id::<P>().context("the packet isn't in this state")?;
    let mut data = BytesMut::new();
    packet.serialize(&mut data);
    Ok(RawPacket::new(id, data.freeze()))
}

fn position(place: i32) -> ClientboundPlayerPositionPacket {
    ClientboundPlayerPositionPacket {
        id: place + 1,
        position: Vec3d::new(f64::from(place * FAR_AWAY * 16) + 8.5, -48.0, 8.5),
        delta_movement: Vec3d::new(0.0, 0.0, 0.0),
        y_rot: 0.0,
        x_rot: 0.0,
        relatives: PositionFlags::new(0),
    }
}

/// The view distance
pub fn distance() -> i32 {
    setting("DISTANCE", 10) as i32
}

/// The nearest first, as real servers do
fn around(distance: i32) -> Vec<(i32, i32)> {
    let mut places: Vec<_> = (-distance..=distance).flat_map(|x| (-distance..=distance).map(move |z| (x, z))).collect();
    places.sort_by_key(|(x, z)| x * x + z * z);
    places
}

/// The place of a chunk and its packet
type PreparedChunk = ((i32, i32), Vec<u8>);

/// All chunks a player can see at one of the places
fn chunks_of(place: i32) -> Result<Vec<PreparedChunk>> {
    static PLAIN: OnceLock<RawPacket> = OnceLock::new();
    let plain = PLAIN.get_or_init(|| raw(ProtocolState::Game, &chunk(0, 0)).expect("a chunk can be written"));
    let mut codec = compressing();
    let chunks = around(distance()).into_iter().map(|(x, z)| {
        let x = x + (place - 1) * FAR_AWAY;
        let mut data = plain.data.to_vec();
        data[..4].copy_from_slice(&x.to_be_bytes());
        data[4..8].copy_from_slice(&z.to_be_bytes());
        ensure!(change_blocks(&mut data) > 0, "nothing was replaced");
        Ok(((x, z), codec.encode(&RawPacket::new(plain.id, data.into()))?.to_vec()))
    });
    chunks.collect()
}

/// How many chunks a player sees, and how many bytes a packet has on average
pub fn describe_chunks() -> Result<(usize, usize)> {
    let chunks = chunks_of(1)?;
    Ok((chunks.len(), chunks.iter().map(|(_, packet)| packet.len()).sum::<usize>() / chunks.len()))
}

/// Other blocks in all sections, as everybody is somewhere else. Equal batches are only stored once, which happens with
/// `SAME_PLACE`. Returns in how many
/// sections that were.
///
/// `NOISE` is how many of the 2048 bytes of a section nothing can compress. A chunk has about 3 KB compressed with 200,
/// and 19 KB with 1024.
fn change_blocks(packet: &mut [u8]) -> usize {
    static NOISE: OnceLock<Vec<u8>> = OnceLock::new();
    let noise = NOISE.get_or_init(|| {
        let mut noise = vec![0; 8 * 1024 * 1024];
        rand::thread_rng().fill_bytes(&mut noise);
        noise
    });
    let random = setting("NOISE", 200).min(1024);
    let header = section_header();
    let (mut at, mut sections) = (0, 0);
    while let Some(found) = packet[at..].windows(header.len()).position(|bytes| bytes == header) {
        let start = at + found + header.len();
        let from = if setting("SAME_PLACE", 0) == 1 {
            sections * 1024
        } else {
            rand::thread_rng().gen_range(0..noise.len() - random)
        };
        packet[start..start + random].copy_from_slice(&noise[from..from + random]);
        // The rest are layers of the same block, or half noise
        for (at, states) in packet[start + random..start + 2048].iter_mut().enumerate() {
            *states = if random < 1024 { (at / 128) as u8 % 8 } else { rand::thread_rng().gen::<u8>() & 0x01 } * 0x11;
        }
        at = start + 2048;
        sections += 1;
    }
    sections
}

/// 4096 blocks of 16 kinds, with four bits for each
fn section_header() -> Vec<u8> {
    [&4096i16.to_be_bytes()[..], &[0, 0, 4, 16], &(1..=16).collect::<Vec<u8>>()].concat()
}

/// Half of it consists of 16 kinds of blocks
fn chunk(x: i32, z: i32) -> ClientboundLevelChunkWithLightPacket {
    let section = [section_header(), vec![0; 2048], vec![0, 0]].concat();
    let chunk_data = [section.repeat(SECTIONS / 2), vec![0; 8 * (SECTIONS / 2)]].concat();
    ClientboundLevelChunkWithLightPacket { chunk_data, ..flat_chunk(x, z) }
}

/// Stone at the bottom and air above it
fn flat_chunk(x: i32, z: i32) -> ClientboundLevelChunkWithLightPacket {
    let section = |blocks: i16, state: u8| [&blocks.to_be_bytes()[..], &[0, 0, 0, state, 0, 0]].concat();
    let mut chunk_data = section(4096, 1);
    chunk_data.extend(section(0, 0).repeat(SECTIONS - 1));
    ClientboundLevelChunkWithLightPacket {
        x,
        z,
        chunk_data,
        heightmaps: HashMap::new(),
        block_entities: Vec::new(),
        light_data: LightUpdateData::empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many chunks Paper sends in the first tick, in one second and in three
    fn sent(sender: &mut ChunkSender) -> [usize; 3] {
        let ticks: Vec<_> = (0..60).map(|_| sender.next(Kind::Paper, 1000)).collect();
        [1, 20, 60].map(|count| ticks[..count].iter().sum())
    }

    #[test]
    fn paper_sends_more_after_a_pause() {
        let mut sender = ChunkSender::default();
        assert_eq!(sent(&mut sender), [3, 75, 225]);
        (0..60).for_each(|_| assert_eq!(sender.next(Kind::Paper, 0), 0));
        assert_eq!(sent(&mut sender), [45, 187, 375]);
    }
}
