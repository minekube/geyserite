//! A Bedrock client without a window. It joins like a real one over RakNet or NetherNet, sends its
//! input 20 times a second and remembers what the server told it.

mod actions;
mod body;
mod chunk;
mod items;
mod login;
mod screen;
mod state;

use std::any::Any;
use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use bedrock_protocol_rs::network::Connection;
use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::VarIntWrite;
use bytes::{Bytes, BytesMut};
use parking_lot::{Mutex, MutexGuard};
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::{interval, timeout, Instant, MissedTickBehavior};

pub use actions::EntityClick;
pub use body::{Body, Keys, Shape};
pub use chunk::{describe_states, read_list, read_nbt, Contents, Palette};
pub use items::{chest, own, result, Order, Slot, CURSOR, RESULT};
pub use login::{Player, Skin, SKIN_SIZE};
pub use screen::Screen;
pub use state::{ClientState, Keeps, SeenEntity, ARMOR, EYES, INVENTORY, OFFHAND, UI};

/// A version of the game
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    pub protocol: i32,
    /// The version whose codec it uses, as some share a number but not every packet
    codec: i32,
    pub name: &'static str,
    /// Of the file with its blocks
    palette: &'static str,
}

/// Every version the proxy supports, the oldest first
pub const VERSIONS: [Version; 6] = [
    Version { protocol: 2168, codec: 2169, name: "26.40", palette: "26_40" },
    Version { protocol: 2168, codec: 2168, name: "26.44", palette: "26_40" },
    Version { protocol: 2169, codec: 2169, name: "26.45", palette: "26_40" },
    Version { protocol: 2193, codec: 2193, name: "26.52", palette: "26_50" },
    Version { protocol: 2225, codec: 2225, name: "26.66", palette: "26_60" },
    Version { protocol: 2259, codec: 2259, name: "26.71", palette: "26_70" },
];

/// One that the proxy does not support any more
pub const OUTDATED: Version = Version { protocol: 1001, codec: 1001, name: "26.30", palette: "26_40" };
/// One that the proxy does not know yet. It can read why it has to leave, as this packet stays the same.
pub const FUTURE: Version = Version { protocol: 9999, codec: 2259, name: "99.0", palette: "26_70" };

pub const NEWEST: Version = VERSIONS[VERSIONS.len() - 1];

impl Default for Version {
    fn default() -> Self {
        NEWEST
    }
}

/// How long something may take that normally takes a moment
pub const PATIENCE: Duration = Duration::from_secs(10);
const JOIN_PATIENCE: Duration = Duration::from_secs(30);
const TICK: Duration = Duration::from_millis(50);
/// Nobody answers at once. A server that gets the answer in the tick of the question behaves
/// differently, for example it teleports somebody in a bed again.
const PING: Duration = Duration::from_millis(50);
/// Blocks a player walks in a tick
const WALK_SPEED: f32 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    RakNet,
    NetherNet,
}

/// Where the proxy is and how a client behaves
#[derive(Clone)]
pub struct Options {
    pub server: SocketAddr,
    pub transport: Transport,
    pub version: Version,
    /// Which packets to remember, which costs memory in long runs
    pub keeps: Keeps,
    /// Whether to remember the blocks, 108 MiB for a view distance of 8. Without it the chunks are read, counted
    /// and forgotten.
    pub keeps_blocks: bool,
    /// Whether the client has to download the resource packs, as on the first visit
    pub downloads_packs: bool,
    /// Whether the server is the original Geyser. It reads the item somebody holds as before 26.40.
    pub is_original: bool,
    /// Whether the client answers the proxy in the same moment. Only to measure how long the proxy takes, no real
    /// client does that.
    pub answers_at_once: bool,
}

/// A point in the history of a client
#[derive(Debug, Clone, Copy)]
pub struct Moment(usize);

impl Moment {
    pub const START: Self = Self(0);

