//! A small Java server with a floor to stand on. It treats a player as their name says, such as
//! `HangLogin` or `KickGame`. Everybody else can play.

use std::collections::HashMap;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use bytes::BytesMut;
use geyserite_protocol_java::codec::PacketCodec;
use geyserite_protocol_java::data::LightUpdateData;
use geyserite_protocol_java::minecraft_codec::PROTOCOL_VERSION;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::packets::handshake::{ClientIntentionPacket, HandshakeIntent};
use geyserite_protocol_java::packets::login::*;
use geyserite_protocol_java::packets::status::ClientboundStatusResponsePacket;
use geyserite_protocol_java::{MinecraftPacket, ProtocolState, MINECRAFT_CODEC};
use rand::Rng;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{interval, sleep, timeout};
use uuid::Uuid;

/// How long a player can do nothing about it
const HANGS_FOR: Duration = Duration::from_secs(120);
const SECTIONS: usize = 24;
/// Everything that somebody at a position sees
pub type Terrain = fn(Vec3d) -> Vec<ClientboundLevelChunkWithLightPacket>;

pub struct Server {
    pub address: SocketAddr,
    online: Arc<AtomicUsize>,
}

impl Server {
    /// Everybody gets what their name says.
    pub async fn start() -> Result<Self> {
        Self::with_game(SocketAddr::from(([127, 0, 0, 1], 0)), Player::play).await
    }

    /// The game goes on until it returns, or fails because the player left.
    pub async fn with_game<G>(address: SocketAddr, game: impl Fn(Player) -> G + Send + Sync + 'static) -> Result<Self>
    where
        G: Future<Output = Result<()>> + Send + 'static,
    {
        let listener = TcpListener::bind(address).await?;
        let address = listener.local_addr()?;
        let online = Arc::<AtomicUsize>::default();
        let count = online.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let count = count.clone();
                let player = Player {
                    stream,
                    codec: PacketCodec::new(),
                    received: BytesMut::new(),
                    name: String::new(),
                    count,
                    overworld: RegistryEntry { id: "minecraft:overworld".to_owned(), data: None },
                    terrain: |position| chunks_around(position).collect(),
                };
                // Ends with an error if the player leaves
                tokio::spawn(game(player));
            }
        });
        Ok(Self { address, online })
    }

    /// Connections that are open
    pub fn online(&self) -> usize {
        self.online.load(Ordering::Relaxed)
    }
}

pub struct Player {
    pub stream: TcpStream,
    pub codec: PacketCodec,
    pub received: BytesMut,
    pub name: String,
    /// Counts who is online
    count: Arc<AtomicUsize>,
    /// Without data it is that of the game
    pub overworld: RegistryEntry,
    pub terrain: Terrain,
}