    /// Everything that came after it
    pub fn packets(self, state: &ClientState) -> &[(&'static str, Arc<dyn BedrockPacket>)] {
        state.history.get(self.0..).unwrap_or_default()
    }
}

type Change = Box<dyn FnOnce(&mut PlayerAuthInputPacket) + Send>;
/// What goes into every input
type KeptChange = Box<dyn Fn(&mut PlayerAuthInputPacket) + Send>;

struct Shared {
    connection: Connection,
    state: Mutex<ClientState>,
    /// Counts what changed the state
    changes: watch::Sender<u64>,
    /// What goes into the next inputs, one after the other
    inputs: Mutex<VecDeque<Change>>,
    kept_input: Mutex<Option<KeptChange>>,
    destination: Mutex<Option<(f32, f32)>>,
    /// Answers to the proxy, and since when they are ready
    answers: Mutex<VecDeque<(Instant, NetworkStackLatencyPacket)>>,
    holds_answers_back: AtomicBool,
    /// Where to go after that, again and again
    route: Mutex<VecDeque<(f32, f32)>>,
}

pub struct Client {
    pub player: Player,
    shared: Arc<Shared>,
    tasks: Vec<JoinHandle<()>>,
}

impl Client {
    /// Joins and waits until the player stands in the world.
    pub async fn join(player: Player, options: &Options) -> Result<Self> {
        let name = player.name.clone();
        let started = Instant::now();
        let client = timeout(JOIN_PATIENCE, Self::connect(player, options))
            .await
            .map_err(|_| anyhow!("connecting took more than {JOIN_PATIENCE:?}"))
            .and_then(|connected| connected)
            .with_context(|| format!("{name} can not connect over {:?}", options.transport))?;
        let left = JOIN_PATIENCE.saturating_sub(started.elapsed());
        client.until_within(left, "the player stands in the world", |state| state.spawned).await?;
        Ok(client)
    }

    /// Everything until the login is sent
    async fn connect(player: Player, options: &Options) -> Result<Self> {
        let connection = match options.transport {
            Transport::RakNet => Connection::connect_raknet(options.server).await?,
            Transport::NetherNet => {
                Connection::connect_nethernet(options.server, &player.key, &player.claims()?).await?
            }
        };
        let protocol_version = options.version.protocol;
        connection.set_protocol_version(protocol_version);
        connection.send(&RequestNetworkSettingsPacket { protocol_version }).await?;
        let mut state = ClientState::new(options.version, options.keeps, options.keeps_blocks, options.is_original);
        // Only what follows this packet is compressed
        let settings = connection.recv().await?;
        let [(id, payload)] = &settings[..] else {
            bail!("the first batch has {} packets instead of the network settings", settings.len());
        };
        let packet = state.receive(*id, payload.clone());
        let Some(settings) = packet.as_ref().and_then(|it| it.as_any().downcast_ref::<NetworkSettingsPacket>()) else {
            bail!("the first packet has the id {id} instead of the network settings: {}", ended(&state));
        };
        connection.enable_compression(usize::from(settings.compression_threshold), 1);
        connection.send(&player.login_packet(options.version)?).await?;

        let shared = Arc::new(Shared {
            connection,
            state: Mutex::new(state),
            changes: watch::Sender::new(0),
            inputs: Mutex::default(),
            kept_input: Mutex::default(),
            destination: Mutex::default(),
            answers: Mutex::default(),
            holds_answers_back: AtomicBool::new(false),
            route: Mutex::default(),
        });
        let session = Session {
            shared: shared.clone(),
            player: player.clone(),
            packs: Packs::new(options.downloads_packs),
            answers_at_once: options.answers_at_once,
        };
        let tasks = vec![tokio::spawn(session.receive()), tokio::spawn(shared.clone().tick())];
        Ok(Self { player, shared, tasks })
    }

    pub fn name(&self) -> &str {
        &self.player.name
    }

    pub fn state(&self) -> MutexGuard<'_, ClientState> {
        self.shared.state()
    }

    /// Everything that is received from now on
    pub fn now(&self) -> Moment {
        Moment(self.state().history.len())
    }

    pub async fn send<P: VersionedPacket>(&self, packet: &P) -> Result<()> {
        self.shared.connection.send(packet).await.with_context(|| format!("{} can not send", self.name()))
    }

    /// Sends two packets in one batch, which the proxy reads without a pause between them.
    pub async fn send_together(&self, first: &impl VersionedPacket, second: &impl VersionedPacket) -> Result<()> {
        let connection = &self.shared.connection;
        let version = connection.protocol_version();
        let packets = [encode(first, version)?, encode(second, version)?];
        connection.send_raw_batch(&packets).await.with_context(|| format!("{} can not send", self.name()))
    }

    /// Waits until the client knows something. `what` completes the sentence "Steve waits until ..."
    pub async fn until(&self, what: &str, check: impl FnMut(&ClientState) -> bool) -> Result<()> {
        self.until_within(PATIENCE, what, check).await
    }

    pub async fn until_within(
        &self,
        patience: Duration,
        what: &str,
        mut check: impl FnMut(&ClientState) -> bool,
    ) -> Result<()> {
        self.find(patience, what, Moment(usize::MAX), |state| check(state).then_some(())).await
    }

    /// Waits for a packet that comes after a moment.
    pub async fn packet<P: Any + Clone>(
        &self,
        since: Moment,
        what: &str,
        mut check: impl FnMut(&P) -> bool,
    ) -> Result<P> {
        self.find(PATIENCE, what, since, |state| {
            let received = state.history.get(since.0..).unwrap_or_default();
            received.iter().filter_map(|(_, packet)| packet.as_any().downcast_ref::<P>()).find(|it| check(it)).cloned()
        })
        .await
    }

    /// The packets of a type that came after a moment
    pub fn packets<P: Any + Clone>(&self, since: Moment) -> Vec<P> {
        let state = self.state();
        let received = state.history.get(since.0..).unwrap_or_default();
        received.iter().filter_map(|(_, packet)| packet.as_any().downcast_ref::<P>()).cloned().collect()
    }

    async fn find<T>(
        &self,
        patience: Duration,
        what: &str,
        since: Moment,
        mut look: impl FnMut(&ClientState) -> Option<T>,
    ) -> Result<T> {
        let mut changes = self.shared.changes.subscribe();
        let deadline = Instant::now() + patience;
        loop {
            {
                let state = self.state();
                if let Some(found) = look(&state) {
                    return Ok(found);
                }
                let late = Instant::now() >= deadline;
                if late || state.ended.is_some() {
                    let why = if late { format!("not after {patience:?}") } else { ended(&state) };
                    bail!("{} waits until {what}, but {why}.{}", self.name(), summary(&state, since));
                }
            }
            // Nothing may be missed between looking and waiting, so the receiver is older than the look
            let _ = tokio::time::timeout_at(deadline, changes.changed()).await;
        }
    }

    /// Changes the input of the next tick. Several changes go into one tick each.
    pub fn input(&self, change: impl FnOnce(&mut PlayerAuthInputPacket) + Send + 'static) {
        self.shared.inputs.lock().push_back(Box::new(change));
    }

    /// Changes the input of every tick until something else does, but before those of [`Self::input`].
    pub fn keep_input(&self, change: impl Fn(&mut PlayerAuthInputPacket) + Send + 'static) {
        *self.shared.kept_input.lock() = Some(Box::new(change));
    }

    pub fn stop_input(&self) {
        *self.shared.kept_input.lock() = None;
    }

    /// Lets the player walk straight ahead and returns when they are there.
    pub async fn walk_to(&self, x: f32, z: f32) -> Result<()> {
        *self.shared.destination.lock() = Some((x, z));
        self.until(&format!("they walked to {x} {z}"), |_| self.shared.destination.lock().is_none()).await
    }

    /// Gives the client a body that falls and collides. Without one it only slides to where
    /// [`Self::walk_to`] sends it.
    pub fn wake_up(&self) {
        self.state().body = Some(Body::default());
    }