impl Drop for Player {
    fn drop(&mut self) {
        if !self.name.is_empty() {
            self.count.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

impl Player {
    async fn play(mut self) -> Result<()> {
        if !self.log_in().await? {
            return Ok(());
        }
        self.configure().await?;
        self.enter_world(Vec3d::new(8.5, -48.0, 8.5)).await?;
        self.misbehave(ProtocolState::Game).await?;
        let mut keep_alive = interval(Duration::from_secs(5));
        let mut chat = interval(Duration::from_millis(200));
        loop {
            tokio::select! {
                read = self.stream.read_buf(&mut self.received) => {
                    if read? == 0 {
                        return Ok(());
                    }
                    self.received.clear();
                }
                _ = keep_alive.tick() => {
                    self.send(ProtocolState::Game, &ClientboundKeepAlivePacket { id: 1 }).await?;
                }
                _ = chat.tick() => {
                    let content = "\"Have fun\"".to_owned();
                    self.send(ProtocolState::Game, &ClientboundSystemChatPacket { content, overlay: true }).await?;
                }
            }
        }
    }

    /// Everything until the configuration. `false` if somebody only asked for the status.
    pub async fn log_in(&mut self) -> Result<bool> {
        self.stream.set_nodelay(true)?;
        let intention = ClientIntentionPacket::deserialize(&mut self.read().await?.data)?;
        if intention.intent == HandshakeIntent::Status {
            self.tell_status().await?;
            return Ok(false);
        }
        self.name = ServerboundLoginHelloPacket::deserialize(&mut self.read().await?.data)?.username;
        self.count.fetch_add(1, Ordering::Relaxed);
        self.misbehave(ProtocolState::Login).await?;
        self.send(ProtocolState::Login, &ClientboundSetupCompressionPacket { threshold: 256 }).await?;
        let finished = ClientboundLoginFinishedPacket {
            profile_id: Uuid::new_v4(),
            username: self.name.clone(),
            properties: Vec::new(),
            session_id: Uuid::new_v4(),
            options: ConnectionOptions(ConnectionOptions::COMPRESSION),
        };
        self.send(ProtocolState::Login, &finished).await?;
        self.read().await?;
        // Both sides use the options right after these two packets
        self.codec.enable_compression(256);
        Ok(true)
    }

    async fn tell_status(&mut self) -> Result<()> {
        self.read().await?;
        let status = serde_json::json!({
            "version": { "name": "test", "protocol": PROTOCOL_VERSION },
            "players": { "max": 20, "online": 0 },
            "description": "Test",
        });
        let data = status.as_object().cloned().context("it is an object")?;
        self.send(ProtocolState::Status, &ClientboundStatusResponsePacket { data }).await?;
        let ping = self.read().await?;
        Ok(self.stream.write_all(&self.codec.encode(&ping)?).await?)
    }

    pub async fn configure(&mut self) -> Result<()> {
        self.misbehave(ProtocolState::Configuration).await?;
        // Without data it is that of the game
        let plains = RegistryEntry { id: "minecraft:plains".to_owned(), data: None };
        for (registry, entry) in [("dimension_type", self.overworld.clone()), ("worldgen/biome", plains)] {
            let entries = vec![entry];
            let registry_id = format!("minecraft:{registry}");
            self.send(ProtocolState::Configuration, &ClientboundRegistryDataPacket { registry_id, entries }).await?;
        }
        self.send(ProtocolState::Configuration, &ClientboundFinishConfigurationPacket).await?;
        self.until_configured().await
    }

    /// Waits for the answer to the end of the configuration, which has no content. Everything before it does.
    pub async fn until_configured(&mut self) -> Result<()> {
        while !self.read().await?.data.is_empty() {}
        Ok(())
    }

    /// Puts the player into the world, with chunks around them. The floor is at -48.
    pub async fn enter_world(&mut self, position: Vec3d) -> Result<()> {
        let game = ProtocolState::Game;
        let login = ClientboundLoginPacket {
            entity_id: 1,
            is_hardcore: false,
            world_names: vec!["minecraft:overworld".to_owned()],
            max_players: 20,
            view_distance: 4,
            simulation_distance: 4,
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
        self.place_at(position).await?;
        for chunk in (self.terrain)(position) {
            self.send(game, &chunk).await?;
        }
        Ok(())
    }

    /// Where the player is. The chunks still have to follow.
    pub async fn place_at(&mut self, position: Vec3d) -> Result<()> {
        let game = ProtocolState::Game;
        let (chunk_x, chunk_z) = (position.x.floor() as i32 >> 4, position.z.floor() as i32 >> 4);
        let position = ClientboundPlayerPositionPacket {
            id: 1,
            position,
            delta_movement: Vec3d::new(0.0, 0.0, 0.0),
            y_rot: 0.0,
            x_rot: 0.0,
            relatives: PositionFlags::new(0),
        };
        self.send(game, &position).await?;
        const LEVEL_CHUNKS_LOAD_START: u8 = 13;
        self.send(game, &ClientboundGameEventPacket { event: LEVEL_CHUNKS_LOAD_START, value: 0.0 }).await?;
        self.send(game, &ClientboundSetChunkCacheCenterPacket { chunk_x, chunk_z }).await
    }

    /// Does what the name asks for if it is about this state. Then the player can't go on.
    async fn misbehave(&mut self, state: ProtocolState) -> Result<()> {
        let Some(what) = self.name.strip_suffix(match state {
            ProtocolState::Login => "Login",
            ProtocolState::Configuration => "Config",
            _ => "Game",
        }) else {
            return Ok(());
        };
        match what {
            "Hang" => {
                // It could not tell whether they are still there
                self.count.fetch_sub(1, Ordering::Relaxed);
                self.name.clear();
                sleep(HANGS_FOR).await;
                bail!("they hung long enough");
            }
            "Close" => {}
            "Kick" if state == ProtocolState::Login => {
                self.send(state, &ClientboundLoginDisconnectPacket::new("\"Go away\"".to_owned())).await?;
                self.close().await?;
            }
            "Kick" => {
                self.send(state, &ClientboundDisconnectPacket { reason: "\"Go away\"".to_owned() }).await?;
                self.close().await?;
            }
            "Garbage" => loop {
                let garbage: [u8; 1024] = std::array::from_fn(|_| rand::thread_rng().gen());
                self.stream.write_all(&garbage).await?;
            },
            // Frames that are right, but nothing in them is
            "Nonsense" => loop {
                let id = rand::thread_rng().gen_range(0..140);
                let length = rand::thread_rng().gen_range(0..100);
                let data: Vec<u8> = (0..length).map(|_| rand::thread_rng().gen_range(0..16)).collect();
                let bytes = self.codec.encode(&RawPacket::new(id, data.into()))?;
                self.stream.write_all(&bytes).await?;
            },
            _ => return Ok(()),
        }
        bail!("{} got what they wanted", self.name)
    }

    /// Lets the player read everything before the connection is gone. Without this, bytes that nobody read
    /// here reset the connection, and Windows then forgets what the player has not read yet.
    async fn close(&mut self) -> Result<()> {
        self.stream.shutdown().await?;
        let leaves = async { while matches!(self.stream.read_buf(&mut self.received).await, Ok(1..)) {} };
        Ok(timeout(Duration::from_secs(10), leaves).await?)
    }

    pub async fn read(&mut self) -> Result<RawPacket> {
        loop {
            if let Some(packet) = self.codec.decode(&mut self.received)? {
                return Ok(packet);
            }
            if self.stream.read_buf(&mut self.received).await? == 0 {
                bail!("the player left");
            }
        }
    }

    pub async fn send<P: MinecraftPacket>(&mut self, state: ProtocolState, packet: &P) -> Result<()> {
        let registry = MINECRAFT_CODEC.get_registry(state).context("every state has packets")?;
        let id = registry.get_clientbound_id::<P>().context("the packet isn't in this state")?;
        let mut data = BytesMut::new();
        packet.serialize(&mut data);
        let bytes = self.codec.encode(&RawPacket::new(id, data.freeze()))?;
        Ok(self.stream.write_all(&bytes).await?)
    }
}

/// Everything that somebody at this position sees
pub fn chunks_around(position: Vec3d) -> impl Iterator<Item = ClientboundLevelChunkWithLightPacket> {
    let [center_x, center_z] = [position.x, position.z].map(|it| it.floor() as i32 >> 4);
    (-4..=4).flat_map(move |x| (-4..=4).map(move |z| chunk(center_x + x, center_z + z)))
}

/// Stone at the bottom and air above it
fn chunk(x: i32, z: i32) -> ClientboundLevelChunkWithLightPacket {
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