    pub fn look(&self, yaw: f32, pitch: f32) {
        let mut state = self.state();
        state.yaw = yaw;
        if let Some(body) = &mut state.body {
            body.pitch = pitch;
        }
    }

    /// Holds keys for some ticks. Only sneaking goes on afterwards.
    pub async fn press(&self, keys: Keys, ticks: u32) -> Result<()> {
        {
            let mut state = self.state();
            let body = state.body.as_mut().context("the client has no body")?;
            (body.keys, body.ticks) = (keys, ticks);
        }
        self.until_within(PATIENCE + TICK * ticks, &format!("they held {keys:?} for {ticks} ticks"), |state| {
            state.body.as_ref().is_some_and(|body| body.ticks == 0)
        })
        .await
    }

    /// From now on the client does not answer when the proxy asks if it received something.
    pub fn hold_answers_back(&self) {
        self.shared.holds_answers_back.store(true, Ordering::Relaxed);
    }

    /// Sends the answers after all.
    pub async fn answer(&self) -> Result<usize> {
        let answers = std::mem::take(&mut *self.shared.answers.lock());
        self.shared.holds_answers_back.store(false, Ordering::Relaxed);
        for (_, answer) in &answers {
            self.send(answer).await?;
        }
        Ok(answers.len())
    }

    /// Waits until the proxy got the answer to what it asked after a moment, unless the client holds it back.
    pub async fn answered(&self, since: Moment) -> Result<()> {
        if self.shared.holds_answers_back.load(Ordering::Relaxed) {
            return Ok(());
        }
        self.packet::<NetworkStackLatencyPacket>(since, "the proxy asks for an answer", |it| it.needs_response).await?;
        // The packet is seen before its answer is put into the queue, and leaves the queue before it is sent
        tokio::time::sleep(PING + 2 * TICK).await;
        self.until("they answered", |_| self.shared.answers.lock().is_empty()).await
    }

    /// Lets the player walk from one of these places to the next until the end, without waiting for it.
    pub fn patrol(&self, places: impl IntoIterator<Item = (f32, f32)>) {
        let mut route = self.shared.route.lock();
        route.extend(places);
        *self.shared.destination.lock() = route.front().copied();
    }

    /// Lets somebody else look at the client, also after it left
    pub fn watch(&self) -> Watch {
        Watch { name: self.player.name.clone(), shared: self.shared.clone() }
    }

    pub fn has_ended(&self) -> bool {
        self.state().ended.is_some()
    }

    /// Leaves the game, as with the button in the menu.
    pub async fn leave(self) {
        self.end().await;
    }

    /// The same for somebody who shares the client
    pub async fn end(&self) {
        self.shared.connection.close().await;
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

/// Knows what a client got until the end
pub struct Watch {
    name: String,
    shared: Arc<Shared>,
}

impl Watch {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Ends what is left of a client.
    pub async fn close(&self) {
        self.shared.connection.close().await;
    }

    /// Writes down what it received, without the chunks and the rest of long packets.
    pub fn save_packets(&self, file: &std::path::Path) -> Result<()> {
        let mut text = String::new();
        for (_, packet) in &self.shared.state().history {
            let packet = format!("{packet:?}");
            let _ = writeln!(text, "{}", packet.chars().take(2000).collect::<String>());
        }
        std::fs::create_dir_all(file.parent().context("the file is in a directory")?)?;
        std::fs::write(file, text).with_context(|| format!("{} can not be written", file.display()))
    }

    /// What was wrong with the packets
    pub fn problems(&self) -> Vec<String> {
        self.shared.state().problems()
    }
}

/// A client whose process ends without a word to the server, such as when the phone loses its network
pub struct LostClient {
    runtime: Option<tokio::runtime::Runtime>,
    client: Client,
}

impl LostClient {
    /// Joins in a runtime of its own, so that everything of the client can stop at once.
    pub async fn join(player: Player, options: &Options) -> Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()?;
        let options = options.clone();
        let (done, joined) = oneshot::channel();
        runtime.spawn(async move {
            let _ = done.send(Client::join(player, &options).await);
        });
        let client = joined.await?;
        match client {
            Ok(client) => Ok(Self { client, runtime: Some(runtime) }),
            Err(error) => {
                runtime.shutdown_background();
                Err(error)
            }
        }
    }

    pub fn watch(&self) -> Watch {
        self.client.watch()
    }

    pub fn vanish(self) {
        // Dropping it is enough, see below
        drop(self);
    }
}

impl Drop for LostClient {
    fn drop(&mut self) {
        // Dropping the connection first would say goodbye
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

fn encode<P: VersionedPacket>(packet: &P, version: i32) -> Result<Bytes> {
    let mut bytes = BytesMut::new();
    bytes.write_unsigned_var_int(P::packet_id());
    packet.serialize(&mut bytes, version)?;
    Ok(bytes.freeze())
}

fn as_packet<P: Any>(packet: &dyn BedrockPacket) -> Option<&P> {
    packet.as_any().downcast_ref()
}

fn ended(state: &ClientState) -> String {
    state.ended.clone().unwrap_or_else(|| "the connection is still open".to_owned())
}

/// What came instead of what somebody waits for
fn summary(state: &ClientState, since: Moment) -> String {
    let mut text = String::new();
    let at = state.feet();
    let _ = write!(text, " They are at {:.1} {:.1} {:.1} in dimension {}", at.x, at.y, at.z, state.dimension);
    if let Some(received) = state.history.get(since.0..) {
        let mut counts = BTreeMap::<&str, usize>::new();
        received.iter().for_each(|(name, _)| *counts.entry(name).or_default() += 1);
        let counts: Vec<String> = counts.iter().map(|(name, count)| format!("{count} {name}")).collect();
        let _ =
            write!(text, " and only got {}", if counts.is_empty() { "nothing".to_owned() } else { counts.join(", ") });
    }
    text
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, ClientState> {
        // A test that holds the state while it asks for it again would wait forever
        self.state.try_lock_for(PATIENCE).expect("somebody holds the state of the client")
    }

    /// Sends the input of the player, as a client does 20 times a second
    async fn tick(self: Arc<Self>) {
        let mut interval = interval(TICK);
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut tick = 0;
        loop {
            interval.tick().await;
            while let Some(answer) = self.next_answer() {
                if self.connection.send(&answer).await.is_err() {
                    return;
                }
            }
            let input = {
                let mut state = self.state();
                if state.ended.is_some() {
                    return;
                }
                // The client is not in the game yet, or shows the loading screen
                if !state.spawned || state.changes_dimension {
                    continue;
                }
                tick += 1;
                state.ticks = tick;
                state.last_tick = Some(std::time::Instant::now());
                self.next_input(&mut state, tick)
            };
            if self.connection.send(&input).await.is_err() {
                return;
            }
            self.changes.send_modify(|changes| *changes += 1);
        }
    }

    fn next_answer(&self) -> Option<NetworkStackLatencyPacket> {
        if self.holds_answers_back.load(Ordering::Relaxed) {
            return None;
        }
        self.answers.lock().pop_front_if(|(since, _)| since.elapsed() >= PING).map(|(_, answer)| answer)
    }

    fn next_input(&self, state: &mut ClientState, tick: u64) -> PlayerAuthInputPacket {
        use PlayerAuthInputData as Input;
        let mut input = PlayerAuthInputPacket {
            // Gravity pulls at everybody who stands somewhere
            delta: (0.0, -0.0784, 0.0),
            input_mode: InputMode::Mouse,
            input_interaction_model: InputInteractionModel::Crosshair,
            tick,
            ..PlayerAuthInputPacket::new()
        };
        input.input_data.extend([Input::BlockBreakingDelayEnabled, Input::VerticalCollision]);
        if std::mem::take(&mut state.teleported) {
            input.input_data.insert(Input::HandleTeleport);
        } else if state.vehicle.is_some() {
            // The vehicle takes the player along
            let place = state.entities.values().find(|it| Some(it.unique_id) == state.vehicle).map(|it| it.position);
            if let Some(place) = place {
                state.position = bedrock_protocol_rs::types::Vector3f::new(place.x, place.y + EYES, place.z);
            }
            if let Some(body) = &mut state.body {
                body.ticks = body.ticks.saturating_sub(1);
            }
        } else if let Some(mut body) = state.body.take() {
            // The game holds a player until the chunk with the floor is there
            if state.knows_chunk_of_player() {
                body.tick(state, &mut input);
            }
            state.body = Some(body);
        } else {
            let mut destination = self.destination.lock();
            if let Some((x, z)) = *destination {
                let (dx, dz) = (x - state.position.x, z - state.position.z);
                let distance = dx.hypot(dz);
                input.motion = (0.0, 1.0);
                input.input_data.insert(Input::Up);
                state.yaw = (-dx).atan2(dz).to_degrees();
                if distance > WALK_SPEED {
                    let step = WALK_SPEED / distance;
                    input.delta = (dx * step, input.delta.1, dz * step);
                    state.position.x += dx * step;
                    state.position.z += dz * step;
                } else {
                    input.delta = (dx, input.delta.1, dz);
                    (state.position.x, state.position.z) = (x, z);
                    let mut route = self.route.lock();
                    let next = 1.min(route.len());
                    route.rotate_left(next);
                    *destination = route.front().copied();
                }
            }
        }
        input.position = (state.position.x, state.position.y, state.position.z);
        let pitch = state.body.as_ref().map_or(0.0, |body| body.pitch);
        input.rotation = (pitch, state.yaw, state.yaw);
        input.interact_rotation = (pitch, state.yaw);
        if let Some(change) = &*self.kept_input.lock() {
            change(&mut input);
        }
        let change = self.inputs.lock().pop_front();
        if let Some(change) = change {
            change(&mut input);
        }
        input
    }
}

/// The resource packs a client still has to get
struct Packs {
    downloads: bool,
    waiting: VecDeque<String>,
    /// Bytes that are still missing of the current one
    missing: i64,
}

impl Packs {
    fn new(downloads: bool) -> Self {
        Self { downloads, waiting: Default::default(), missing: 0 }
    }
}

/// What a client answers on its own
struct Session {
    shared: Arc<Shared>,
    player: Player,
    packs: Packs,
    answers_at_once: bool,
}

impl Session {
    async fn receive(mut self) {
        let reason = loop {
            let packets = match self.shared.connection.recv().await {
                Ok(packets) => packets,
                Err(error) => break format!("{error}, {:?}", self.shared.connection.disconnect_reason()),
            };
            for (id, payload) in packets {
                let packet = self.shared.state().receive(id, payload);
                if let Some(packet) = packet {
                    if let Err(error) = self.answer(&*packet).await {
                        self.shared.state().ended.get_or_insert(format!("the client can not answer: {error:#}"));
                    }
                }
                self.shared.changes.send_modify(|changes| *changes += 1);
            }
            if self.shared.state().ended.is_some() {
                // A client that reads why it has to go closes the connection itself
                self.shared.connection.close().await;
                break String::new();
            }
        };
        self.shared.state().ended.get_or_insert(reason);
        self.shared.changes.send_modify(|changes| *changes += 1);
    }

    async fn answer(&mut self, packet: &dyn BedrockPacket) -> Result<()> {
        let connection = &self.shared.connection;
        if let Some(packet) = as_packet::<ServerToClientHandshakePacket>(packet) {
            connection.enable_encryption(self.player.encryption_key(&packet.jwt)?)?;
            connection.send(&ClientToServerHandshakePacket {}).await?;
        } else if let Some(packet) = as_packet::<ResourcePacksInfoPacket>(packet) {
            if self.packs.downloads {
                let id = |pack: &ResourcePackEntry| format!("{}_{}", pack.pack_id, pack.pack_version);
                self.packs.waiting = packet.resource_pack_infos.iter().map(id).collect();
            }
            self.ask_for_packs().await?;
        } else if let Some(packet) = as_packet::<ResourcePackDataInfoPacket>(packet) {
            self.packs.missing = packet.compressed_pack_size;
            for chunk_index in 0..packet.chunk_count as i32 {
                connection
                    .send(&ResourcePackChunkRequestPacket {
                        pack_id: packet.pack_id.parse()?,
                        pack_version: packet.pack_version.clone(),
                        chunk_index,
                    })
                    .await?;
            }
        } else if let Some(packet) = as_packet::<ResourcePackChunkDataPacket>(packet) {
            self.packs.missing -= packet.data.len() as i64;
            if self.packs.missing == 0 {
                self.packs.waiting.pop_front();
                if self.packs.waiting.is_empty() {
                    self.ask_for_packs().await?;
                }
            }
        } else if as_packet::<ResourcePackStackPacket>(packet).is_some() {
            self.respond_to_packs(ResourcePackResponse::Completed, Vec::new()).await?;
        } else if as_packet::<StartGamePacket>(packet).is_some() {
            connection.send(&RequestChunkRadiusPacket { radius: 8, max_radius: 16 }).await?;
        } else if let Some(packet) = as_packet::<PlayStatusPacket>(packet) {
            let first = packet.status == PlayStatus::PlayerSpawn && {
                let mut state = self.shared.state();
                !std::mem::replace(&mut state.spawned, true)
            };
            if first {
                let runtime_entity_id = self.shared.state().runtime_id;
                connection.send(&SetLocalPlayerAsInitializedPacket { runtime_entity_id }).await?;
            }
        } else if as_packet::<ChangeDimensionPacket>(packet).is_some() {
            let runtime_entity_id = self.shared.state().runtime_id;
            connection
                .send(&PlayerActionPacket {
                    runtime_entity_id,
                    action: PlayerActionType::DimensionChangeSuccess,
                    ..Default::default()
                })
                .await?;
        } else if let Some(packet) = as_packet::<NetworkStackLatencyPacket>(packet) {
            if packet.needs_response {
                let answer = NetworkStackLatencyPacket { timestamp: packet.timestamp, needs_response: false };
                if self.answers_at_once {
                    connection.send(&answer).await?;
                } else {
                    self.shared.answers.lock().push_back((Instant::now(), answer));
                }
            }
        }
        Ok(())
    }

    async fn ask_for_packs(&self) -> Result<()> {
        if self.packs.waiting.is_empty() {
            self.respond_to_packs(ResourcePackResponse::HaveAllPacks, Vec::new()).await
        } else {
            self.respond_to_packs(ResourcePackResponse::SendPacks, self.packs.waiting.iter().cloned().collect()).await
        }
    }

    async fn respond_to_packs(&self, response: ResourcePackResponse, pack_ids: Vec<String>) -> Result<()> {
        Ok(self.shared.connection.send(&ResourcePackClientResponsePacket { response, pack_ids }).await?)
    }
}

#[cfg(test)]
mod tests {
    use geyserite_core::network::protocol::{get_protocol, SUPPORTED_PROTOCOLS};

    use super::VERSIONS;

    #[test]
    fn clients_speak_every_version_of_the_proxy() {
        let supported: Vec<_> = SUPPORTED_PROTOCOLS.iter().map(|it| it.protocol).collect();
        // 26.40 has the number of 26.44, but some packets of 26.45
        let mut protocols = VERSIONS.map(|it| it.protocol).to_vec();
        protocols.dedup();
        assert_eq!(protocols, supported);
        for version in VERSIONS {
            let supported = get_protocol(version.protocol).unwrap();
            assert!(supported.minecraft_versions.contains(&version.name));
        }
    }
}
