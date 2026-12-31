//! Geyser session - represents a connected Bedrock client
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java
//!
//! This is one of the largest files in Geyser (~3000 lines). The Rust version
//! uses composition and splits functionality across multiple modules.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use bedrock_protocol_rs::packet::{CommandEnumData, InputMode, UpdateSoftEnumPacket};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use bedrock_protocol_rs::Connection;
use geyserite_protocol_java::packets::serverbound::{
    PlayerState, ServerboundAttackPacket, ServerboundClientTickEndPacket, ServerboundInteractPacket,
    ServerboundMoveVehiclePacket, ServerboundPaddleBoatPacket, ServerboundPlayerAbilitiesPacket,
    ServerboundPlayerActionPacket, ServerboundPlayerCommandPacket, ServerboundPlayerLoadedPacket,
    ServerboundPunchPacket, ServerboundSpectatorActionPacket,
};
use geyserite_protocol_java::packets::Statistic;
use parking_lot::{Mutex, MutexGuard, RwLock};
use std::sync::Weak;
use tokio::task::AbortHandle;
use uuid::Uuid;

use geyserite_api::RemoteServer;
use geyserite_protocol_java::packets::clientbound::ServerLinkEntry;
use geyserite_protocol_java::packets::serverbound::{
    Hand, ServerboundChatCommandSignedPacket, ServerboundClientInformationPacket,
};

use super::cache::tags::{DialogTag, Tag};
use super::cache::{
    AdvancementsCache, BlockBreakHandler, BookEditCache, BossBarCache, BundleCache, ChunkCache, ComponentCache,
    CustomBiomeCache, EntityCache, EntityEffectCache, FormCache, JavaRegistryTagCache, LodestoneCache, PistonCache,
    PreferencesCache, SkullCache, StructureBlockCache, WaypointCache, WorldBorder, WorldCache,
};
use super::command_names::{CommandNames, SharedCommandNames};
use super::dialog::{BuiltInDialog, Dialog, DialogManager};
use super::inventory::InventoryState;
use super::movement::MovementState;
use super::waiting_budget::Share;
use crate::entity::class::Cx;
use crate::entity::spectate::SpectateMode;
use crate::entity::vehicle::{VehicleController, VehicleKind};
use crate::entity::{Entity, EntityBase, EntityFlag, JavaEntityType, SessionPlayerEntity, Vec3f};
use crate::erosion::{self, Erosion};
use crate::extras::Extras;
use crate::geyser::Geyser;
use crate::inventory::{InventoryHolderRef, PlayerInventory, RecipeCache};
use crate::level::game_rule_handler::GameRuleHandler;
use crate::network::api::GeyserNetwork;
use crate::network::outbox::LargePacket;
use crate::network::{DownstreamSession, UpstreamSession};
use crate::origin::{Origin, Shift};
use crate::registry::java::JavaRegistryProvider;
use crate::registry::populator::PALETTES;
use crate::registry::{ItemMappings, ItemRegistries};
use crate::scoreboard::Scoreboard;
use crate::telemetry::SessionTelemetry;
use crate::text::{GeyserLocale, LanguageOfPlayer};
use crate::translator::inventory::InventoryTranslatorRegistry;
use crate::util::byte_store::StoredBytes;
use crate::util::inventory_utils::LAST_RECIPE_NET_ID;

/// The camera of the rider of a happy ghast
///
/// Ported from: `HappyGhastVehicleComponent`
fn set_camera_distance(player: &EntityBase, distance: f32, ghast_distance: f32) {
    player.set_entity_data(entity_data_id::SEAT_THIRD_PERSON_CAMERA_RADIUS, EntityDataValue::Float(distance));
    let smoothing = EntityDataValue::Float(ghast_distance * 0.75);
    player.set_entity_data(entity_data_id::SEAT_CAMERA_RELAX_DISTANCE_SMOOTHING, smoothing);
    player.set_entity_data(entity_data_id::CONTROLLING_RIDER_SEAT_INDEX, EntityDataValue::Byte(0));
}

/// Counter for generating unique session IDs
static SESSION_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Reference to an entity - either the session player or a cached entity
///
/// This enum is returned by `GeyserSession::get_entity_by_java_id()` to handle
/// the session player specially. The session player is not stored in the entity
/// cache, so we need to check for it separately.
///
/// Ported from: EntityCache.getEntityByJavaId() special handling
/// Reference: upstream/GeyserMC/Geyser/.../EntityCache.java lines 131-136
pub enum EntityRef<'a> {
    /// Reference to the session player entity (the local player)
    SessionPlayer(&'a SessionPlayerEntity),
    /// Reference to a cached entity (other players, mobs, etc.)
    Cached(Arc<dyn Entity>),
}

impl<'a> EntityRef<'a> {
    pub fn is_session_player(&self) -> bool {
        matches!(self, EntityRef::SessionPlayer(_))
    }

    /// The entity, if it isn't the player of the session
    pub fn as_cached(&self) -> Option<&Arc<dyn Entity>> {
        match self {
            EntityRef::SessionPlayer(_) => None,
            EntityRef::Cached(entity) => Some(entity),
        }
    }

    pub fn as_entity(&self) -> &(dyn Entity + 'a) {
        match self {
            EntityRef::SessionPlayer(player) => *player,
            EntityRef::Cached(entity) => entity.as_ref(),
        }
    }

    pub fn cx<'b>(&'b self, session: &'b GeyserSession) -> Cx<'b> {
        Cx::new(session, self.as_entity())
    }

    /// Where Bedrock has the entity. The player is already at the target of a teleport.
    pub fn bedrock_position(&self, session: &GeyserSession) -> Vec3f {
        self.cx(session).bedrock_position()
    }
}

impl<'a> std::ops::Deref for EntityRef<'a> {
    type Target = dyn Entity + 'a;

    fn deref(&self) -> &Self::Target {
        self.as_entity()
    }
}

/// Clients since 26.50 need this before the start of the game. Java's jigsaws aren't sent, so all the
/// lists are empty.
fn no_jigsaw_structures() -> Vec<u8> {
    use valence_nbt::{Compound, List, Value};

    let lists = ["processors", "template_pools", "jigsaws", "structure_sets"];
    let tag: Compound = lists.map(|name| (name.to_string(), Value::List(List::End))).into_iter().collect();
    crate::registry::populator::network_nbt::to_network_nbt(&tag)
}

/// What to do when the client answers a [`GeyserSession::send_network_latency_stack_packet`]
type LatencyPing = Box<dyn FnOnce(&GeyserSession) + Send + Sync>;

/// Represents a connected Bedrock client
///
/// This is the main bridge between the Bedrock client and Java server.
/// Each field that needs interior mutability uses fine-grained locking
/// to maximize concurrency.
///
/// Based on Java's GeyserSession which has:
/// - upstream: UpstreamSession (Bedrock client connection)
/// - downstream: DownstreamSession (Java server connection, to be added)
/// - Various caches for entities, chunks, inventory, etc.
pub struct GeyserSession {
    /// Tells sessions apart. No entity id: the client knows its player by `player_entity().geyser_id()`
    session_id: u64,
    /// Weak reference to self for use in scheduled tasks
    ///
    /// This is set after the Arc<GeyserSession> is created and allows
    /// scheduled tasks to obtain a strong reference when needed.
    self_ref: RwLock<Option<Weak<GeyserSession>>>,
    /// The player's UUID (assigned after Java login)
    uuid: RwLock<Option<Uuid>>,
    /// The player's Xbox UID
    xuid: RwLock<Option<String>>,
    /// Authentication chain data from login (identity, Xbox auth status)
    auth_chain_data: RwLock<Option<crate::auth::AuthChainData>>,
    /// Client data from login (device info), without the skin
    client_data: RwLock<Option<crate::auth::ClientData>>,
    /// The skin from the login, until the player is logged in on the Java server
    login_skin: Mutex<Option<Box<crate::auth::SkinData>>>,
    /// The client data as the player signed it, which only the upload of the skin needs. It has the skin in it.
    client_data_jwt: Mutex<Option<StoredBytes>>,
    /// Keeps the texts of Minecraft in the language of the player
    language: RwLock<Option<Arc<LanguageOfPlayer>>>,
    pub(super) language_loading: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// Waits for the player to spawn, see [`Self::send_floodgate_skin`]
    pending_floodgate_skin: Mutex<Option<crate::skin::ConvertedSkin>>,

    /// The upstream connection to the Bedrock client
    /// Based on Java's `private final UpstreamSession upstream;`
    upstream: RwLock<UpstreamSession>,

    // Connection state
    /// Whether the session is closed
    pub(super) closed: AtomicBool,
    telemetry: SessionTelemetry,
    /// Whether the session is about to be closed, so that this happens only once
    pub(super) disconnecting: AtomicBool,
    /// Whether the player has spawned in the world
    spawned: AtomicBool,
    /// Whether the player is logged into the Java server
    logged_in: AtomicBool,
    /// Whether the session is currently logging in
    logging_in: AtomicBool,
    /// Whether resource-pack negotiation permits Bedrock vibrant visuals.
    allow_vibrant_visuals: AtomicBool,

    /// The downstream connection to the Java server
    /// Based on Java's `private DownstreamSession downstream;`
    /// Set to Some after connecting to the Java server
    pub(super) downstream: RwLock<Option<DownstreamSession>>,
    pub(crate) remote_server: RwLock<RemoteServer>,
    pub(super) java_profile: RwLock<Option<Arc<super::lifecycle::JavaProfile>>>,
    /// Calls [`Self::tick`] while the session is on a server, or on its way there
    tick_task: Mutex<Option<AbortHandle>>,

    /// Client render distance (chunk radius)
    client_render_distance: AtomicI32,
    /// Server render distance
    server_render_distance: AtomicI32,

    // Player abilities (from Java's ClientboundPlayerAbilitiesPacket)
    /// Whether the player can fly
    can_fly: AtomicBool,
    /// Whether the player is currently flying
    flying: AtomicBool,
    /// Whether in creative mode (instant break)
    instabuild: AtomicBool,
    /// Flying speed, 0 until the server tells it
    fly_speed: RwLock<f32>,
    /// Walking speed, 0 until the server tells it
    walk_speed: RwLock<f32>,
    /// Game mode (0=survival, 1=creative, 2=adventure, 3=spectator)
    game_mode: AtomicU32,
    /// OP permission level (0-4)
    op_permission_level: AtomicI32,
    /// Whether we've sent the StartGame packet to the Bedrock client
    /// Based on Java's `sentSpawnPacket`
    sent_spawn_packet: AtomicBool,
    /// Reduced debug info mode (from Java server)
    reduced_debug_info: AtomicBool,

    // Ticking state (from Java's tick-related fields)
    /// Tick rate (default 20.0 ticks per second)
    tick_rate: RwLock<f32>,
    /// Whether the world tick is frozen
    ticking_frozen: AtomicBool,
    /// Step ticks - number of ticks to proceed when frozen
    step_ticks: AtomicI32,

    // Animation timing (from Java's BedrockAnimateTranslator requirements)
    /// Current server tick count
    ticks: AtomicU64,
    /// The number of ticks that have elapsed since the start of this session according to the
    /// Bedrock client itself (`PlayerAuthInputPacket.tick`), distinct from [`Self::ticks`] (this
    /// port's own server-side tick counter).
    ///
    /// Ported from: `GeyserSession.clientTicks`.
    client_ticks: AtomicU64,
    /// Tick when player last hit air (missed swing)
    last_air_hit_tick: AtomicU64,

    // Combat state (for cooldown display)
    /// Attack speed from player attributes (default 4.0)
    /// Based on Java's `private double attackSpeed`
    attack_speed: RwLock<f64>,
    /// Timestamp when the player last hit something (for cooldown tracking)
    /// Based on Java's `private long lastHitTime`
    last_hit_time: Mutex<Option<tokio::time::Instant>>,
    /// Whether the attack cooldown indicator currently needs a `CLEAR`/`non` reset sent once
    /// the cooldown finishes, so `tick_cooldown` only clears it once instead of every tick.
    /// Based on Java's `private boolean needAttackCooldownClear`.
    need_attack_cooldown_clear: AtomicBool,
    /// Whether Geyser's integrated resource pack is active for this session, so the cooldown
    /// (and other integrated-pack-aware UI) renders via `send_json_ui_data` instead of title
    /// packets. Set once during resource pack negotiation.
    /// Based on Java's `@Setter @Accessors(fluent = true) private boolean integratedPackActive`.
    integrated_pack_active: AtomicBool,
    /// Whether the player's own fishing bobber is currently in the world.
    /// Ported from Java `GeyserSession.hasFishingRodCast`; custom item predicates query it.
    has_fishing_rod_cast: AtomicBool,
    /// Java IDs of fishing hooks owned by the local player. A server can remove another
    /// player's hook while ours remains cast, so a bare boolean is insufficient for despawn.
    local_fishing_hook_ids: RwLock<HashSet<i32>>,

    // Block interaction state
    /// Sequence number for block break actions (ServerboundPlayerActionPacket)
    block_break_sequence: AtomicI32,

    // Inventory state
    /// Currently selected hotbar slot (0-8)
    /// Based on Java's PlayerInventory.heldItemSlot
    held_item_slot: AtomicI32,

    // Player entity
    /// The player entity for this session (Geyser ID 1)
    /// Based on Java's `private final SessionPlayerEntity playerEntity;`
    /// Shared with what extensions know of the player
    player_entity: Arc<SessionPlayerEntity>,

    /// The entity currently being spectated via a server-sent `ClientboundSetCameraPacket`
    /// (`None` when not spectating). Based on Java's `GeyserSession.spectatedEntity`
    /// (`@Nullable Entity`).
    ///
    /// Ported from: GeyserMC/Geyser@15559c6ad ("Add support for spectating entities on
    /// Bedrock"). See `crate::entity::spectate::EntitySpectateHelper`.
    spectated_entity: RwLock<Option<Arc<dyn Entity>>>,

    /// Which Bedrock camera view (first-person / third-person back / third-person front) is
    /// currently applied while spectating `spectated_entity`. Meaningless when
    /// `spectated_entity` is `None`; reset to `FirstPerson` whenever spectating starts or stops.
    /// Based on Java's `GeyserSession.spectateMode` (`EntitySpectateHelper.SpectateMode`).
    spectate_mode: RwLock<SpectateMode>,

    /// Last chunk position (chunk coordinates, not block coordinates)
    /// Used for sending NetworkChunkPublisherUpdatePacket
    last_chunk_position: RwLock<Option<(i32, i32)>>,

    // Caches - each with its own lock for fine-grained concurrency
    /// Chunk cache
    chunk_cache: RwLock<ChunkCache>,
    /// Entity cache
    entity_cache: RwLock<EntityCache>,
    /// Entity effect cache (potion effects on the player)
    /// Based on Java's `private final EntityEffectCache effectCache = new EntityEffectCache();`
    effect_cache: RwLock<EntityEffectCache>,
    /// World cache (title times, difficulty, etc.)
    world_cache: WorldCache,
    /// Block break handler - tracks the position/state of the block currently being broken.
    ///
    /// Ported from Java's `private final BlockBreakHandler blockBreakHandler;`. Now wired to
    /// real Bedrock `PlayerAuthInputPacket` data: `network/handler.rs`'s
    /// `handle_player_auth_input` calls `handle_player_auth_input_packet` on every packet
    /// (matching `BedrockPlayerAuthInputTranslator.translate()`'s exact call site/ordering), so
    /// `current_block_pos()` reflects a real in-progress break whenever one exists - it is only
    /// `None` when the player genuinely isn't breaking a block, matching Java. See
    /// `crate::session::cache::block_break` for the full `handleBlockBreakActions` port.
    block_break_handler: BlockBreakHandler,
    /// World border cache
    world_border: WorldBorder,
    /// The registries and tags that the server sent
    java_registry_cache: JavaRegistryTagCache,
    /// How often the server has started a configuration
    reconfig_count: AtomicU32,
    /// How many packets couldn't be translated
    translator_failures: AtomicU32,
    /// Boss bar cache
    boss_bar_cache: BossBarCache,
    extras: Extras,
    /// Objectives and teams. The entity cache can be locked while this is, but not the other way.
    scoreboard: Mutex<Scoreboard>,

    /// What `has_permission` allows without the commands, which tests don't load
    #[cfg(test)]
    pub(crate) permissions_for_test: Mutex<HashSet<&'static str>>,
    /// The state of a connection that isn't there
    #[cfg(test)]
    pub(crate) java_state_for_test: Mutex<geyserite_protocol_java::ProtocolState>,
    /// Everything that was sent to the Bedrock client
    #[cfg(test)]
    pub(crate) sent_packets: Mutex<Vec<bytes::Bytes>>,
    /// Advancements cache
    advancements_cache: AdvancementsCache,

    /// How long the texts of all text displays are together
    text_display_size: Arc<AtomicUsize>,
    game_rule_handler: GameRuleHandler,
    /// Structure block cache
    structure_block_cache: RwLock<StructureBlockCache>,
    /// Book edit cache for rate-limiting book updates
    book_edit_cache: BookEditCache,
    /// Preferences cache for client settings
    preferences_cache: RwLock<PreferencesCache>,
    /// Only there with `extras.fix-distance-jitter` or `extras.show-tall-worlds`
    origin: OnceLock<Box<Origin>>,
    /// Whether items show their debug info, like F3+H on Java
    advanced_tooltips: AtomicBool,
    component_cache: RwLock<ComponentCache>,
    /// Bedrock biomes for the Java biomes that extensions defined some for
    custom_biome_cache: CustomBiomeCache,
    /// Skull cache for custom player head entities
    skull_cache: RwLock<SkullCache>,
    /// Bundle cache for managing bundle item contents
    pub(super) bundle_cache: RwLock<BundleCache>,
    /// Piston cache for managing piston animations and player collisions
    piston_cache: RwLock<PistonCache>,
    /// The ids of the item frames by their position, see `item_frame_at`
    item_frame_cache: RwLock<HashMap<(i32, i32, i32), u64>>,
    /// Lodestone cache for compass tracking
    lodestone_cache: RwLock<LodestoneCache>,
    /// Form cache for managing forms and their response handlers
    form_cache: FormCache,
    pub(super) camera: Mutex<super::camera::GeyserCameraData>,
    /// Who keeps the player from moving, see [`geyserite_api::EntityData::lock_movement`]
    pub(super) movement_lock_owners: Mutex<HashSet<Uuid>>,
    /// Recipe cache for storing Java→Bedrock recipe mappings
    /// Based on Java's recipe management across GeyserSession
    recipe_cache: RecipeCache,
    /// The commands of the server, and those that need permissions
    command_names: RwLock<[SharedCommandNames; 2]>,
    /// Worlds of the Java server.
    ///
    /// Ported from: `GeyserSession.levels`.
    levels: RwLock<Vec<String>>,

    // ==================== Inventory System ====================
    /// Player inventory (always present)
    /// Based on Java's `private final PlayerInventory playerInventory;`
    player_inventory: RwLock<PlayerInventory>,
    /// The inventory that is open, which may be the player's own
    ///
    /// Ported from: `GeyserSession.inventoryHolder`
    pub(super) current_inventory: RwLock<Option<InventoryHolderRef>>,
    pub(super) inventory_state: InventoryState,
    /// Whether clicks of the client are answered by the server with a state id.
    ///
    /// Ported from: `GeyserSession.emulatePost1_16Logic`
    pub(super) emulate_post_1_16_logic: AtomicBool,
    /// Whether to work around that the server is Minecraft Java 1.13 or older
    emulate_post_1_13_logic: AtomicBool,
    /// Whether the server is Minecraft Java 1.18 or newer. ViaVersion hides that from us.
    emulate_post_1_18_logic: AtomicBool,
    /// The written book the player used last. If the server opens it, Bedrock already did.
    ///
    /// Ported from: `GeyserSession.currentBook`
    current_book: Mutex<Option<Box<bedrock_protocol_rs::packet::ItemData>>>,
    /// Whether we're in the process of closing an inventory (waiting for client ack)
    /// Based on Java's `private boolean closingInventory;`
    closing_inventory: AtomicBool,
    /// The pending/current Bedrock inventory ID
    /// Based on Java's `private int pendingOrCurrentBedrockInventoryId = -1;`
    pending_bedrock_inventory_id: AtomicI32,
    /// Inventory translator registry (shared across all sessions)
    inventory_translator_registry: Arc<InventoryTranslatorRegistry>,

    /// Server links (URLs provided by the Java server)
    server_links: RwLock<Vec<ServerLinkEntry>>,

    /// Geyser IDs of firework rocket entities currently boosting the local player via elytra
    /// gliding.
    ///
    /// Ported from: `GeyserSession.attachedFireworkRockets` (a `CopyOnWriteArrayList<Long>` in
    /// Java). In practice this only ever holds 0 or 1 entries - see
    /// [`Self::set_firework_player_gliding`]'s doc comment.
    attached_firework_rockets: RwLock<Vec<u64>>,

    /// Player statistics
    statistics: RwLock<HashMap<Statistic, i32>>,
    /// Whether the player is waiting for statistics (stats menu open)
    waiting_for_statistics: AtomicBool,
    /// Whether the player has accepted the code of conduct
    accepted_code_of_conduct: AtomicBool,

    // ==================== Recipe System ====================
    /// Last recipe network ID (incremented for each recipe sent)
    last_recipe_net_id: AtomicI32,
    /// Next Bedrock item network ID. Java starts this counter at 2 and uses it for dynamic
    /// item-like UI entries such as enchanting options.
    item_net_id: AtomicI32,
    /// Whether using old smithing table (pre-1.20 style, no templates)
    old_smithing_table: AtomicBool,
    /// Generation counter used to "cancel" a previously-scheduled container-output recipe check.
    ///
    /// Ported from the effect of Java's `session.getContainerOutputFuture()` field, which
    /// `JavaContainerSetSlotTranslator.updateCraftingGrid`/`updateSmithingTableOutput` cancel
    /// (`future.cancel(false)`) before scheduling a new delayed check, so only the most recent
    /// slot update's check actually runs. `GeyserSession::schedule_in_event_loop` has no
    /// cancelable handle (`tokio::spawn`'s `JoinHandle` isn't tracked), so instead each new
    /// check increments this counter and captures the resulting value; when the check's delay
    /// elapses, it only runs its effect if the counter still matches - i.e. no newer check has
    /// superseded it. See [`GeyserSession::schedule_container_output_check`].
    pub(super) container_output_generation: AtomicU64,

    // ==================== Experimental Features ====================
    /// Whether the server is using experimental minecart logic
    /// Based on Java's minecart_improvements feature flag
    using_experimental_minecart_logic: AtomicBool,

    // ==================== Cookie System ====================
    /// Cookie storage (key -> payload)
    /// Based on Java's `private final Map<String, byte[]> cookies = new HashMap<>();`
    pub(super) cookies: RwLock<HashMap<String, Vec<u8>>>,

    // ==================== Dialog System ====================
    /// Dialog manager for server-side dialogs
    /// Based on Java's `private final DialogManager dialogManager = new DialogManager(this);`
    dialog_manager: DialogManager,

    // ==================== Latency Ping Cache ====================
    /// A cache of callbacks from ClientboundKeepAlivePackets or ClientboundPingPackets
    /// that have been sent to the Bedrock client, but haven't been returned to the server.
    /// Based on Java's `private final Queue<Runnable> latencyPingCache = new ConcurrentLinkedQueue<>();`
    /// (Changed from Queue<Long> to Queue<Runnable> in upstream commit 531221321)
    /// Only used if forward_player_ping config is enabled.
    latency_ping_cache: RwLock<std::collections::VecDeque<LatencyPing>>,

    // ==================== Queued Immediately Packets ====================
    /// Queued packets to be sent immediately at the end of each tick.
    /// Based on Java's `private final List<BedrockPacket> queuedImmediatelyPackets = new ArrayList<>();`
    /// Added in upstream commit 192c7551f for entity lerping.
    /// Packets are stored as serialized bytes ready to send.
    queued_immediately_packets: RwLock<Vec<bytes::Bytes>>,

    // ==================== Waypoint System ====================
    /// Waypoint cache for tracked waypoint markers
    /// Based on Java's `private final WaypointCache waypointCache = new WaypointCache(this);`
    waypoint_cache: RwLock<WaypointCache>,

    network: GeyserNetwork,

    // ==================== Dimension/World State ====================
    /// See `world.rs`
    pub(super) world: RwLock<super::world::WorldState>,

    // ==================== Item Mappings ====================
    /// For each of the palettes, as the version of the client is only known after its login
    item_mappings: [OnceLock<Arc<ItemMappings>>; PALETTES.len()],

    erosion: Erosion,
    pub(super) event_loop: super::event_loop::EventLoop,

    // ==================== Player State ====================
    pub(super) movement: MovementState,
    /// Whether the player is sneaking
    /// Based on Java's `private boolean sneaking;`
    sneaking: AtomicBool,
    /// Whether the player is sprinting
    /// Based on Java's `private boolean sprinting;`
    sprinting: AtomicBool,
    /// Whether steering left (boat/horse)
    steering_left: AtomicBool,
    /// Whether steering right (boat/horse)
    steering_right: AtomicBool,
    /// Whether the player is in a client-predicted vehicle (boat, horse, etc.)
    ///
    /// Ported from: Java's GeyserSession.isInClientPredictedVehicle()
    /// When true, the client handles movement/steering locally and sends updates to server.
    in_client_predicted_vehicle: AtomicBool,
    /// The live equivalent of Java entities' `VehicleComponent` fields. Rust
    /// spawns generic cached entities, so the mounted component belongs to the
    /// session rather than a deleted per-species entity subclass.
    pub(super) mounted_vehicle: RwLock<Option<Box<VehicleController>>>,
    /// Whether we should send sneak packet to dismount
    should_send_sneak: AtomicBool,
    /// Abort handle for the scheduled vehicle remount check
    ///
    /// When the player tries to dismount, we schedule a check after 1 second
    /// to see if the server acknowledged the dismount. If not, we re-mount.
    mount_vehicle_abort: RwLock<Option<AbortHandle>>,
    /// Currently mouseover entity (Geyser ID of entity being looked at)
    mouseover_entity: RwLock<Option<u64>>,
    // ==================== Block Interaction State ====================
    /// Position of the last block the player tried to place
    /// Based on Java's `private Vector3i lastBlockPlacePosition;`
    last_block_place_position: RwLock<Option<(i32, i32, i32)>>,
    /// Java item ID of the last block placed
    /// Based on Java's `private BlockItem lastBlockPlaced;`
    last_block_placed_item_id: RwLock<Option<i32>>,
    /// Whether the player is currently interacting with a block
    /// Based on Java's `private boolean interacting;`
    interacting: AtomicBool,
    /// Position of the last block the player interacted with
    /// Based on Java's `private Vector3i lastInteractionBlockPosition = Vector3i.ZERO;`
    last_interaction_block_position: RwLock<(i32, i32, i32)>,
    /// Face of the last interacted block, or -1 before the first interaction.
    last_interaction_block_face: AtomicI32,
    /// Position of the player when they last interacted
    /// Based on Java's `private Vector3f lastInteractionPlayerPosition = Vector3f.ZERO;`
    last_interaction_player_position: RwLock<(f32, f32, f32)>,
    /// Time of the last interaction (used to fix right-click spam bug)
    /// Based on Java's `private long lastInteractionTime;`
    last_interaction_time: Mutex<Option<tokio::time::Instant>>,
    /// Whether the player intended to place a bucket
    /// Based on Java's `private boolean placedBucket;`
    placed_bucket: AtomicBool,
    /// Whether the player is dropping a book from a lectern
    /// Set when the player clicks on a lectern with a book in creative mode
    /// to take the book out. Cleared after the action is processed.
    /// Based on Java's `private boolean droppingLecternBook;`
    dropping_lectern_book: AtomicBool,
    /// Position of the last lower door block that was manually updated
    /// Used to prevent double updates when the upper door half triggers
    /// a manual update of the lower half (Bedrock client workaround).
    /// Based on Java's `private Vector3i lastLowerDoorPosition;`
    last_lower_door_position: RwLock<Option<(i32, i32, i32)>>,
    pub(super) chunk_batches: Mutex<super::slow_client::ChunkBatches>,

    // ==================== Teleport Confirmation ====================

    // ==================== Debug/Capture ====================
    /// Packet recorder for debugging (optional, feature-gated)
    #[cfg(feature = "packet-capture")]
    packet_recorder: RwLock<Option<Arc<geyserite_debug::PacketRecorder>>>,
    /// What was sent to the Java server, as tests have no connection to one
    #[cfg(test)]
    pub(crate) sent_java_packets: Mutex<Vec<(i32, bytes::Bytes)>>,
    /// Makes something panic while the session ends
    #[cfg(test)]
    pub(crate) panics_at_the_end: AtomicBool,
}

/// How often the sections are forgotten that nobody reads, which is every 5 seconds normally
const TICKS_UNTIL_CLEANUP: u64 = 100;
/// How often the components of items are stored that didn't change since the last time
const TICKS_UNTIL_ITEMS_ARE_STORED: u64 = 20;

impl GeyserSession {
    /// Create a new session for a connecting Bedrock client
    ///
    /// Based on GeyserSession constructor in Java:
    /// `this.upstream = new UpstreamSession(bedrockServerSession);`
    pub fn new(
        connection: Connection,
        protocol_version: i32,
        inventory_translator_registry: Arc<InventoryTranslatorRegistry>,
    ) -> Self {
        let gameplay = Geyser::try_instance().map(|geyser| geyser.config().gameplay.clone()).unwrap_or_default();
        let config = Geyser::current_config();
        let origin = OnceLock::new();
        if let Some(it) = Origin::new(&config.extras) {
            origin.get_or_init(|| Box::new(it));
        }
        let extras = Extras::new(config);
        let share = Arc::new(Share::of_all());
        Self {
            session_id: SESSION_ID_COUNTER.fetch_add(1, Ordering::Relaxed),
            self_ref: RwLock::new(None),
            uuid: RwLock::new(None),
            xuid: RwLock::new(None),
            auth_chain_data: RwLock::new(None),
            client_data: RwLock::new(None),
            login_skin: Mutex::default(),
            client_data_jwt: Mutex::default(),
            language: RwLock::new(None),
            language_loading: Default::default(),
            pending_floodgate_skin: Mutex::new(None),
            upstream: RwLock::new(UpstreamSession::new(connection, protocol_version, share.clone())),
            downstream: RwLock::new(None),
            remote_server: RwLock::new(
                Geyser::try_instance().map(|geyser| geyser.config().remote.clone()).unwrap_or_default(),
            ),
            java_profile: RwLock::default(),
            tick_task: Mutex::default(),
            closed: AtomicBool::new(false),
            telemetry: SessionTelemetry::default(),
            disconnecting: AtomicBool::new(false),
            spawned: AtomicBool::new(false),
            logged_in: AtomicBool::new(false),
            logging_in: AtomicBool::new(false),
            allow_vibrant_visuals: AtomicBool::new(true),
            client_render_distance: AtomicI32::new(-1),
            server_render_distance: AtomicI32::new(-1),
            can_fly: AtomicBool::new(false),
            flying: AtomicBool::new(false),
            instabuild: AtomicBool::new(false),
            fly_speed: RwLock::default(),
            walk_speed: RwLock::default(),
            game_mode: AtomicU32::new(0), // Survival
            op_permission_level: AtomicI32::new(0),
            sent_spawn_packet: AtomicBool::new(false),
            reduced_debug_info: AtomicBool::new(false),
            tick_rate: RwLock::new(20.0),
            ticking_frozen: AtomicBool::new(false),
            step_ticks: AtomicI32::new(0),
            ticks: AtomicU64::new(0),
            client_ticks: AtomicU64::new(0),
            last_air_hit_tick: AtomicU64::new(0),
            attack_speed: RwLock::new(4.0), // Default attack speed
            last_hit_time: Mutex::default(),
            need_attack_cooldown_clear: AtomicBool::new(false),
            integrated_pack_active: AtomicBool::new(false),
            has_fishing_rod_cast: AtomicBool::new(false),
            local_fishing_hook_ids: RwLock::new(HashSet::new()),
            block_break_sequence: AtomicI32::new(0),
            held_item_slot: AtomicI32::new(0),
            player_entity: Arc::new(SessionPlayerEntity::new_default()),
            spectated_entity: RwLock::new(None),
            spectate_mode: RwLock::new(SpectateMode::FirstPerson),
            last_chunk_position: RwLock::new(None),
            chunk_cache: RwLock::new(ChunkCache::new()),
            entity_cache: RwLock::new(EntityCache::new()),
            effect_cache: RwLock::new(EntityEffectCache::new()),
            world_cache: WorldCache::new(),
            block_break_handler: BlockBreakHandler::new(),
            world_border: WorldBorder::new(),
            java_registry_cache: JavaRegistryTagCache::default(),
            reconfig_count: AtomicU32::new(0),
            translator_failures: AtomicU32::new(0),
            boss_bar_cache: BossBarCache::default(),
            extras,
            scoreboard: Mutex::new(Scoreboard::default()),
            #[cfg(test)]
            sent_packets: Mutex::default(),
            advancements_cache: AdvancementsCache::default(),
            text_display_size: Arc::default(),
            game_rule_handler: GameRuleHandler::default(),
            structure_block_cache: RwLock::new(StructureBlockCache::new()),
            book_edit_cache: BookEditCache::default(),
            preferences_cache: RwLock::new(PreferencesCache::new(&gameplay)),
            origin,
            advanced_tooltips: AtomicBool::new(false),
            component_cache: RwLock::new(ComponentCache::new()),
            custom_biome_cache: CustomBiomeCache::default(),
            skull_cache: RwLock::new(SkullCache::new(&gameplay)),
            bundle_cache: RwLock::new(BundleCache::new()),
            piston_cache: RwLock::new(PistonCache::new()),
            item_frame_cache: RwLock::default(),
            lodestone_cache: RwLock::new(LodestoneCache::new()),
            form_cache: FormCache::default(),
            camera: Mutex::default(),
            movement_lock_owners: Mutex::default(),
            recipe_cache: RecipeCache::new(),
            command_names: RwLock::default(),
            levels: RwLock::new(Vec::new()),
            player_inventory: RwLock::new(PlayerInventory::new()),
            current_inventory: RwLock::new(None),
            inventory_state: InventoryState::default(),
            emulate_post_1_13_logic: AtomicBool::new(true),
            emulate_post_1_16_logic: AtomicBool::new(true),
            emulate_post_1_18_logic: AtomicBool::new(true),
            current_book: Mutex::new(None),
            closing_inventory: AtomicBool::new(false),
            pending_bedrock_inventory_id: AtomicI32::new(-1),
            inventory_translator_registry,
            server_links: RwLock::new(Vec::new()),
            attached_firework_rockets: RwLock::new(Vec::new()),
            statistics: RwLock::new(HashMap::new()),
            waiting_for_statistics: AtomicBool::new(false),
            accepted_code_of_conduct: AtomicBool::new(false),
            // Java: `new AtomicInteger(InventoryUtils.LAST_RECIPE_NET_ID + 1)`. Net IDs 1-4 are
            // reserved for the fixed `CARTOGRAPHY_RECIPES` set (see
            // `translator/protocol/java/finish_configuration.rs`), so per-session dynamic
            // recipes start numbering from 5.
            last_recipe_net_id: AtomicI32::new(LAST_RECIPE_NET_ID + 1),
            item_net_id: AtomicI32::new(2),
            old_smithing_table: AtomicBool::new(false),
            container_output_generation: AtomicU64::new(0),
            using_experimental_minecart_logic: AtomicBool::new(false),
            cookies: RwLock::new(HashMap::new()),
            dialog_manager: DialogManager::default(),
            latency_ping_cache: RwLock::new(std::collections::VecDeque::new()),
            queued_immediately_packets: RwLock::new(Vec::new()),
            waypoint_cache: RwLock::new(WaypointCache::new()),
            network: GeyserNetwork::default(),
            world: RwLock::default(),
            item_mappings: Default::default(),
            erosion: Erosion::default(),
            event_loop: super::event_loop::EventLoop::new(share),
            movement: MovementState::default(),
            sneaking: AtomicBool::new(false),
            sprinting: AtomicBool::new(false),
            steering_left: AtomicBool::new(false),
            steering_right: AtomicBool::new(false),
            in_client_predicted_vehicle: AtomicBool::new(false),
            mounted_vehicle: RwLock::new(None),
            should_send_sneak: AtomicBool::new(false),
            mount_vehicle_abort: RwLock::new(None),
            mouseover_entity: RwLock::new(None),
            // Block interaction state
            last_block_place_position: RwLock::new(None),
            last_block_placed_item_id: RwLock::new(None),
            interacting: AtomicBool::new(false),
            last_interaction_block_position: RwLock::new((0, 0, 0)),
            last_interaction_block_face: AtomicI32::new(-1),
            last_interaction_player_position: RwLock::new((0.0, 0.0, 0.0)),
            last_interaction_time: Mutex::new(None),
            placed_bucket: AtomicBool::new(false),
            dropping_lectern_book: AtomicBool::new(false),
            last_lower_door_position: RwLock::new(None),
            chunk_batches: Default::default(),
            #[cfg(feature = "packet-capture")]
            packet_recorder: RwLock::new(None),
            #[cfg(test)]
            sent_java_packets: Default::default(),
            #[cfg(test)]
            panics_at_the_end: AtomicBool::new(false),
            #[cfg(test)]
            permissions_for_test: Default::default(),
            #[cfg(test)]
            java_state_for_test: Mutex::new(geyserite_protocol_java::ProtocolState::Game),
        }
    }

    #[cfg(test)]
    pub(crate) async fn for_test() -> Self {
        Self::on_connection_for_test(Connection::for_test().await)
    }

    /// A session of a client with this version, which packets are written and read for
    #[cfg(test)]
    pub(crate) async fn for_test_with(protocol: i32, game_version: &str) -> Self {
        let session = Self::for_test().await;
        session.upstream().write().set_protocol_version(protocol);
        session.upstream().write().update_codec(game_version);
        session
    }

    /// A session of a client that really is connected
    #[cfg(test)]
    pub(crate) fn on_connection_for_test(connection: Connection) -> Self {
        crate::registry::Registries::load();
        Geyser::init(crate::config::GeyserConfig::default(), None);
        Self::new(
            connection,
            crate::network::DEFAULT_BEDROCK_PROTOCOL,
            Arc::new(crate::translator::inventory::init_registry()),
        )
    }

    /// A session that can give out references to itself, which most handlers and timers need
    #[cfg(test)]
    pub(crate) async fn shared_for_test() -> Arc<Self> {
        Self::shared_for_test_on(Connection::for_test().await)
    }

    #[cfg(test)]
    pub(crate) fn shared_for_test_on(connection: Connection) -> Arc<Self> {
        let session = Arc::new(Self::on_connection_for_test(connection));
        session.set_self_ref(&session);
        session
    }

    /// The packets of one type that were sent to the client since the last call
    #[cfg(test)]
    pub(crate) fn take_sent<P: bedrock_protocol_rs::packet::VersionedPacket>(&self) -> Vec<P> {
        use bedrock_protocol_rs::types::VarIntWrite;

        let mut id = bytes::BytesMut::new();
        id.write_unsigned_var_int(P::packet_id());
        let mut sent = self.sent_packets.lock();
        let (taken, others): (Vec<_>, Vec<_>) =
            std::mem::take(&mut *sent).into_iter().partition(|packet| packet.starts_with(&id));
        *sent = others;
        let version = self.upstream.read().codec_version();
        taken
            .iter()
            .map(|packet| P::deserialize(&mut packet.slice(id.len()..), version).expect("it was just sent"))
            .collect()
    }

    /// Waits until a packet of this type is sent to the client. Returns the last one.
    #[cfg(test)]
    pub(crate) async fn wait_for_sent<P: bedrock_protocol_rs::packet::VersionedPacket>(&self) -> P {
        for _ in 0..200 {
            if let Some(packet) = self.take_sent::<P>().pop() {
                return packet;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("nothing was sent");
    }

    /// Tells sessions apart, not an entity id
    pub fn session_id(&self) -> u64 {
        self.session_id
    }

    /// Set the weak self reference
    ///
    /// This should be called after creating the Arc<GeyserSession> to enable
    /// scheduled tasks to obtain a strong reference when needed.
    pub fn set_self_ref(&self, arc: &Arc<GeyserSession>) {
        *self.self_ref.write() = Some(Arc::downgrade(arc));
    }

    /// Get a strong reference to self if available
    ///
    /// Returns None if the self reference hasn't been set or if the session
    /// has already been dropped (shouldn't happen in normal usage).
    pub fn get_arc(&self) -> Option<Arc<GeyserSession>> {
        self.self_ref.read().as_ref().and_then(Weak::upgrade)
    }

    pub(crate) fn weak(&self) -> Weak<GeyserSession> {
        self.self_ref.read().clone().unwrap_or_default()
    }

    /// Get the protocol version
    pub fn protocol_version(&self) -> i32 {
        self.upstream.read().protocol_version()
    }

    /// Set the player UUID after Java login
    pub fn set_uuid(&self, uuid: Uuid) {
        *self.uuid.write() = Some(uuid);
    }

    /// Set the Xbox UID
    pub fn set_xuid(&self, xuid: String) {
        *self.xuid.write() = Some(xuid);
    }

    /// The name on the Java server, `None` before the player is logged in there
    pub fn java_username(&self) -> Option<String> {
        // Until then the session has the name of the Bedrock account
        (!self.player_entity().base().uuid().is_nil()).then(|| self.username())
    }

    /// Set the username
    pub fn set_username(&self, username: String) {
        self.player_entity.set_username(username);
    }

    /// Get the username
    pub fn username(&self) -> String {
        self.player_entity.username()
    }

    /// Set auth chain data from login
    pub fn set_auth_chain_data(&self, mut data: crate::auth::AuthChainData) {
        let jwt = std::mem::take(&mut data.client_data_jwt);
        *self.client_data_jwt.lock() = (!jwt.is_empty()).then(|| StoredBytes::new(jwt.as_bytes()));
        drop(jwt);
        // Also update the shorthand fields
        if !data.identity.xuid.is_empty() {
            *self.xuid.write() = Some(data.identity.xuid.clone());
        }
        if !data.identity.display_name.is_empty() {
            self.set_username(data.identity.display_name.clone());
        }
        if !data.identity.uuid.is_nil() {
            *self.uuid.write() = Some(data.identity.uuid);
        }
        *self.auth_chain_data.write() = Some(data);
    }

    /// Get auth chain data
    pub fn auth_chain_data(&self) -> Option<crate::auth::AuthChainData> {
        self.auth_chain_data.read().clone()
    }

    /// Check if the player is Xbox authenticated
    pub fn is_xbox_authenticated(&self) -> bool {
        self.auth_chain_data.read().as_ref().map(|d| d.xbox_authed).unwrap_or(false)
    }

    /// Without loading the texts of the language
    #[cfg(test)]
    pub fn set_client_data_for_test(&self, data: crate::auth::ClientData) {
        self.input_cache().set_input_mode(InputMode::from_id(data.current_input_mode as i64).unwrap_or_default());
        *self.client_data.write() = Some(data);
    }

    /// Set client data from login
    pub fn set_client_data(&self, mut data: crate::auth::ClientData) {
        // Hundreds of kilobytes, and the rest of the data is read often
        let mut skin = std::mem::take(&mut data.skin);
        skin.animations = Vec::new();
        if skin.persona_skin {
            // Others can't be shown a character that was made in the game, only its cape
            skin.skin_data = Vec::new();
        }
        *self.login_skin.lock() = Some(Box::new(skin));
        self.input_cache().set_input_mode(InputMode::from_id(data.current_input_mode as i64).unwrap_or_default());
        *self.client_data.write() = Some(data);

        let locale = self.locale();
        GeyserLocale::load(&locale);
        let language = Arc::new(LanguageOfPlayer::new(&locale));
        *self.language.write() = Some(language.clone());
        if let Some(geyser) = Geyser::try_instance() {
            let loading = tokio::spawn(async move {
                // The player may leave before it is loaded
                let _language = language;
                crate::util::asset_utils::download_and_load_locale(geyser.config_folder(), &locale).await;
            });
            *self.language_loading.lock() = Some(loading);
        }
    }

    /// Waits until the texts of Minecraft are there in the language of the player, or can't be loaded
    pub(super) async fn wait_for_language(&self) {
        let loading = self.language_loading.lock().take();
        if let Some(loading) = loading {
            // A panic was reported already
            let _ = loading.await;
        }
    }

    /// The skin that the client brought. It is only there for the first who asks.
    pub fn take_login_skin(&self) -> Option<Box<crate::auth::SkinData>> {
        self.login_skin.lock().take()
    }

    /// Get client data, which has no skin
    pub fn client_data(&self) -> Option<crate::auth::ClientData> {
        self.client_data.read().clone()
    }

    /// Sets whether the client may enable Bedrock vibrant visuals during resource-pack loading.
    pub fn set_allow_vibrant_visuals(&self, allowed: bool) {
        self.allow_vibrant_visuals.store(allowed, Ordering::Release);
    }

    /// Returns the resource-pack event's vibrant-visuals policy for this session.
    pub fn allow_vibrant_visuals(&self) -> bool {
        self.allow_vibrant_visuals.load(Ordering::Acquire)
    }

    /// Get the device OS from client data
    pub fn device_os(&self) -> crate::auth::DeviceOS {
        self.client_data.read().as_ref().map(|d| d.device_os).unwrap_or_default()
    }

    /// The client data as the player signed it, until it is forgotten
    pub(crate) fn client_data_jwt(&self) -> Option<String> {
        let data = self.client_data_jwt.lock().as_ref()?.read()?;
        String::from_utf8(data.to_vec()).ok()
    }

    /// Drops what the client has proven its identity and its skin with. It's large, and nobody
    /// needs it once the player is logged in.
    ///
    /// Ported from: `session.setToken(null)` and `getClientData().setOriginalString(null)`
    pub fn forget_login_data(&self) {
        if let Some(login) = self.auth_chain_data.write().as_mut() {
            login.token = None;
            login.chain = Vec::new();
        }
        *self.client_data_jwt.lock() = None;
    }

    /// Sends the converted skin of this player to Floodgate, or once they have spawned if they
    /// haven't yet. Before that a proxy may have no server for them, and drop the message.
    pub fn send_floodgate_skin(&self, skin: crate::skin::ConvertedSkin) {
        if self.is_closed() {
            return;
        }
        // Stays locked, so that the player can't spawn unnoticed in between
        let mut pending = self.pending_floodgate_skin.lock();
        *pending = if self.is_spawned() {
            self.send_skin_message(&skin);
            None
        } else {
            Some(skin)
        };
    }

    /// Sends the skin that waited for the player to spawn.
    pub fn send_pending_floodgate_skin(&self) {
        let skin = self.pending_floodgate_skin.lock().take();
        if let Some(skin) = skin {
            self.send_skin_message(&skin);
        }
    }

    fn send_skin_message(&self, skin: &crate::skin::ConvertedSkin) {
        use crate::translator::protocol::java::custom_payload::channels;
        self.send_downstream_plugin_message(channels::SKIN, &skin.to_floodgate_payload());
    }

    /// The version of the Bedrock client, as it calls itself
    pub fn bedrock_game_version(&self) -> String {
        self.client_data.read().as_ref().map(|data| data.game_version.clone()).unwrap_or_default()
    }

    /// Set the server links
    pub fn set_server_links(&self, links: Vec<ServerLinkEntry>) {
        *self.server_links.write() = links;
    }

    /// Get the server links
    pub fn server_links(&self) -> Vec<ServerLinkEntry> {
        self.server_links.read().clone()
    }

    pub fn update_statistics(&self, changed: HashMap<Statistic, i32>) {
        let mut statistics = self.statistics.write();
        if statistics.is_empty() {
            statistics.extend(crate::util::statistics::untouched_statistics());
        }
        statistics.extend(changed);
    }

    pub fn statistics(&self) -> HashMap<Statistic, i32> {
        self.statistics.read().clone()
    }

    /// Check if waiting for statistics
    pub fn is_waiting_for_statistics(&self) -> bool {
        self.waiting_for_statistics.load(Ordering::Acquire)
    }

    /// Set whether waiting for statistics
    pub fn set_waiting_for_statistics(&self, waiting: bool) {
        self.waiting_for_statistics.store(waiting, Ordering::Release);
    }

    /// Check if player has accepted the code of conduct
    pub fn has_accepted_code_of_conduct(&self) -> bool {
        self.accepted_code_of_conduct.load(Ordering::Acquire)
    }

    /// Accept the code of conduct
    ///
    /// Ported from: GeyserSession.acceptCodeOfConduct() in Java
    ///
    /// Sets the accepted flag and sends the acknowledgement packet to the Java server.
    /// This is used during configuration phase when the server requires code of conduct acceptance.
    pub fn accept_code_of_conduct(&self) {
        use geyserite_protocol_java::packets::serverbound::ServerboundAcceptCodeOfConductPacket as Accept;

        if !self.accepted_code_of_conduct.swap(true, Ordering::AcqRel) {
            self.send_java_packet(&Accept::INSTANCE);
        }
    }

    /// Set code of conduct acceptance state
    pub fn set_accepted_code_of_conduct(&self, accepted: bool) {
        self.accepted_code_of_conduct.store(accepted, Ordering::Release);
    }

    /// The language of the player, or the one of the console while nobody knows it
    pub fn locale(&self) -> String {
        let language = self.client_data.read().as_ref().map(|data| data.language_code.clone());
        language.filter(|code| !code.is_empty()).unwrap_or_else(GeyserLocale::get_default_locale)
    }

    /// The language of the player, without downloading its translations
    #[cfg(test)]
    pub fn set_language_for_test(&self, language_code: &str) {
        let data = crate::auth::ClientData { language_code: language_code.to_string(), ..Default::default() };
        *self.client_data.write() = Some(data);
    }

    /// Get the Xbox UID
    pub fn xuid(&self) -> Option<String> {
        self.xuid.read().clone()
    }

    /// Get the Bedrock player's username (display name from auth chain)
    ///
    /// Ported from: `GeyserSession.bedrockUsername`, which also has a text for logs from before the login
    pub fn bedrock_username(&self) -> String {
        self.auth_chain_data
            .read()
            .as_ref()
            .map(|data| data.identity.display_name.clone())
            .unwrap_or_else(|| "unknown (pre-login)".to_string())
    }

    /// Get the player's name used on the Java server
    ///
    /// This may differ from the Bedrock username if using Floodgate or a different auth mode.
    /// Based on Java's GeyserSession.playerName()
    pub fn player_name(&self) -> String {
        // For now, use the username. In full implementation, this would consider:
        // - Floodgate prefix
        // - Auth mode configuration
        // - Java server authentication results
        self.username()
    }

    /// What is told about this session to a collector, if there is one
    pub(crate) fn telemetry(&self) -> &SessionTelemetry {
        &self.telemetry
    }

    /// Check if the session is closed
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// Check if the session is about to be closed, or already is
    pub fn is_disconnecting(&self) -> bool {
        self.disconnecting.load(Ordering::Acquire)
    }

    /// Check if the player has spawned
    pub fn is_spawned(&self) -> bool {
        self.spawned.load(Ordering::Acquire)
    }

    /// Mark the player as spawned
    pub fn set_spawned(&self, spawned: bool) {
        self.spawned.store(spawned, Ordering::Release);
    }

    /// Check if logged into Java server
    pub fn is_logged_in(&self) -> bool {
        self.logged_in.load(Ordering::Acquire)
    }

    /// Mark as logged into Java server
    pub fn set_logged_in(&self, logged_in: bool) {
        self.logged_in.store(logged_in, Ordering::Release);
    }

    /// Check if currently logging in
    pub fn is_logging_in(&self) -> bool {
        self.logging_in.load(Ordering::Acquire)
    }

    /// Coarse session-phase label for packet-capture debug output.
    ///
    /// Java Geyser's Bedrock-side session state is a proper enum
    /// (`BedrockPeer`/`GeyserSessionState`-shaped: login handshake -> resource pack negotiation
    /// / configuration -> in game); this port has no equivalent state machine on
    /// `GeyserSession`, only the individual `logging_in`/`logged_in`/`spawned` flags already
    /// used for real control flow elsewhere. This derives the closest 3-phase approximation
    /// from those flags rather than hardcoding a single value, so captured packet JSONL (see
    /// `record_bedrock_egress` call sites in [`Self::send_packet`])
    /// carries a phase-accurate `state` field instead of always claiming `"InGame"`.
    ///
    /// Only used for the `packet-capture` debug/test feature - `comparator.rs` in
    /// `geyserite-test-harness` does not compare this field, so it has no effect on
    /// equivalence-test pass/fail, only on how readable the captured JSONL is.
    #[cfg(feature = "packet-capture")]
    pub(crate) fn debug_session_state_label(&self) -> &'static str {
        session_state_label(self.is_spawned(), self.is_logged_in(), self.is_logging_in())
    }

    /// Mark as logging in
    pub fn set_logging_in(&self, logging_in: bool) {
        self.logging_in.store(logging_in, Ordering::Release);
    }

    /// Get client render distance (chunk radius)
    pub fn client_render_distance(&self) -> i32 {
        self.client_render_distance.load(Ordering::Acquire)
    }

    /// Set client render distance (chunk radius)
    ///
    /// Ported from: GeyserSession.setClientRenderDistance()
    ///
    /// When the client render distance changes relative to server render distance,
    /// we may need to recalculate and send a new ChunkRadiusUpdatedPacket.
    pub fn set_client_render_distance(&self, distance: i32) {
        let server_distance = self.server_render_distance.load(Ordering::Acquire);
        let old_client_distance = self.client_render_distance.load(Ordering::Acquire);

        // Check if square-to-circle conversion behavior changed
        let old_square_to_circle = old_client_distance < server_distance;
        let new_square_to_circle = distance < server_distance;

        self.client_render_distance.store(distance, Ordering::Release);
        tracing::debug!("Client render distance set to {}", distance);

        // If server render distance is set and the square-to-circle behavior changed,
        // recalculate the Bedrock render distance
        if server_distance != -1 && old_square_to_circle != new_square_to_circle {
            self.recalculate_bedrock_render_distance();
        }
    }

    /// The render distance the Java server is told
    ///
    /// Ported from: `GeyserSession.getRenderDistance`
    fn render_distance(&self) -> i32 {
        match (self.client_render_distance(), self.server_render_distance()) {
            // Neither the client nor the server told theirs yet
            (-1, -1) => 2,
            (-1, server) => server,
            (client, _) => client,
        }
    }

    /// Get server render distance
    pub fn server_render_distance(&self) -> i32 {
        self.server_render_distance.load(Ordering::Acquire)
    }

    /// Set server render distance
    ///
    /// Ported from: GeyserSession.setServerRenderDistance()
    ///
    /// Caps at 96 (max for mobile clients), stores the value, and sends
    /// ChunkRadiusUpdatedPacket to the client.
    pub fn set_server_render_distance(&self, distance: i32) {
        // Cap at 96 - larger values crash mobile clients
        let capped_distance = distance.min(96);
        self.server_render_distance.store(capped_distance, Ordering::Release);
        tracing::debug!("Server render distance set to {}", capped_distance);

        // Send ChunkRadiusUpdatedPacket to client
        self.recalculate_bedrock_render_distance();
    }

    /// Sends ChunkRadiusUpdatedPacket with the correct render distance
    ///
    /// Ported from: GeyserSession.recalculateBedrockRenderDistance()
    ///
    /// Converts Java render distance (square) to Bedrock (circular) using
    /// the formula: ceil((renderDistance + 1) * sqrt(2))
    fn recalculate_bedrock_render_distance(&self) {
        use bedrock_protocol_rs::packet::ChunkRadiusUpdatedPacket;

        let server_distance = self.server_render_distance.load(Ordering::Acquire);

        // Convert Java square render distance to Bedrock circular
        // Formula from ChunkUtils.squareToCircle: ceil((renderDistance + 1) * sqrt(2))
        const SQRT_OF_TWO: f64 = std::f64::consts::SQRT_2;
        let render_distance = ((server_distance + 1) as f64 * SQRT_OF_TWO).ceil() as i32;

        let packet = ChunkRadiusUpdatedPacket::new(render_distance);
        self.send_packet(&packet);
        tracing::debug!("Sent ChunkRadiusUpdated with radius: {}", render_distance);
    }

    /// Get last chunk position (chunk coordinates)
    pub fn last_chunk_position(&self) -> Option<(i32, i32)> {
        *self.last_chunk_position.read()
    }

    /// Set last chunk position (chunk coordinates)
    pub fn set_last_chunk_position(&self, position: Option<(i32, i32)>) {
        *self.last_chunk_position.write() = position;
    }

    // ==================== Player Abilities ====================

    /// Get can fly state
    pub fn can_fly(&self) -> bool {
        self.can_fly.load(Ordering::Acquire)
    }

    /// Set can fly state
    pub fn set_can_fly(&self, can_fly: bool) {
        self.can_fly.store(can_fly, Ordering::Release);
    }

    /// Get flying state
    pub fn flying(&self) -> bool {
        self.flying.load(Ordering::Acquire)
    }

    /// Set flying state
    pub fn set_flying(&self, flying: bool) {
        self.flying.store(flying, Ordering::Release);
    }

    /// Get instabuild (creative instant break) state
    pub fn instabuild(&self) -> bool {
        self.instabuild.load(Ordering::Acquire)
    }

    /// Set instabuild state
    pub fn set_instabuild(&self, instabuild: bool) {
        self.instabuild.store(instabuild, Ordering::Release);
    }

    /// Get fly speed
    pub fn fly_speed(&self) -> f32 {
        *self.fly_speed.read()
    }

    /// Set fly speed
    pub fn set_fly_speed(&self, speed: f32) {
        *self.fly_speed.write() = speed;
    }

    /// Get walk speed
    pub fn walk_speed(&self) -> f32 {
        *self.walk_speed.read()
    }

    /// Set walk speed
    pub fn set_walk_speed(&self, speed: f32) {
        *self.walk_speed.write() = speed;
    }

    /// Get game mode
    pub fn game_mode(&self) -> u32 {
        self.game_mode.load(Ordering::Acquire)
    }

    /// Set game mode (0=survival, 1=creative, 2=adventure, 3=spectator)
    pub fn set_game_mode(&self, mode: u32) {
        let previous = self.game_mode.swap(mode, Ordering::AcqRel);
        self.update_spectator_hud(previous == 3, mode == 3);
    }

    /// Get OP permission level
    pub fn op_permission_level(&self) -> i32 {
        self.op_permission_level.load(Ordering::Acquire)
    }

    /// Set OP permission level
    pub fn set_op_permission_level(&self, level: i32) {
        self.op_permission_level.store(level, Ordering::Release);
        // Only operators may change game rules
        if self.game_rule_handler.is_open() {
            self.close_form();
        }
    }

    /// Whether the config, `permissions.yml` or an extension allows this player something of Geyser.
    pub fn has_permission(&self, permission: &str) -> bool {
        #[cfg(test)]
        if self.permissions_for_test.lock().contains(permission) {
            return true;
        }
        Geyser::try_instance()
            .and_then(Geyser::command_registry)
            .is_some_and(|registry| registry.has_permission(self, permission))
    }

    /// Where the client thinks that 0/0 is, if that can be another place than for the server
    #[inline]
    pub fn origin(&self) -> Option<&Origin> {
        self.origin.get().map(|origin| &**origin)
    }

    /// As with `extras.fix-distance-jitter`, for a player who has this offset already
    #[cfg(test)]
    pub(crate) fn keep_near_origin_for_test(&self, offset: Shift) {
        let config = crate::config::ExtrasConfig { fix_distance_jitter: true, ..Default::default() };
        self.use_origin_for_test(&config, offset);
    }

    #[cfg(test)]
    pub(crate) fn use_origin_for_test(&self, config: &crate::config::ExtrasConfig, offset: Shift) {
        self.origin.get_or_init(|| Box::new(Origin::new(config).unwrap())).set_offset(offset);
    }

    /// Moves every position that the session knows. The entities and the player have their own.
    pub(crate) fn shift_positions(&self, by: Shift) {
        let move_block = |position: &mut (i32, i32, i32)| *position = by.block(*position);
        self.set_last_chunk_position(None);
        {
            let mut item_frames = self.item_frame_cache.write();
            *item_frames = std::mem::take(&mut *item_frames).into_iter().map(|(at, id)| (by.block(at), id)).collect();
        }
        self.last_block_place_position.write().iter_mut().for_each(move_block);
        self.last_lower_door_position.write().iter_mut().for_each(move_block);
        move_block(&mut self.last_interaction_block_position.write());
        {
            let mut position = self.last_interaction_player_position.write();
            *position = by.vec((*position).into()).into();
        }
        self.chunk_cache().write().shift(by);
        self.skull_cache().write().shift(self, by);
        self.piston_cache().write().shift(by);
        self.structure_block_cache().write().shift(by);
        self.block_break_handler().shift(by);
        self.world_cache().shift(by);
        self.player_entity().shift_pending_bed_interaction(by);
        self.world_border().shift(by);
        self.waypoint_cache().shift(by);
        self.collision_manager().shift(by);
        if let Some(vehicle) = self.mounted_vehicle.write().as_mut() {
            vehicle.shift(by);
        }
        if let Some(holder) = self.open_inventory() {
            let mut inventory = holder.inventory_mut();
            // One without a block
            if inventory.holder_position() != (0, 0, 0) {
                let position = by.block(inventory.holder_position());
                inventory.set_holder_position(position);
            }
        }
    }

    /// Tells the client to show or hide the coordinates
    pub fn update_show_coordinates(&self) {
        let reduced_debug_info = self.reduced_debug_info();
        let show = self.preferences_cache.write().update_show_coordinates(reduced_debug_info);
        // The client only knows where it thinks it is
        let show = show && self.origin().is_none_or(|origin| origin.offset().is_none());
        self.send_bedrock_game_rule("showcoordinates", show);
    }

    /// Send a game rule update to the Bedrock client
    ///
    /// This sends a single game rule change to the Bedrock client.
    /// Based on Java's `session.sendGameRule(String, boolean)` method.
    pub fn send_bedrock_game_rule(&self, name: &str, value: bool) {
        use bedrock_protocol_rs::packet::{GameRuleData, GameRulesChangedPacket};

        let packet = GameRulesChangedPacket { game_rules: vec![GameRuleData::bool_rule(name, value)] };
        self.send_packet(&packet);
    }

    /// Check if we've sent the StartGame packet
    ///
    /// Based on Java's `isSentSpawnPacket()`
    pub fn sent_spawn_packet(&self) -> bool {
        self.sent_spawn_packet.load(Ordering::Acquire)
    }

    /// Mark that we've sent the StartGame packet
    pub fn set_sent_spawn_packet(&self, sent: bool) {
        self.sent_spawn_packet.store(sent, Ordering::Release);
    }

    /// Get reduced debug info setting
    pub fn reduced_debug_info(&self) -> bool {
        self.reduced_debug_info.load(Ordering::Acquire)
    }

    /// Set reduced debug info setting
    /// Ported from: GeyserSession.setReducedDebugInfo() which also calls
    /// preferencesCache.updateShowCoordinates()
    pub fn set_reduced_debug_info(&self, reduced: bool) {
        self.reduced_debug_info.store(reduced, Ordering::Release);
        self.update_show_coordinates();
    }

    // ==================== Player Movement State ====================

    /// Check if player is sneaking
    pub fn sneaking(&self) -> bool {
        self.sneaking.load(Ordering::Acquire)
    }

    /// Set player sneaking state
    pub fn set_sneaking(&self, sneaking: bool) {
        self.sneaking.store(sneaking, Ordering::Release);
    }

    /// Check if player is sprinting
    pub fn sprinting(&self) -> bool {
        self.sprinting.load(Ordering::Acquire)
    }

    /// Set player sprinting state
    pub fn set_sprinting(&self, sprinting: bool) {
        self.sprinting.store(sprinting, Ordering::Release);
    }

    /// Check if steering left
    pub fn steering_left(&self) -> bool {
        self.steering_left.load(Ordering::Acquire)
    }

    /// Set steering left state
    pub fn set_steering_left(&self, left: bool) {
        self.steering_left.store(left, Ordering::Release);
    }

    /// Check if steering right
    pub fn steering_right(&self) -> bool {
        self.steering_right.load(Ordering::Acquire)
    }

    /// Set steering right state
    pub fn set_steering_right(&self, right: bool) {
        self.steering_right.store(right, Ordering::Release);
    }

    /// Whether the player's hands are occupied steering a boat, blocking other item/block
    /// interactions.
    ///
    /// Ported from: `GeyserSession.isHandsBusy()`.
    pub fn is_hands_busy(&self) -> bool {
        self.mounted_vehicle_kind() == Some(VehicleKind::Boat) && (self.steering_left() || self.steering_right())
    }

    /// Check if the player is in a client-predicted vehicle (boat, horse, etc.)
    ///
    /// When true, the Bedrock client handles movement locally and sends position
    /// updates to the server. This affects how paddle animations are handled.
    pub fn in_client_predicted_vehicle(&self) -> bool {
        self.in_client_predicted_vehicle.load(Ordering::Acquire)
    }

    /// Set whether the player is in a client-predicted vehicle
    pub fn set_in_client_predicted_vehicle(&self, value: bool) {
        self.in_client_predicted_vehicle.store(value, Ordering::Release);
    }

    /// The player got on a vehicle that moves on our side
    pub fn mount_client_vehicle(&self, kind: VehicleKind, vehicle: &dyn Entity) {
        let parked = vehicle.base().parked_vehicle().lock().take();
        let mut controller = parked.unwrap_or_else(|| Box::new(VehicleController::for_entity(kind, vehicle)));
        controller.mount(vehicle);
        let player = self.player_entity().base();
        if let Some(distance) = controller.camera_distance() {
            player.set_entity_data(entity_data_id::SEAT_LOCK_RIDER_ROTATION, EntityDataValue::Byte(0));
            player.set_entity_data(entity_data_id::SEAT_LOCK_RIDER_ROTATION_DEGREES, EntityDataValue::Float(181.0));
            set_camera_distance(player, distance, distance);
        }
        // The server may tell about the new one before it tells that the player left the old one
        self.park_client_vehicle();
        *self.mounted_vehicle.write() = Some(controller);
    }

    /// Nobody moves the vehicle now, but it keeps what it knows for the next time
    pub fn park_client_vehicle(&self) {
        let Some(controller) = self.mounted_vehicle.write().take() else { return };
        let entity = self.entity_cache().read().get_entity_by_geyser_id(controller.vehicle_geyser_id());
        if let Some(entity) = entity {
            *entity.base().parked_vehicle().lock() = Some(controller);
        }
    }

    /// The player got off. They may be on another vehicle already.
    pub fn dismount_client_vehicle(&self, vehicle: &dyn Entity) {
        if self.mounted_vehicle_id() == Some(vehicle.geyser_id()) {
            let controller = self.mounted_vehicle.write().take();
            *vehicle.base().parked_vehicle().lock() = controller;
        }
        let camera_distance = vehicle.base().parked_vehicle().lock().as_ref().and_then(|it| it.camera_distance());
        if let Some(distance) = camera_distance {
            // What Java has for everything else
            set_camera_distance(self.player_entity().base(), 4.0, distance);
        }
        // Otherwise it stays in its dash animation
        let kind = VehicleKind::from_java_type(vehicle.java_entity_type());
        if matches!(kind, Some(VehicleKind::Camel | VehicleKind::Nautilus)) {
            vehicle.base().set_flag(EntityFlag::HasDashCooldown, false);
            crate::entity::send_dirty_entity_data(self, vehicle);
        }
    }

    pub fn mounted_vehicle_id(&self) -> Option<u64> {
        self.mounted_vehicle.read().as_deref().map(VehicleController::vehicle_geyser_id)
    }

    pub fn mounted_vehicle_kind(&self) -> Option<VehicleKind> {
        self.mounted_vehicle.read().as_deref().map(VehicleController::kind)
    }

    pub fn should_simulate_vehicle(&self, geyser_id: u64) -> bool {
        self.simulated_vehicle().is_some_and(|vehicle| vehicle.geyser_id() == geyser_id)
    }

    pub fn sync_client_vehicle_position(&self, vehicle: &dyn Entity, position: [f64; 3]) {
        self.change_vehicle(vehicle, |vehicle| vehicle.component_mut().move_absolute(position));
    }

    /// The server moved a vehicle. Its exact position goes along, as the one of the entity is rounded.
    pub fn move_client_vehicle(&self, vehicle: &dyn Entity, delta: [f64; 3]) {
        if delta != [0.0; 3] {
            self.change_vehicle(vehicle, |vehicle| vehicle.component_mut().move_relative(delta));
        }
    }

    pub fn set_vehicle_input(&self, input: (f32, f32)) {
        if let Some(vehicle) = self.mounted_vehicle.write().as_mut() {
            vehicle.set_input(input);
        }
    }

    /// Lets the vehicle jump with a charge of 0 to 100
    pub fn jump_with_vehicle(&self, strength: i32) {
        self.send_horse_jump(strength);
        if let Some(vehicle) = self.mounted_vehicle.write().as_mut() {
            vehicle.jump(strength);
        }
    }

    /// Counts how long an animal is still faster, if a player steers it with the stick. That can also
    /// be somebody else.
    pub fn tick_vehicle_boost(&self, vehicle: &dyn Entity, stick: &str) {
        let cx = Cx::new(self, vehicle);
        let is_steered = if cx.is_ridden_by_player() {
            cx.is_player_holding(stick)
        } else {
            let rider = vehicle.base().passengers().first().and_then(|id| cx.entity_by_geyser_id(*id));
            rider.is_some_and(|rider| {
                rider.java_entity_type() == JavaEntityType::Player && Cx::new(self, rider.as_ref()).is_holding(stick)
            })
        };
        if is_steered && vehicle.base().get_flag(EntityFlag::Saddled) {
            self.change_vehicle(vehicle, VehicleController::tick_boost);
        }
    }

    pub fn resize_client_vehicle(&self, vehicle: &dyn Entity) {
        let (width, height) = (vehicle.base().bounding_box_width(), vehicle.base().bounding_box_height());
        self.change_mounted_vehicle(vehicle.geyser_id(), |vehicle| vehicle.resize(width, height));
    }

    fn change_mounted_vehicle(&self, geyser_id: u64, change: impl FnOnce(&mut VehicleController)) {
        let mut vehicle = self.mounted_vehicle.write();
        if let Some(vehicle) = vehicle.as_mut().filter(|it| it.vehicle_geyser_id() == geyser_id) {
            change(vehicle);
        }
    }

    /// Changes what is known about a vehicle, whether the player rides it or not. The server sends most
    /// of it before the player gets on.
    pub fn change_vehicle(&self, vehicle: &dyn Entity, change: impl FnOnce(&mut VehicleController)) {
        let Some(kind) = VehicleKind::from_java_type(vehicle.java_entity_type()) else { return };
        if self.mounted_vehicle_id() == Some(vehicle.geyser_id()) {
            return self.change_mounted_vehicle(vehicle.geyser_id(), change);
        }
        let mut parked = vehicle.base().parked_vehicle().lock();
        change(parked.get_or_insert_with(|| Box::new(VehicleController::for_entity(kind, vehicle))));
    }

    /// Schedule a dismount check
    ///
    /// When the Bedrock client dismounts, the server may not agree.
    /// This schedules a check after 1 second to see if we're still mounted
    /// to the same vehicle. If so, we re-mount the player client-side.
    ///
    /// Ported from Java's BedrockInteractTranslator LEAVE_VEHICLE handling.
    pub fn schedule_dismount_check(&self, vehicle_geyser_id: u64) {
        // Cancel any previous scheduled check
        let check = self.mount_vehicle_abort.write().take();
        if let Some(abort_handle) = check {
            abort_handle.abort();
        }

        // Get the weak reference to self - requires set_self_ref to have been called
        let Some(session_weak) = self.self_ref.read().clone() else {
            tracing::warn!("Cannot schedule dismount check: self_ref not set");
            return;
        };
        let player_geyser_id = self.player_entity().geyser_id();

        let task = tokio::spawn(async move {
            // Wait 1 second
            tokio::time::sleep(Duration::from_secs(1)).await;

            // Check if session is still valid
            let Some(session) = session_weak.upgrade() else {
                return;
            };
            session.execute_in_event_loop(move |session| {
                // Check if player is still on the vehicle
                let current_vehicle_id = session.player_entity().vehicle();
                if current_vehicle_id != Some(vehicle_geyser_id) {
                    // Player successfully dismounted or changed vehicles
                    return;
                }

                // Server didn't acknowledge the dismount - re-mount the player client-side
                tracing::debug!("Server didn't acknowledge dismount from vehicle {}, re-mounting", vehicle_geyser_id);

                use bedrock_protocol_rs::packet::{EntityLinkData, EntityLinkType, SetEntityLinkPacket};

                // Create entity link to re-mount (PASSENGER type for multi-seat, immediate=true)
                let mut link_data =
                    EntityLinkData::new(vehicle_geyser_id as i64, player_geyser_id as i64, EntityLinkType::Passenger);
                link_data.immediate = true;
                link_data.rider_initiated = false;

                let packet = SetEntityLinkPacket::new(link_data);

                // Use the session's send_packet method which handles serialization and framing
                session.send_packet(&packet);
            });
        });

        // Store the abort handle
        *self.mount_vehicle_abort.write() = Some(task.abort_handle());
    }

    /// Cancel any pending dismount check
    ///
    /// Called when the player successfully dismounts or changes vehicles.
    pub fn cancel_dismount_check(&self) {
        let check = self.mount_vehicle_abort.write().take();
        if let Some(abort_handle) = check {
            abort_handle.abort();
            self.set_should_send_sneak(false);
        }
    }

    /// Send paddle boat packet to Java server
    ///
    /// Called when the player's paddle state changes while in a boat.
    /// The right paddle turns when steering left or moving forward.
    /// The left paddle turns when steering right or moving forward.
    pub fn send_paddle_boat(&self, right_paddle: bool, left_paddle: bool) {
        self.send_java(ServerboundPaddleBoatPacket::PACKET_ID, |buf| {
            ServerboundPaddleBoatPacket::new(right_paddle, left_paddle).encode(buf);
        });
    }

    /// Check if should send sneak packet to dismount
    pub fn should_send_sneak(&self) -> bool {
        self.should_send_sneak.load(Ordering::Acquire)
    }

    /// Set whether should send sneak packet
    pub fn set_should_send_sneak(&self, should: bool) {
        self.should_send_sneak.store(should, Ordering::Release);
    }

    /// Get the entity currently being looked at (mouseover)
    pub fn mouseover_entity(&self) -> Option<u64> {
        *self.mouseover_entity.read()
    }

    /// Set the mouseover entity
    pub fn set_mouseover_entity(&self, entity: Option<u64>) {
        *self.mouseover_entity.write() = entity;
    }

    // ==================== Block Interaction State ====================

    /// Get the position of the last block the player tried to place
    pub fn last_block_place_position(&self) -> Option<(i32, i32, i32)> {
        *self.last_block_place_position.read()
    }

    /// Set the position of the last block the player tried to place
    pub fn set_last_block_place_position(&self, pos: Option<(i32, i32, i32)>) {
        *self.last_block_place_position.write() = pos;
    }

    /// Get the Java item ID of the last block placed
    pub fn last_block_placed_item_id(&self) -> Option<i32> {
        *self.last_block_placed_item_id.read()
    }

    /// Set the Java item ID of the last block placed
    pub fn set_last_block_placed_item_id(&self, item_id: Option<i32>) {
        *self.last_block_placed_item_id.write() = item_id;
    }

    /// Check if the player is currently interacting with a block
    pub fn is_interacting(&self) -> bool {
        self.interacting.load(Ordering::Acquire)
    }

    /// Set whether the player is interacting with a block
    pub fn set_interacting(&self, interacting: bool) {
        self.interacting.store(interacting, Ordering::Release);
    }

    /// Get the position of the last block the player interacted with
    pub fn last_interaction_block_position(&self) -> (i32, i32, i32) {
        *self.last_interaction_block_position.read()
    }

    /// Set the position of the last block the player interacted with
    pub fn set_last_interaction_block_position(&self, pos: (i32, i32, i32)) {
        *self.last_interaction_block_position.write() = pos;
    }

    pub fn last_interaction_block_face(&self) -> i32 {
        self.last_interaction_block_face.load(Ordering::Acquire)
    }

    pub fn set_last_interaction_block_face(&self, face: i32) {
        self.last_interaction_block_face.store(face, Ordering::Release);
    }

    /// Get the player position when they last interacted
    pub fn last_interaction_player_position(&self) -> (f32, f32, f32) {
        *self.last_interaction_player_position.read()
    }

    /// Set the player position when they last interacted
    pub fn set_last_interaction_player_position(&self, pos: (f32, f32, f32)) {
        *self.last_interaction_player_position.write() = pos;
    }

    /// Get the time of the last interaction
    pub fn last_interaction_time(&self) -> Option<tokio::time::Instant> {
        *self.last_interaction_time.lock()
    }

    /// Set the time of the last interaction
    pub fn set_last_interaction_time(&self, time: Option<tokio::time::Instant>) {
        *self.last_interaction_time.lock() = time;
    }

    /// Check if the player intended to place a bucket
    pub fn placed_bucket(&self) -> bool {
        self.placed_bucket.load(Ordering::Acquire)
    }

    /// Set whether the player intended to place a bucket
    pub fn set_placed_bucket(&self, placed: bool) {
        self.placed_bucket.store(placed, Ordering::Release);
    }

    /// Check if the player is taking a book from a lectern
    ///
    /// This is set when the player clicks on a lectern with a book in creative mode.
    /// It's used to handle the dropped item correctly in inventory transaction handling.
    pub fn is_dropping_lectern_book(&self) -> bool {
        self.dropping_lectern_book.load(Ordering::Acquire)
    }

    /// Set whether the player is taking a book from a lectern
    pub fn set_dropping_lectern_book(&self, dropping: bool) {
        self.dropping_lectern_book.store(dropping, Ordering::Release);
    }

    /// Get the position of the last lower door block that was manually updated
    ///
    /// This is used in the DoorBlock workaround for Bedrock client behavior.
    /// Based on Java's `getLastLowerDoorPosition()`
    pub fn last_lower_door_position(&self) -> Option<(i32, i32, i32)> {
        *self.last_lower_door_position.read()
    }

    /// Set the position of the last lower door block that was manually updated
    ///
    /// Based on Java's `setLastLowerDoorPosition(Vector3i)`
    pub fn set_last_lower_door_position(&self, pos: Option<(i32, i32, i32)>) {
        *self.last_lower_door_position.write() = pos;
    }

    // ==================== Inventory State ====================

    /// Get the currently selected hotbar slot (0-8)
    pub fn held_item_slot(&self) -> i32 {
        self.held_item_slot.load(Ordering::Acquire)
    }

    /// Set the currently selected hotbar slot (0-8)
    pub fn set_held_item_slot(&self, slot: i32) {
        if !(0..=8).contains(&slot) {
            return;
        }
        self.held_item_slot.store(slot, Ordering::Release);
        self.player_inventory.write().set_held_item_slot(slot as usize);
    }

    /// Store an item in the player inventory while applying player-specific item transition
    /// behavior.
    pub fn set_player_inventory_item(&self, slot: usize, mut item: crate::inventory::GeyserItemStack) {
        let (old, held_item_slot) = {
            let inventory = self.player_inventory.read();
            (inventory.get_item(slot).clone(), inventory.held_item_slot())
        };
        self.track_item(&old, &mut item);
        if slot == PlayerInventory::HOTBAR_START + held_item_slot {
            self.stop_charging_crossbow(&item);
        }
        self.player_inventory.write().set_item(slot, item);
    }

    /// Whether the player looks at their own inventory
    pub fn is_player_inventory_open(&self) -> bool {
        matches!(self.current_inventory(), Some(InventoryHolderRef::Player))
    }

    /// Ported from: the state id in `JavaContainerSetContentTranslator` and
    /// `JavaContainerSetSlotTranslator`
    pub fn set_state_id(&self, holder: &InventoryHolderRef, state_id: i32) {
        holder.with_inventory_mut(self, |inventory| {
            let emulate = state_id > 0 || state_id != inventory.state_id();
            self.emulate_post_1_16_logic.store(emulate, Ordering::Release);
            inventory.set_state_id(state_id);
        });
    }

    /// Ported from: `BedrockInventoryTransactionTranslator`, which remembers a written book that
    /// is used
    pub fn remember_current_book(&self, held: &bedrock_protocol_rs::packet::ItemData) {
        if Some(held.runtime_id) == self.item_mappings().get_bedrock_definition("minecraft:written_book") {
            *self.current_book.lock() = Some(Box::new(held.clone()));
        }
    }

    /// Whether the player just opened this book themselves
    pub fn take_current_book(&self, book: &crate::inventory::GeyserItemStack) -> bool {
        let book = self.item_data(book);
        let mut current = self.current_book.lock();
        let opened = current.as_ref().is_some_and(|current| looks_the_same(current, &book));
        if opened {
            *current = None;
        }
        opened
    }

    /// Switch the player's selected hotbar slot and synchronize Java-side state.
    ///
    /// Ported from `GeyserSession.switchHeldSlot` at Geyser `fac896ef3`.
    pub fn switch_held_slot(&self, slot: i32) {
        if !self.is_spawned() || !(0..=8).contains(&slot) {
            return;
        }

        let old_slot = self.player_inventory.read().held_item_slot() as i32;
        if old_slot == slot {
            // Re-sending the same slot is not Java behavior and disrupts protection plugins.
            return;
        }

        self.check_book_edit_for_send();

        // Java stops the use of the main hand with this, but the client can already use the new
        // item before we hear about it from the server
        let base = self.player_entity.base();
        if self.player_entity.used_item_hand() == Hand::MainHand && base.get_flag(EntityFlag::UsingItem) {
            base.set_flag(EntityFlag::UsingItem, false);
        }

        let (old_item, new_item) = {
            let mut inventory = self.player_inventory.write();
            let old_item = inventory.item_in_hand().clone();
            inventory.set_held_item_slot(slot as usize);
            let new_item = inventory.item_in_hand().clone();
            (old_item, new_item)
        };
        self.held_item_slot.store(slot, Ordering::Release);
        self.send_set_carried_item(slot as i16);

        let switched_to_shield = self
            .item_mappings()
            .get_mapping(new_item.java_id())
            .is_some_and(|mapping| mapping.java_identifier == "minecraft:shield");
        if self.sneaking() && switched_to_shield {
            self.schedule_in_event_loop_ticks(1, |session| {
                session.use_item(Hand::MainHand);
            });
        }

        if !old_item.is_same_item(&new_item) {
            crate::util::cooldown_utils::set_cooldown_hit_time(self);
        }

        if let Some(geyser_id) = self.mouseover_entity() {
            let entity = self.entity_cache().read().get_entity_by_geyser_id(geyser_id);
            if let Some(entity) = entity {
                Cx::new(self, entity.as_ref()).update_interactive_tag();
            }
        }
    }

    /// Get the player inventory
    ///
    /// Based on Java's `getPlayerInventory()` method.
    pub fn player_inventory(&self) -> &RwLock<PlayerInventory> {
        &self.player_inventory
    }

    /// Get mutable access to the player inventory
    ///
    /// Convenience method that returns a write guard.
    pub fn player_inventory_mut(&self) -> parking_lot::RwLockWriteGuard<'_, PlayerInventory> {
        self.player_inventory.write()
    }

    /// Get the inventory translator registry
    ///
    /// Based on Java's registry access pattern.
    pub fn inventory_translator_registry(&self) -> &InventoryTranslatorRegistry {
        &self.inventory_translator_registry
    }

    // ==================== Container Close Handling ====================

    /// Set the closing inventory flag
    ///
    /// Ported from: GeyserSession.setClosingInventory()
    ///
    /// When true, we're in the process of closing an inventory
    /// (waiting for client confirmation)
    pub fn set_closing_inventory(&self, closing: bool) {
        self.closing_inventory.store(closing, Ordering::Release);
        tracing::trace!("Set closing inventory: {}", closing);
    }

    /// Get the closing inventory flag
    pub fn is_closing_inventory(&self) -> bool {
        self.closing_inventory.load(Ordering::Acquire)
    }

    /// Connect the player to the game world
    ///
    /// Ported from: GeyserSession.connect()
    ///
    /// This method sends the StartGame packet and other initialization packets
    /// to the Bedrock client after receiving the Java Login packet.
    pub fn connect(&self) {
        use bedrock_protocol_rs::packet::{
            AttributeData, BlockPropertyData, ChatRestrictionLevel, ExperimentData, GamePublishSetting, GameRuleData,
            GameRuleValue, GameRulesChangedPacket, GameType, JigsawStructureDataPacket, PlayStatusPacket,
            SetCommandsEnabledPacket, SpawnBiomeType, StartGamePacket, StartGamePlayerPermission,
            UpdateAttributesPacket, VoxelShapesPacket,
        };
        use bedrock_protocol_rs::types::{Vector2f, Vector3f, Vector3i};

        let gameplay = &Geyser::current_config().gameplay;
        let geyser_id = self.player_entity().geyser_id();
        let game_mode = self.game_mode();

        // Clients can't start as a spectator, they become one below
        let is_spectator = game_mode == 3;
        let game_type = match game_mode {
            1 => GameType::Creative,
            2 => GameType::Adventure,
            _ => GameType::Survival,
        };

        self.extend_overworld();

        self.send_packet(&JigsawStructureDataPacket { data: no_jigsaw_structures() });
        self.send_packet(&VoxelShapesPacket::default());

        let player_property_data = match Geyser::current_entity_definitions().player_property_data() {
            Some(Ok(data)) => data,
            Some(Err(error)) => {
                tracing::error!("Failed to write the properties of the player: {error}");
                Vec::new()
            }
            None => Vec::new(),
        };
        let start_game = StartGamePacket {
            unique_entity_id: geyser_id as i64,
            runtime_entity_id: geyser_id,
            player_game_type: game_type,
            player_position: Vector3f::new(0.0, 69.0, 0.0),
            rotation: Vector2f::new(1.0, 1.0),
            seed: -1,
            spawn_biome_type: SpawnBiomeType::Default,
            custom_biome_name: String::new(),
            dimension_id: self.bedrock_dimension(),
            generator_id: 1, // Infinite
            level_game_type: GameType::Survival,
            difficulty: 1,
            default_spawn: Vector3i::new(0, 0, 0),
            achievements_disabled: !gameplay.xbox_achievements_enabled,
            day_cycle_stop_time: 0,
            edu_edition_offers: 0,
            edu_features_enabled: false,
            education_production_id: String::new(),
            rain_level: 0.0,
            lightning_level: 0.0,
            platform_locked_content_confirmed: false,
            multiplayer_game: true,
            broadcasting_to_lan: true,
            xbl_broadcast_mode: GamePublishSetting::Public,
            platform_broadcast_mode: GamePublishSetting::Public,
            // Players can't get achievements with them
            commands_enabled: !gameplay.xbox_achievements_enabled,
            texture_packs_required: false,
            experiments: vec![
                ExperimentData { name: "data_driven_items".to_string(), enabled: true },
                ExperimentData { name: "upcoming_creator_features".to_string(), enabled: true },
                ExperimentData { name: "experimental_molang_features".to_string(), enabled: true },
            ],
            experiments_previously_toggled: false,
            bonus_chest_enabled: false,
            starting_with_map: false,
            default_player_permission: StartGamePlayerPermission::Member,
            server_chunk_tick_range: 4,
            behavior_pack_locked: false,
            resource_pack_locked: false,
            from_locked_world_template: false,
            using_msa_gamertags_only: false,
            from_world_template: false,
            world_template_option_locked: false,
            only_spawning_v1_villagers: false,
            vanilla_version: "*".to_string(),
            limited_world_width: 0,
            limited_world_height: 0,
            nether_type: false,
            force_experimental_gameplay: None,
            chat_restriction_level: ChatRestrictionLevel::None,
            disabling_player_interactions: false,
            disabling_personas: false,
            disabling_custom_skins: false,
            level_id: gameplay.server_name.clone(),
            level_name: gameplay.server_name.clone(),
            premium_world_template_id: "00000000-0000-0000-0000-000000000000".to_string(),
            trial: false,
            rewind_history_size: 0,
            server_authoritative_block_breaking: true,
            current_tick: -1,
            enchantment_seed: 0,
            block_properties: self
                .block_mappings()
                .map(|mappings| {
                    let blocks = mappings.block_properties();
                    blocks.map(|(name, nbt)| BlockPropertyData { name: name.to_string(), nbt }).collect()
                })
                .unwrap_or_default(),
            multiplayer_correlation_id: String::new(),
            inventories_server_authoritative: true,
            server_engine: String::new(),
            block_registry_checksum: 0,
            player_property_data,
            world_template_id: Uuid::new_v4(),
            client_side_generation_enabled: false,
            emote_chat_muted: false,
            // Our palettes and block packets carry runtime IDs, not hashes of the block states.
            block_network_ids_hashed: false,
            created_in_editor: false,
            exported_from_editor: false,
            game_rules: Vec::new(),
            server_id: String::new(),
            world_id: String::new(),
            scenario_id: String::new(),
            owner_id: String::new(), // v818+
            ..Default::default()
        };

        if self.send_packet(&start_game) {
            crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::StartGameQueued,
            );
        }
        self.set_sent_spawn_packet(true);

        self.sync_entity_properties();

        self.send_init_packets();

        self.send_packet(&PlayStatusPacket::player_spawn());
        self.send_packet(&SetCommandsEnabledPacket { commands_enabled: !gameplay.xbox_achievements_enabled });

        // Bedrock clients move very fast until they get the right speed
        let mut attributes = UpdateAttributesPacket::new(geyser_id);
        attributes.attributes.push(AttributeData::new("minecraft:movement", 0.0, 1024.0, 0.1, 0.1));
        self.send_packet(&attributes);

        // Send initial game rules
        let game_rules_packet = GameRulesChangedPacket {
            game_rules: vec![
                GameRuleData {
                    name: "naturalregeneration".to_string(),
                    editable: false,
                    value: GameRuleValue::Bool(false),
                },
                GameRuleData { name: "keepinventory".to_string(), editable: false, value: GameRuleValue::Bool(true) },
                GameRuleData { name: "spawnradius".to_string(), editable: false, value: GameRuleValue::Int(0) },
                GameRuleData { name: "recipesunlock".to_string(), editable: false, value: GameRuleValue::Bool(true) },
                GameRuleData {
                    name: "locatorBar".to_string(),
                    editable: false,
                    // The client only shows the bar when there are waypoints on it
                    value: GameRuleValue::Bool(true),
                },
            ],
        };
        self.send_packet(&game_rules_packet);

        // Ported from: GeyserSession.java's connect()/startGame() flow - resetTimeParameters()
        // is called once initial game rules have been sent, freezing the day-time clock until
        // the first ClientboundSetTimePacket for the current dimension's default clock arrives.
        self.world_cache().reset_time_parameters(self);

        if is_spectator {
            self.change_game_mode(geyserite_protocol_java::packets::common::GameMode::Spectator);
        }
    }

    /// Tells the client which properties the entities have. It has to know them before the items.
    ///
    /// Ported from: `GeyserSession.syncEntityProperties`
    fn sync_entity_properties(&self) {
        let codec = self.upstream.read().codec_version();
        for packet in Geyser::current_entity_definitions().property_packets(codec).iter() {
            self.send_written_packet(packet.clone());
        }
    }

    /// Send additional initialization packets after StartGame
    ///
    /// Ported from: org/geysermc/geyser/session/GeyserSession.java (sendStartGameResponsePackets)
    /// These packets must be sent after StartGame but before the player can interact.
    fn send_init_packets(&self) {
        // All items of this session's version, as the runtime IDs move between Bedrock releases. With the
        // items of another one, every ID that the server sends later would name a different item. Shields
        // would even break the packets, as they are 8 bytes longer than any other item.
        // Ported from: GeyserSession.connect() - componentPacket.getItems().addAll(itemMappings.getItemDefinitions().values())
        let (protocol, codec) = {
            let upstream = self.upstream.read();
            (upstream.protocol_version(), upstream.codec_version())
        };
        let items = self.item_mappings().packets(protocol, codec);
        if let Some(definitions) = items.definitions {
            self.send_written_packet(definitions);
        }

        // Send empty chunk at player's initial position (0, 69, 0) = chunk (0, 0)
        // This provides the client with chunk data during loading - required before PlayStatus PLAYER_SPAWN.
        // A second empty chunk at the real position is sent by JavaPlayerPositionTranslator
        // when we receive the actual spawn position from the Java server.
        // Ported from: GeyserSession.connect() line 864 - ChunkUtils.sendEmptyChunks()
        crate::util::chunk::send_empty_chunk(self, 0, 0, false);

        if let Some(biomes) = self.custom_biome_cache.packet(codec) {
            self.send_written_packet(biomes);
        }

        if let Some(identifiers) = Geyser::current_entity_definitions().identifier_packet(codec) {
            self.send_written_packet(identifiers);
        }

        self.define_camera_presets();

        // Ported from: GeyserSession.connect() - itemMappings.getCreativeItems() and getCreativeItemGroups()
        if let Some(creative_content) = items.creative_content {
            self.send_written_packet(creative_content);
        }
    }

    /// Send Java client settings to the server
    ///
    /// Based on Java's sendJavaClientSettings
    pub fn send_java_client_settings(&self) {
        // Java's locales are in lower case
        let packet =
            ServerboundClientInformationPacket::new(self.locale().to_lowercase(), self.render_distance() as i8);
        self.send_java_packet(&packet);
    }

    /// Tells the Java server which client this is
    pub fn send_brand(&self) {
        self.send_downstream_plugin_message(
            "minecraft:brand",
            crate::util::plugin_message_utils::get_geyser_brand_data(),
        );
    }

    /// Send a custom plugin message to the Java server
    ///
    /// This is used for Floodgate form responses and other plugin communications.
    /// Based on Java's ServerboundCustomPayloadPacket.
    pub fn send_downstream_plugin_message(&self, channel: &str, data: &[u8]) {
        use geyserite_protocol_java::packets::serverbound::ServerboundCustomPayloadPacket;

        let packet = ServerboundCustomPayloadPacket::new(channel.to_string(), data.to_vec());
        self.send_java_packet(&packet);
    }

    /// The handlers of extensions for plugin messages and packets
    pub fn network(&self) -> &GeyserNetwork {
        &self.network
    }

    pub fn erosion(&self) -> &Erosion {
        &self.erosion
    }

    /// Get access to the chunk cache, which is empty with [`Erosion`]. To look up blocks use
    /// [`Self::get_block_at`].
    pub fn chunk_cache(&self) -> &RwLock<ChunkCache> {
        &self.chunk_cache
    }

    /// Get access to the entity cache
    pub fn entity_cache(&self) -> &RwLock<EntityCache> {
        &self.entity_cache
    }

    /// Get entity by Java ID, including the session player
    ///
    /// This is the preferred method for translators to look up entities by Java ID,
    /// as it correctly handles the session player which is not stored in the entity cache.
    ///
    /// Ported from: EntityCache.getEntityByJavaId() special handling
    /// Reference: upstream/GeyserMC/Geyser/.../EntityCache.java lines 131-136
    ///
    /// ```java
    /// public Entity getEntityByJavaId(int javaId) {
    ///     if (javaId == session.getPlayerEntity().getEntityId()) {
    ///         return session.getPlayerEntity();
    ///     }
    ///     return entities.get(entityIdTranslations.get(javaId));
    /// }
    /// ```
    ///
    /// Returns an `EntityRef` enum that can be either the session player or a cached entity.
    pub fn get_entity_by_java_id(&self, java_id: i32) -> Option<EntityRef<'_>> {
        // Check for session player first (matches Java Geyser behavior)
        if java_id == self.player_entity.entity_id() {
            return Some(EntityRef::SessionPlayer(&self.player_entity));
        }

        // Fall back to entity cache
        self.entity_cache.read().get_entity_by_java_id(java_id).map(EntityRef::Cached)
    }

    /// Runs something with the entity that Bedrock knows by this id, which can be the player.
    pub fn with_entity(&self, geyser_id: u64, run: impl FnOnce(&dyn Entity)) {
        if geyser_id == self.player_entity.geyser_id() {
            return run(self.player_entity());
        }
        let entity = self.entity_cache.read().get_entity_by_geyser_id(geyser_id);
        if let Some(entity) = entity {
            run(entity.as_ref());
        }
    }

    /// Check if an entity with the given Java ID is the session player
    ///
    /// This is a fast check that avoids borrowing.
    pub fn is_session_player(&self, java_id: i32) -> bool {
        java_id == self.player_entity.entity_id()
    }

    /// Get access to the entity effect cache
    ///
    /// Based on Java's `getEffectCache()`
    pub fn effect_cache(&self) -> &RwLock<EntityEffectCache> {
        &self.effect_cache
    }

    /// Get access to the recipe cache
    ///
    /// Based on Java's recipe management across GeyserSession.
    /// RecipeCache has internal locking so no RwLock wrapper needed.
    pub fn recipe_cache(&self) -> &RecipeCache {
        &self.recipe_cache
    }

    /// Get access to the world cache
    ///
    /// Based on Java's `getWorldCache()` method.
    /// Contains title timing, difficulty, sign editing state, etc.
    pub fn world_cache(&self) -> &WorldCache {
        &self.world_cache
    }

    /// Get access to the block break handler
    ///
    /// Based on Java's `getBlockBreakHandler()` method. See the field doc comment above for
    /// what is (and isn't) wired to this yet in this port.
    pub fn block_break_handler(&self) -> &BlockBreakHandler {
        &self.block_break_handler
    }

    /// Get the world border cache
    pub fn world_border(&self) -> &WorldBorder {
        &self.world_border
    }

    /// The registries and tags of the server as they are now. What the server sends later doesn't
    /// change it, so use the same ones for things that belong together.
    pub fn java_registries(&self) -> JavaRegistryProvider {
        self.java_registry_cache.get()
    }

    /// Takes what the server says about its registries
    pub fn java_registry_cache(&self) -> &JavaRegistryTagCache {
        &self.java_registry_cache
    }

    /// Counts a packet that couldn't be translated, and gives how many there are now
    pub fn increment_translator_failures(&self) -> u32 {
        self.translator_failures.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// How often the player switched to another server so far
    pub fn reconfig_count(&self) -> u32 {
        self.reconfig_count.load(Ordering::Acquire)
    }

    pub fn increase_reconfig_count(&self) {
        self.reconfig_count.fetch_add(1, Ordering::AcqRel);
    }

    /// Whether the server is newer than Minecraft Java 1.13, which ViaVersion hides from us
    pub fn emulate_post_1_13_logic(&self) -> bool {
        self.emulate_post_1_13_logic.load(Ordering::Acquire)
    }

    pub fn set_emulate_post_1_13_logic(&self, emulate: bool) {
        self.emulate_post_1_13_logic.store(emulate, Ordering::Release);
    }

    /// Whether the server is Minecraft Java 1.18 or newer
    pub fn emulate_post_1_18_logic(&self) -> bool {
        self.emulate_post_1_18_logic.load(Ordering::Acquire)
    }

    pub fn set_emulate_post_1_18_logic(&self, emulate: bool) {
        self.emulate_post_1_18_logic.store(emulate, Ordering::Release);
    }

    pub fn custom_biome_cache(&self) -> &CustomBiomeCache {
        &self.custom_biome_cache
    }

    /// Get access to the boss bar cache
    pub fn boss_bar_cache(&self) -> &BossBarCache {
        &self.boss_bar_cache
    }

    pub fn extras(&self) -> &Extras {
        &self.extras
    }

    #[cfg(test)]
    pub(crate) fn set_extras(&mut self, extras: Extras) {
        self.extras = extras;
    }

    /// The objectives and teams of the Java server. Updates of a session wait for each other here.
    pub fn scoreboard(&self) -> MutexGuard<'_, Scoreboard> {
        self.scoreboard.lock()
    }

    /// Adds a value to an enum of the commands.
    ///
    /// Ported from: `GeyserSession.addCommandEnum(String, String)`
    pub fn add_command_enum(&self, name: &str, value: &str) {
        if self.command_suggestions_enabled() {
            let values = CommandEnumData::soft_enum(name, vec![value.to_string()]);
            self.send_packet(&UpdateSoftEnumPacket::add(values));
        }
    }

    /// Ported from: `GeyserSession.removeCommandEnum(String, String)`
    pub fn remove_command_enum(&self, name: &str, value: &str) {
        if self.command_suggestions_enabled() {
            let values = CommandEnumData::soft_enum(name, vec![value.to_string()]);
            self.send_packet(&UpdateSoftEnumPacket::remove(values));
        }
    }

    /// Get access to the advancements cache
    ///
    /// Based on Java's `getAdvancementsCache()` method.
    pub fn advancements_cache(&self) -> &AdvancementsCache {
        &self.advancements_cache
    }

    pub(crate) fn text_display_size(&self) -> Arc<AtomicUsize> {
        self.text_display_size.clone()
    }

    /// Get access to the structure block cache
    ///
    /// Based on Java's `getStructureBlockCache()` method.
    /// Used to track structure block editing state.
    pub fn structure_block_cache(&self) -> &RwLock<StructureBlockCache> {
        &self.structure_block_cache
    }

    /// Get access to the book edit cache
    ///
    /// Based on Java's `getBookEditCache()` method.
    /// Used to rate-limit book edit packets to avoid server kicks.
    pub fn book_edit_cache(&self) -> &BookEditCache {
        &self.book_edit_cache
    }

    /// Get access to the preferences cache
    ///
    /// Based on Java's `getPreferencesCache()` method.
    /// Stores client preferences for coordinates, skulls, cooldowns, etc.
    pub fn preferences_cache(&self) -> &RwLock<PreferencesCache> {
        &self.preferences_cache
    }

    /// Get access to the resolved default item data components cache.
    ///
    /// Based on Java's `getComponentCache()` method. See
    /// [`crate::session::cache::component_cache::ComponentCache`]'s doc comment for what it's
    /// used for and its resolution lifecycle.
    pub fn component_cache(&self) -> &RwLock<ComponentCache> {
        &self.component_cache
    }

    /// Get the skull cache
    ///
    /// Manages custom player head entities for Bedrock rendering.
    pub fn skull_cache(&self) -> &RwLock<SkullCache> {
        &self.skull_cache
    }

    /// Get the bundle cache
    ///
    /// Manages bundle item contents and their Bedrock container IDs.
    pub fn bundle_cache(&self) -> &RwLock<BundleCache> {
        &self.bundle_cache
    }

    /// Get the piston cache
    ///
    /// Manages piston block entities and player collisions.
    pub fn piston_cache(&self) -> &RwLock<PistonCache> {
        &self.piston_cache
    }

    /// Item frames are entities on Java, but blocks on Bedrock
    pub fn item_frame_cache(&self) -> &RwLock<HashMap<(i32, i32, i32), u64>> {
        &self.item_frame_cache
    }

    /// Get the lodestone cache
    ///
    /// Manages lodestone compass tracking positions.
    pub fn lodestone_cache(&self) -> &RwLock<LodestoneCache> {
        &self.lodestone_cache
    }

    /// Check if there's a pending book edit and try to send it
    ///
    /// Based on Java's `getBookEditCache().checkForSend()` pattern.
    /// This should be called from various places (move, equipment change, inventory transaction).
    pub fn check_book_edit_for_send(&self) {
        self.book_edit_cache.check_for_send(self);
    }

    #[cfg(test)]
    pub(crate) fn set_inventory_translators(&mut self, translators: InventoryTranslatorRegistry) {
        self.inventory_translator_registry = Arc::new(translators);
    }

    #[cfg(test)]
    pub(crate) fn set_item_mappings(&mut self, mappings: ItemMappings) {
        self.item_mappings[ItemRegistries::version(self.protocol_version())] = Arc::new(mappings).into();
    }

    /// Get the item mappings for translating between Java and Bedrock items
    ///
    /// Based on Java's `getItemMappings()` method.
    pub fn item_mappings(&self) -> &ItemMappings {
        let protocol = self.protocol_version();
        self.item_mappings[ItemRegistries::version(protocol)].get_or_init(|| {
            ItemRegistries::get_mappings(protocol).expect("the registries are loaded before anybody joins")
        })
    }

    /// Get the block mappings for translating between Java and Bedrock blocks
    ///
    /// Based on Java's `getBlockMappings()` method.
    /// Returns the BlockMappings for the client's protocol version.
    pub fn block_mappings(&self) -> Option<Arc<crate::registry::BlockMappings>> {
        use crate::registry::BlockRegistries;
        BlockRegistries::get_mappings(self.protocol_version()).or_else(BlockRegistries::get_default_mappings)
    }

    /// The runtime ID this client uses for a Java block state.
    pub fn bedrock_block_id(&self, java_block_state: i32) -> u32 {
        self.block_mappings().map_or(0, |mappings| mappings.get_bedrock_block_id(java_block_state) as u32)
    }

    /// If the client sees a custom block instead of this Java block state of vanilla
    pub fn shows_custom_block(&self, java_block_state: i32) -> bool {
        self.block_mappings().is_some_and(|mappings| mappings.is_replaced(java_block_state))
    }

    /// Get the Bedrock block for a Java block state ID
    ///
    /// Convenience method for `block_mappings().get_bedrock_block(java_id)`.
    pub fn get_bedrock_block(&self, java_block_state: i32) -> crate::registry::BedrockBlock {
        self.block_mappings().map(|m| m.get_bedrock_block(java_block_state)).unwrap_or_default()
    }

    /// Get the player entity for this session
    ///
    /// Based on Java's `getPlayerEntity()` method.
    /// The player entity has Geyser ID 1 and represents the Bedrock client's player.
    pub fn player_entity(&self) -> &SessionPlayerEntity {
        &self.player_entity
    }

    pub(crate) fn shared_player_entity(&self) -> Arc<SessionPlayerEntity> {
        self.player_entity.clone()
    }

    /// Returns whether the session player's fishing bobber is currently cast.
    ///
    /// Ported from Java `GeyserSession.hasFishingRodCast()`; this is predicate state, not
    /// an inference from an arbitrary fishing-hook entity.
    pub fn has_fishing_rod_cast(&self) -> bool {
        self.has_fishing_rod_cast.load(Ordering::Acquire)
    }

    /// Updates fishing-bobber predicate state and refreshes the held stack exactly as Java
    /// does, because a `fishing_rod_cast` custom predicate can change its Bedrock runtime ID.
    fn set_fishing_rod_cast(&self, cast: bool) {
        self.has_fishing_rod_cast.store(cast, Ordering::Release);
        let held_slot = self.player_inventory.read().held_item_slot();
        InventoryHolderRef::Player.update_slot(self, (PlayerInventory::HOTBAR_START + held_slot) as i32);
    }

    /// Registers a local player's fishing hook and refreshes custom-item predicate state.
    pub fn add_local_fishing_hook(&self, java_entity_id: i32) {
        self.local_fishing_hook_ids.write().insert(java_entity_id);
        self.set_fishing_rod_cast(true);
    }

    /// Removes a locally owned hook. The predicate turns false only after the final owned hook
    /// disappears, matching the session state represented by Java's fishing hook entities.
    pub fn remove_local_fishing_hook(&self, java_entity_id: i32) {
        let mut hooks = self.local_fishing_hook_ids.write();
        if hooks.remove(&java_entity_id) && hooks.is_empty() {
            drop(hooks);
            self.set_fishing_rod_cast(false);
        }
    }

    /// Marks every locally-owned fishing hook as reeled in by the Bedrock client on its own,
    /// so it gets respawned under a fresh id if the Java server never confirms the retrieve.
    ///
    /// Ported from: the `BedrockInventoryTransactionTranslator#translate` `ITEM_USE` gate that
    /// calls `FishingHookEntity#markRetrievedByClient` (GeyserMC/Geyser@506f8b179, #6665).
    pub fn mark_fishing_hooks_retrieved_by_client(&self) {
        let hooks: Vec<_> = self.local_fishing_hook_ids.read().iter().copied().collect();
        for java_entity_id in hooks {
            let entity = self.entity_cache().read().get_entity_by_java_id(java_entity_id);
            if let Some(entity) = entity {
                if let Some(hook) = entity.class().find::<crate::entity::class::projectile::FishingHookEntity>() {
                    hook.mark_retrieved_by_client();
                }
            }
        }
    }

    /// Get the entity currently being spectated (via a server-sent `ClientboundSetCameraPacket`),
    /// or `None` if not spectating.
    ///
    /// Based on Java's `GeyserSession.getSpectatedEntity()`.
    pub fn spectated_entity(&self) -> Option<Arc<dyn Entity>> {
        self.spectated_entity.read().clone()
    }

    /// Set the entity currently being spectated (`None` to clear).
    ///
    /// Based on Java's `GeyserSession.setSpectatedEntity()`.
    pub fn set_spectated_entity(&self, entity: Option<Arc<dyn Entity>>) {
        *self.spectated_entity.write() = entity;
    }

    /// Get the current spectator camera view mode. Only meaningful while
    /// [`spectated_entity`](Self::spectated_entity) is `Some`.
    ///
    /// Based on Java's `GeyserSession.getSpectateMode()`.
    pub fn spectate_mode(&self) -> SpectateMode {
        *self.spectate_mode.read()
    }

    /// Set the current spectator camera view mode.
    ///
    /// Based on Java's `GeyserSession.setSpectateMode()`.
    pub fn set_spectate_mode(&self, mode: SpectateMode) {
        *self.spectate_mode.write() = mode;
    }

    /// Update the player entity metadata on the Bedrock client
    ///
    /// This sends a SetEntityDataPacket with any dirty metadata to the Bedrock client.
    /// Called after modifying player entity data like INTERACT_TEXT.
    pub fn update_player_metadata(&self) {
        self.player_entity.update_bedrock_metadata(self);
    }

    /// Get the upstream (Bedrock client) session
    ///
    /// Based on Java's `getUpstream()` method
    pub fn upstream(&self) -> &RwLock<UpstreamSession> {
        &self.upstream
    }

    /// Get the client's address
    ///
    /// Based on Java's `return this.upstream.getAddress();`
    pub fn address(&self) -> SocketAddr {
        self.upstream.read().address()
    }

    /// Check if the upstream (Bedrock) connection is initialized
    ///
    /// Based on Java's `getUpstream().isInitialized()` method
    pub fn is_upstream_initialized(&self) -> bool {
        self.upstream.read().is_initialized()
    }

    /// Mark the upstream (Bedrock) connection as initialized
    ///
    /// Based on Java's `getUpstream().setInitialized()` method
    pub fn set_upstream_initialized(&self, initialized: bool) {
        self.upstream.write().set_initialized(initialized);
    }

    /// Closes the connection to the Bedrock client right away
    pub fn forcibly_close_upstream(&self) {
        self.upstream.read().forcibly_close();
    }

    /// Get the downstream (Java server) session
    ///
    /// Based on Java's `getDownstream()` method
    /// Returns None if not yet connected to a Java server.
    pub fn downstream(&self) -> &RwLock<Option<DownstreamSession>> {
        &self.downstream
    }

    /// Check if connected to a Java server
    pub fn has_downstream(&self) -> bool {
        self.downstream.read().is_some()
    }

    /// Set the downstream session after connecting to Java server
    ///
    /// Based on Java's connectDownstream() which creates and assigns the downstream
    pub fn set_downstream(&self, downstream: DownstreamSession) {
        *self.downstream.write() = Some(downstream);
    }

    /// Starts to call [`Self::tick`] at the tick rate of the server, instead of what called it before
    pub(super) fn start_ticking(&self) {
        let Some(session) = self.self_ref.read().clone() else { return };
        // The session may end while it ticks, which must not start a new one
        let mut task = self.tick_task.lock();
        if let Some(task) = task.take() {
            task.abort();
        }
        if self.is_disconnecting() {
            return;
        }
        let period = Duration::from_nanos((1_000_000_000.0 / self.tick_rate()).ceil() as u64);
        let ticking = tokio::spawn(async move {
            let mut interval = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
            // As with `scheduleAtFixedRate`, the next one only waits for its turn once this one is
            // over. Late ones are made up for, but not all at once.
            let turn = Arc::new(tokio::sync::Semaphore::new(1));
            loop {
                interval.tick().await;
                let Ok(permit) = turn.clone().acquire_owned().await else { return };
                let Some(session) = session.upgrade() else { return };
                session.execute_in_event_loop(move |session| {
                    let _permit = permit;
                    if !session.is_closed() {
                        let start = std::time::Instant::now();
                        session.tick();
                        let duration = start.elapsed();
                        crate::statistics::record_tick(duration);
                        session.telemetry.ticked(duration);
                        crate::memory::check();
                        session.count_what_waits();
                    }
                });
            }
        });
        *task = Some(ticking.abort_handle());
    }

    pub(crate) fn stop_ticking(&self) {
        let task = self.tick_task.lock().take();
        if let Some(task) = task {
            task.abort();
        }
    }

    /// Called every tick of the Java server, which are 20 a second normally
    ///
    /// Ported from: `GeyserSession.tick`
    pub fn tick(&self) {
        // The time goes on, even if something fails
        let tick = || erosion::run(self, || self.tick_game());
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(tick)).is_err() {
            tracing::error!("Failed to tick a session");
        }
        self.increment_ticks();
        self.world_cache().tick_clock(self);
    }

    fn tick_game(&self) {
        self.answer_chunk_batch();
        self.inventory_state.refill_clicks();
        if self.ticks().is_multiple_of(TICKS_UNTIL_CLEANUP) {
            self.chunk_cache().read().forget_unread_sections();
        }
        if self.ticks().is_multiple_of(TICKS_UNTIL_ITEMS_ARE_STORED) {
            self.store_old_items();
        }
        crate::translator::level::block::entity::piston::tick_pistons(self);
        self.world_border.tick();
        self.world_border.show(self);

        // Determine if game should update (not frozen, or has step ticks)
        let stepping = self.step_ticks.load(Ordering::Acquire) > 0;
        if stepping {
            self.step_ticks.fetch_sub(1, Ordering::AcqRel);
        }
        let game_should_update = stepping || !self.is_ticking_frozen();

        // It looks up blocks, which may run handlers of extensions. Nothing they can call needs this lock.
        if let Some(vehicle) = self.mounted_vehicle.write().as_mut() {
            vehicle.tick(self);
        }

        let dirty_entities = self.entity_cache().read().take_dirty_entities();
        for entity in dirty_entities {
            Cx::new(self, entity.as_ref()).update_bedrock_metadata();
        }

        // Tick all tickable entities (draw_tick always, tick only if game_should_update)
        // The entities may lock the cache themselves, for example to remove themselves
        let tickable_entities = self.entity_cache().read().tickable_entities();
        for entity in tickable_entities {
            let cx = Cx::new(self, entity.as_ref());
            cx.class().draw_tick(cx);
            if game_should_update {
                cx.class().tick(cx);
            }
        }

        // Keep the spectator camera tracking its target.
        //
        // Ported from: the `EntitySpectateHelper.tick(this);` call in Java's
        // `GeyserSession.tick()`, added by GeyserMC/Geyser@15559c6ad ("Add support for
        // spectating entities on Bedrock").
        crate::entity::spectate::EntitySpectateHelper::tick(self);

        self.world_cache().tick(self.ticks());
        self.tick_arm_animation();

        // Tick bundle cache
        let current_tick = self.ticks() as i64;
        // A second release of the item is what makes Java stop to drop the contents
        let release = self.bundle_cache.write().tick(current_tick);
        if release {
            self.release_item();
        }

        // Tick dialog manager (for timed dialogs)
        self.dialog_manager.tick(self);

        if let Some(origin) = self.origin() {
            crate::origin::tick(self, origin);
        }

        // Tick waypoint cache
        self.waypoint_cache.write().tick(self);

        // Flush all queued immediately packets (entity lerping, etc.)
        // Based on Java's: upstream.getSession().getPeer().sendPacketsImmediately(...)
        // Added in upstream commit 192c7551f for entity lerping
        self.flush_queued_immediately_packets();

        // Advance the fake attack cooldown indicator. Matches Java's placement: unconditional
        // (not gated on `game_should_update`), right before the tick counter increments.
        crate::util::cooldown_utils::tick_cooldown(self);
    }

    /// Update the ticking state (tick rate and frozen state)
    ///
    /// Based on Java's GeyserSession.updateTickingState() method.
    /// This is called when the server changes the tick rate or freezes ticking.
    pub fn update_ticking_state(&self, tick_rate: f32, frozen: bool) {
        // Clamp tick rate to valid range (1.0 to 10000.0)
        let tick_rate = tick_rate.clamp(1.0, 10000.0);
        *self.tick_rate.write() = tick_rate;
        self.ticking_frozen.store(frozen, Ordering::Release);
        self.start_ticking();
    }

    /// Set the number of step ticks
    ///
    /// Based on Java's GeyserSession.setStepTicks() method.
    /// Step ticks are used when the game is frozen to allow stepping forward.
    pub fn set_step_ticks(&self, step_ticks: i32) {
        self.step_ticks.store(step_ticks, Ordering::Release);
        tracing::debug!("Set step ticks: {}", step_ticks);
    }

    /// Get the current tick rate
    pub fn tick_rate(&self) -> f32 {
        *self.tick_rate.read()
    }

    /// Get milliseconds per tick
    ///
    /// Based on Java's `getMillisecondsPerTick()` which returns 1000f / tickRate.
    /// Default is 50ms (1000 / 20 ticks per second).
    pub fn milliseconds_per_tick(&self) -> f32 {
        1000.0 / self.tick_rate()
    }

    /// Get attack speed for cooldown calculations
    ///
    /// Based on Java's `getAttackSpeed()`.
    /// Default is 4.0 attacks per second.
    pub fn attack_speed(&self) -> f64 {
        *self.attack_speed.read()
    }

    /// Set attack speed (called when player attributes are updated)
    ///
    /// Based on Java's `setAttackSpeed(double attackSpeed)`.
    pub fn set_attack_speed(&self, attack_speed: f64) {
        *self.attack_speed.write() = attack_speed;
    }

    /// Get last hit time (for cooldown tracking)
    ///
    /// Based on Java's `getLastHitTime()`.
    pub fn last_hit_time(&self) -> Option<tokio::time::Instant> {
        *self.last_hit_time.lock()
    }

    /// Set last hit time (for cooldown tracking)
    ///
    /// Based on Java's `setLastHitTime(long lastHitTime)`.
    pub fn set_last_hit_time(&self, time: tokio::time::Instant) {
        *self.last_hit_time.lock() = Some(time);
    }

    /// Whether the attack cooldown indicator needs a clear/reset sent once it finishes.
    ///
    /// Based on Java's `isNeedAttackCooldownClear()`.
    pub fn need_attack_cooldown_clear(&self) -> bool {
        self.need_attack_cooldown_clear.load(Ordering::Acquire)
    }

    /// Based on Java's `setNeedAttackCooldownClear(boolean)`.
    pub fn set_need_attack_cooldown_clear(&self, value: bool) {
        self.need_attack_cooldown_clear.store(value, Ordering::Release);
    }

    /// Whether Geyser's integrated resource pack is active for this session.
    ///
    /// Based on Java's `integratedPackActive()`.
    pub fn integrated_pack_active(&self) -> bool {
        self.integrated_pack_active.load(Ordering::Acquire)
    }

    /// Based on Java's `integratedPackActive(boolean)`.
    pub fn set_integrated_pack_active(&self, value: bool) {
        self.integrated_pack_active.store(value, Ordering::Release);
    }

    /// Sends a key/value pair to the integrated resource pack's JSON UI, encoded as a `TIP`-type
    /// `TextPacket` the pack's client-side script parses.
    ///
    /// Ported from: `GeyserSession#sendJsonUIData`.
    pub fn send_json_ui_data(&self, key: &str, value: &str) {
        use bedrock_protocol_rs::packet::{TextPacket, TextType};

        let packet =
            TextPacket { text_type: TextType::Tip, message: format!("geyseropt:{key}:{value}"), ..Default::default() };
        self.send_packet(&packet);
    }

    /// Check if ticking is frozen
    pub fn is_ticking_frozen(&self) -> bool {
        self.ticking_frozen.load(Ordering::Acquire)
    }

    /// Get the current step ticks count
    pub fn step_ticks(&self) -> i32 {
        self.step_ticks.load(Ordering::Acquire)
    }

    // ==================== Animation Timing ====================

    /// Get the current tick count
    ///
    /// Based on Java's GeyserSession.getTicks() method.
    /// Used for timing arm swing animations and rate limiting.
    pub fn ticks(&self) -> u64 {
        self.ticks.load(Ordering::Acquire)
    }

    /// Increment the tick counter
    ///
    /// Called each game tick to advance the tick counter.
    pub fn increment_ticks(&self) {
        self.ticks.fetch_add(1, Ordering::AcqRel);
    }

    /// Get the Bedrock client's own tick counter (from the last `PlayerAuthInputPacket`).
    ///
    /// Based on Java's `GeyserSession.getClientTicks()`.
    pub fn client_ticks(&self) -> u64 {
        self.client_ticks.load(Ordering::Acquire)
    }

    /// Set the Bedrock client's own tick counter.
    ///
    /// Ported from: `BedrockPlayerAuthInputTranslator.translate()`'s
    /// `session.setClientTicks(packet.getTick())`.
    pub fn set_client_ticks(&self, ticks: u64) {
        self.client_ticks.store(ticks, Ordering::Release);
    }

    /// Get the tick when the player last hit air (missed swing)
    ///
    /// Based on Java's GeyserSession.getLastAirHitTick() method.
    pub fn last_air_hit_tick(&self) -> u64 {
        self.last_air_hit_tick.load(Ordering::Acquire)
    }

    /// Set the last air hit tick to the current tick
    ///
    /// Called when player performs a missed swing action.
    pub fn set_last_air_hit_tick(&self) {
        self.last_air_hit_tick.store(self.ticks(), Ordering::Release);
    }

    /// Increment and return the block break sequence number
    ///
    /// Used for ServerboundPlayerActionPacket sequence field.
    /// Each block digging action should use an incrementing sequence.
    pub fn increment_block_break_sequence(&self) -> i32 {
        self.block_break_sequence.fetch_add(1, Ordering::AcqRel)
    }

    // ==================== Form System ====================

    /// Get the form cache
    pub fn form_cache(&self) -> &FormCache {
        &self.form_cache
    }

    // ==================== Lodestone Cache ====================

    /// Get a lodestone position by tracking ID
    ///
    /// Based on Java's LodestoneCache.getPos() method.
    /// Returns None if the tracking ID is not found.
    /// The entry is removed from the cache after retrieval.
    pub fn get_lodestone_position(&self, tracking_id: i32) -> Option<super::cache::LodestonePos> {
        self.lodestone_cache.write().get_pos(tracking_id)
    }

    /// Store a lodestone position and return its tracking ID
    ///
    /// Based on Java's LodestoneCache.store() method.
    /// Called when translating lodestone compass item data.
    /// Returns the tracking ID assigned to this position.
    pub fn store_lodestone_position(&self, x: i32, y: i32, z: i32, dimension: &str) -> i32 {
        self.lodestone_cache.write().store(x, y, z, dimension)
    }

    /// Cache a lodestone from an inventory item
    ///
    /// Based on Java's LodestoneCache.cacheInventoryItem() method.
    /// This minimizes Bedrock's "pop-in" effect by reusing existing tracking IDs.
    /// Returns the tracking ID assigned to this position.
    pub fn cache_lodestone_inventory_item(&self, item_net_id: i32, x: i32, y: i32, z: i32, dimension: &str) -> i32 {
        self.lodestone_cache.write().cache_inventory_item(item_net_id, x, y, z, dimension)
    }

    /// Remove an item from the lodestone cache
    ///
    /// Called when an item is removed from inventory.
    pub fn remove_lodestone_item(&self, item_net_id: i32) {
        self.lodestone_cache.write().remove_item(item_net_id);
    }

    /// Send a lodestone position update to the Bedrock client
    ///
    /// Sends PositionTrackingDBServerBroadcastPacket with UPDATE action.
    /// Based on Java's BedrockPositionTrackingDBClientRequestTranslator.
    pub fn send_lodestone_update(&self, tracking_id: i32, pos: &super::cache::LodestonePos) {
        use bedrock_protocol_rs::packet::{BroadcastAction, PositionTrackingDBServerBroadcastPacket};

        let mut place = (pos.x, pos.y, pos.z);
        if let Some(origin) = self.origin() {
            origin.lodestone_sent(tracking_id, pos);
            place = origin.to_client().block(place);
        }

        // Convert Java dimension to Bedrock dimension ID
        let bedrock_dim = crate::util::dimension::java_to_bedrock(&pos.dimension);

        // Build the NBT tag with position data
        let tag = nbtx::Value::Compound(HashMap::from([
            ("dim".to_string(), nbtx::Value::Int(bedrock_dim)),
            ("id".to_string(), nbtx::Value::String(format!("0x{tracking_id:08X}"))),
            ("version".to_string(), nbtx::Value::Byte(1)),
            ("status".to_string(), nbtx::Value::Byte(0)),
            ("pos".to_string(), nbtx::Value::List([place.0, place.1, place.2].map(nbtx::Value::Int).to_vec())),
        ]));
        let tag = match nbtx::to_net_bytes(&tag) {
            Ok(tag) => tag,
            Err(error) => {
                tracing::error!("Failed to write the position of a lodestone: {error}");
                return;
            }
        };
        self.send_packet(&PositionTrackingDBServerBroadcastPacket {
            action: BroadcastAction::Update,
            tracking_id,
            tag,
        });

        tracing::debug!(
            "Sent lodestone update: id={}, pos=({}, {}, {}) in {} (bedrock_dim={})",
            tracking_id,
            pos.x,
            pos.y,
            pos.z,
            pos.dimension,
            bedrock_dim
        );
    }

    /// Send a lodestone not found response to the Bedrock client
    ///
    /// Sends PositionTrackingDBServerBroadcastPacket with NOT_FOUND action.
    /// Based on Java's BedrockPositionTrackingDBClientRequestTranslator.
    pub fn send_lodestone_not_found(&self, tracking_id: i32) {
        use bedrock_protocol_rs::packet::{BroadcastAction, PositionTrackingDBServerBroadcastPacket};

        self.send_packet(&PositionTrackingDBServerBroadcastPacket {
            action: BroadcastAction::NotFound,
            tracking_id,
            tag: Vec::new(),
        });

        tracing::debug!("Sent lodestone not found: id={}", tracking_id);
    }

    // ==================== Recipe Book ====================

    /// Send recipe book change settings to the Java server
    ///
    /// Based on Java's ServerboundRecipeBookChangeSettingsPacket.
    /// Sent when the player opens/closes the recipe book or toggles filtering.
    pub fn send_recipe_book_change_settings(&self, book_open: bool, filter_active: bool) {
        use geyserite_protocol_java::packets::serverbound::ServerboundRecipeBookChangeSettingsPacket;

        let packet = ServerboundRecipeBookChangeSettingsPacket::crafting(book_open, filter_active);
        self.send_java(ServerboundRecipeBookChangeSettingsPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Send a message to the Bedrock client (player)
    ///
    /// Based on Java's GeyserSession.sendMessage() method.
    pub fn send_message(&self, message: &str) {
        use bedrock_protocol_rs::packet::{TextPacket, TextType};

        let packet = TextPacket { text_type: TextType::Chat, message: message.to_string(), ..Default::default() };
        self.send_packet(&packet);
    }

    /// Send a chat message to the Java server
    ///
    /// Based on Java's GeyserSession.sendChat() method.
    pub fn send_chat(&self, message: &str) {
        use geyserite_protocol_java::packets::serverbound::ServerboundChatPacket;

        self.send_java_packet(&ServerboundChatPacket::new(message.to_owned()));
        // Chat content is arbitrary player input; retain only its size.
        log_sent_chat_message(message.len());
    }

    /// Runs a command of Geyser, or sends any other one to the Java server.
    pub fn send_command(&self, command: &str) {
        if crate::translator::text::is_too_long(command, self) {
            return;
        }
        let root = command.split(' ').next().unwrap_or_default();
        if let Some(registry) = Geyser::try_instance().and_then(Geyser::command_registry) {
            if registry.has_root(root) {
                if let Some(session) = self.get_arc() {
                    let source: Arc<dyn crate::command::GeyserCommandSource> = session;
                    registry.run_command(&source, command);
                }
                return;
            }
        }
        self.send_command_packet(command);
    }

    /// Sends a command to the Java server, even if Geyser has one with the same name.
    pub fn send_command_packet(&self, command: &str) {
        let packet = ServerboundChatCommandSignedPacket::new(command.to_owned());
        let sent = self.in_java_state(|_| {
            let packet = self.downstream.read().as_ref().and_then(|downstream| downstream.encode_command(&packet).ok());
            packet.is_some_and(|packet| self.send_raw_java(packet))
        });
        // Without a server, tests see it with the other packets
        #[cfg(test)]
        if !sent {
            self.send_java_packet(&packet);
        }
        log_command_delivery(command.len(), sent);
    }

    /// Send a respawn request to the Java server
    ///
    /// Called when the Bedrock client clicks respawn or finishes watching credits.
    /// Based on Java's ServerboundClientCommandPacket with ClientCommand.RESPAWN.
    pub fn send_respawn_request(&self) {
        use geyserite_protocol_java::packets::serverbound::{ClientCommand, ServerboundClientCommandPacket};

        let packet = ServerboundClientCommandPacket::new(ClientCommand::PerformRespawn);
        self.send_java(ServerboundClientCommandPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Send an arm swing animation to the Java server
    ///
    /// Based on Java's ServerboundPunchPacket. It is always the main hand.
    pub fn send_arm_swing(&self) {
        self.send_java(ServerboundPunchPacket::PACKET_ID, |_| {});
    }

    /// Send a cookie response to the Java server
    ///
    /// Based on Java's ServerboundCookieResponsePacket.
    pub fn send_cookie_response(&self, key: String, payload: Option<Vec<u8>>) {
        use geyserite_protocol_java::packets::serverbound::ServerboundCookieResponsePacket;

        let packet = ServerboundCookieResponsePacket::new(key, payload);
        self.send_java_packet(&packet);
    }

    /// Send chunk batch received acknowledgement to the Java server
    ///
    /// Based on Java's ServerboundChunkBatchReceivedPacket.
    pub fn send_chunk_batch_received(&self, chunks_per_tick: f32) {
        use geyserite_protocol_java::packets::serverbound::ServerboundChunkBatchReceivedPacket;

        self.send_java_packet(&ServerboundChunkBatchReceivedPacket::new(chunks_per_tick));
    }

    /// Tells the Java server that the client is ready for world data, after a respawn or dimension
    /// change
    pub fn send_player_loaded(&self) {
        self.send_java(ServerboundPlayerLoadedPacket::PACKET_ID, |buf| {
            ServerboundPlayerLoadedPacket::new().encode(buf);
        });
    }

    /// Send a player command to the Java server, like sprinting or leaving a bed
    pub fn send_player_command(&self, action: PlayerState) {
        self.send_java(ServerboundPlayerCommandPacket::PACKET_ID, |buf| {
            ServerboundPlayerCommandPacket::new(self.player_entity().entity_id(), action).encode(buf);
        });
    }

    /// Tells the Java server how strong a horse or nautilus jumps, 0 to 100
    pub fn send_horse_jump(&self, strength: i32) {
        self.send_java(ServerboundPlayerCommandPacket::PACKET_ID, |buf| {
            ServerboundPlayerCommandPacket::with_data(
                self.player_entity().entity_id(),
                PlayerState::StartHorseJump,
                strength,
            )
            .encode(buf);
        });
    }

    /// Send player abilities packet with flying state
    pub fn send_player_abilities_flying(&self, flying: bool) {
        self.send_java(ServerboundPlayerAbilitiesPacket::PACKET_ID, |buf| {
            ServerboundPlayerAbilitiesPacket::new(flying).encode(buf);
        });
    }

    /// Send a player action packet for block digging
    ///
    /// Based on Java's ServerboundPlayerActionPacket.
    /// Used for starting/canceling/finishing block digging.
    pub fn send_player_action(
        &self,
        status: geyserite_protocol_java::packets::serverbound::PlayerActionStatus,
        x: i32,
        y: i32,
        z: i32,
        face: geyserite_protocol_java::packets::serverbound::Direction,
        sequence: i32,
    ) {
        self.send_java(ServerboundPlayerActionPacket::PACKET_ID, |buf| {
            ServerboundPlayerActionPacket::new(status, x, y, z, face, sequence).encode(buf);
        });
    }

    /// Send an entity interact packet to the Java server
    ///
    /// Based on Java's ServerboundInteractPacket.
    ///
    /// Protocol 775 (26.1) removed the old `InteractAction` enum from
    /// `ServerboundInteractPacket` - it is now always a plain "interact" (attacking is a
    /// separate packet, see [`Self::send_entity_attack`]). This helper therefore no longer
    /// takes an action parameter.
    pub fn send_entity_interact(&self, entity_id: i32, hand: Hand) {
        self.send_entity_interact_at(entity_id, hand, (0.0, 0.0, 0.0));
    }

    /// Send an entity interaction with the click position relative to the entity's
    /// Bedrock-space position.
    ///
    /// Ported from `BedrockInventoryTransactionTranslator.processEntityInteraction`.
    pub fn send_entity_interact_at(&self, entity_id: i32, hand: Hand, (x, y, z): (f64, f64, f64)) {
        self.send_java(ServerboundInteractPacket::PACKET_ID, |buf| {
            ServerboundInteractPacket::interact_at(entity_id, x, y, z, hand, self.sneaking()).encode(buf);
        });
    }

    /// Send the ordered packet sequence produced by one Bedrock entity interaction.
    pub fn send_entity_interaction_sequence(&self, entity_id: i32, location: (f64, f64, f64), hands: Vec<Hand>) {
        for hand in hands {
            self.send_entity_interact_at(entity_id, hand, location);
        }
    }

    /// Send what a spectator clicked on, `None` for a click into the air
    pub fn send_spectator_entity_action(&self, entity_id: impl Into<Option<i32>>) {
        self.send_java(ServerboundSpectatorActionPacket::PACKET_ID, |buf| {
            ServerboundSpectatorActionPacket::new(entity_id.into()).encode(buf);
        });
    }

    /// Send an entity attack packet to the Java server
    ///
    /// Based on Java's `ServerboundAttackPacket`, new in protocol 775 (26.1) - split out of the
    /// old `ServerboundInteractPacket`'s `ATTACK` action (see [`Self::send_entity_interact`]).
    pub fn send_entity_attack(&self, entity_id: i32) {
        self.send_java(ServerboundAttackPacket::PACKET_ID, |buf| {
            ServerboundAttackPacket::new(entity_id).encode(buf);
        });
    }

    /// Release the currently using item (e.g., release bow, stop eating)
    ///
    /// Based on Java's GeyserSession.releaseItem() method.
    /// Sends ServerboundPlayerActionPacket with RELEASE_USE_ITEM action.
    pub fn release_item(&self) {
        use geyserite_protocol_java::packets::serverbound::{Direction, PlayerActionStatus};
        self.send_player_action(PlayerActionStatus::ReleaseUseItem, 0, 0, 0, Direction::Down, 0);
    }

    /// Use an item on a block (place block, interact with block)
    ///
    /// Based on Java's sending of ServerboundUseItemOnPacket.
    #[expect(clippy::too_many_arguments, reason = "the fields of the packet")]
    pub fn use_item_on(
        &self,
        hand: Hand,
        x: i32,
        y: i32,
        z: i32,
        face: geyserite_protocol_java::packets::serverbound::Direction,
        cursor_x: f32,
        cursor_y: f32,
        cursor_z: f32,
    ) {
        use geyserite_protocol_java::packets::serverbound::ServerboundUseItemOnPacket;

        tracing::debug!("[USE_ITEM_ON] at ({}, {}, {}) face={:?} hand={:?}", x, y, z, face, hand);
        let sequence = self.world_cache().next_prediction_sequence();

        let packet = ServerboundUseItemOnPacket::new(
            hand, x, y, z, face, cursor_x, cursor_y, cursor_z, false, // inside_block
            false, // world_border_hit
            sequence,
        );
        self.send_java(ServerboundUseItemOnPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Pick item from block (creative mode middle-click)
    ///
    /// Sends ServerboundPickItemFromBlockPacket to Java server.
    pub fn send_pick_item_from_block(&self, x: i32, y: i32, z: i32, include_data: bool) {
        use geyserite_protocol_java::packets::serverbound::ServerboundPickItemFromBlockPacket;

        let packet = ServerboundPickItemFromBlockPacket::new(x, y, z, include_data);
        self.send_java(ServerboundPickItemFromBlockPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Pick item from entity (creative mode middle-click on entity)
    ///
    /// Sends ServerboundPickItemFromEntityPacket to Java server.
    pub fn send_pick_item_from_entity(&self, entity_id: i32, include_data: bool) {
        use geyserite_protocol_java::packets::serverbound::ServerboundPickItemFromEntityPacket;

        let packet = ServerboundPickItemFromEntityPacket::new(entity_id, include_data);
        self.send_java(ServerboundPickItemFromEntityPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Send hotbar slot selection to the Java server
    ///
    /// Sends ServerboundSetCarriedItemPacket to Java server.
    pub fn send_set_carried_item(&self, slot: i16) {
        use geyserite_protocol_java::packets::serverbound::ServerboundSetCarriedItemPacket;

        let packet = ServerboundSetCarriedItemPacket::new(slot);
        self.send_java(ServerboundSetCarriedItemPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Send container close to the Java server
    ///
    /// Sends ServerboundContainerClosePacket to Java server.
    pub fn send_container_close(&self, container_id: i32) {
        use geyserite_protocol_java::packets::serverbound::ServerboundContainerClosePacket;
        let packet = ServerboundContainerClosePacket::new(container_id);
        self.send_java(ServerboundContainerClosePacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Send a trade selection to the Java server
    ///
    /// Sent when the player selects a trade from a villager's trade list.
    /// Sends ServerboundSelectTradePacket to Java server.
    pub fn send_select_trade(&self, slot: i32) {
        use geyserite_protocol_java::packets::serverbound::ServerboundSelectTradePacket;
        let packet = ServerboundSelectTradePacket::new(slot);
        self.send_java(ServerboundSelectTradePacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Records that the player attacked, for the attack cooldown indicator ticked in
    /// `GeyserSession::tick`.
    ///
    /// Bedrock doesn't natively support attack cooldown, so we fake it by sending a
    /// subtitle/actionbar message (or integrated-pack JSON UI update) with a progress
    /// indicator, every tick, until the cooldown finishes.
    ///
    /// Ported from: `CooldownUtils.setCooldownHitTime`.
    pub fn send_attack_cooldown(&self) {
        crate::util::cooldown_utils::set_cooldown_hit_time(self);
    }

    /// Send rename item packet to the Java server
    ///
    /// Used when renaming an item in an anvil. The server validates the rename
    /// and updates the result slot accordingly.
    ///
    /// # Arguments
    /// * `name` - The new name for the item (already validated/stripped)
    pub fn send_rename_item(&self, name: impl Into<String>) {
        use geyserite_protocol_java::packets::serverbound::ServerboundRenameItemPacket;
        let packet = ServerboundRenameItemPacket::new(name.into());
        self.send_java(ServerboundRenameItemPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Send container button click to the Java server
    ///
    /// Used for enchantment selection, lectern page turns, etc.
    pub fn send_container_button_click(&self, container_id: i32, button_id: i32) {
        use geyserite_protocol_java::packets::serverbound::ServerboundContainerButtonClickPacket;
        let packet = ServerboundContainerButtonClickPacket::new(container_id, button_id);
        self.send_java(ServerboundContainerButtonClickPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Send change game mode request to the Java server
    ///
    /// Requires operator permission level >= 2 on the server.
    pub fn send_change_game_mode(&self, mode: geyserite_protocol_java::packets::serverbound::GameMode) {
        use geyserite_protocol_java::packets::serverbound::ServerboundChangeGameModePacket;

        let packet = ServerboundChangeGameModePacket::new(mode);
        self.send_java(ServerboundChangeGameModePacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Send where the vehicle of the player is
    pub fn send_vehicle_move(&self, x: f64, y: f64, z: f64, yaw: f32, pitch: f32, on_ground: bool) {
        self.send_java(ServerboundMoveVehiclePacket::PACKET_ID, |buf| {
            ServerboundMoveVehiclePacket::new(x, y, z, yaw, pitch, on_ground).encode(buf);
        });
    }

    /// Tells the Java server that everything the client did in this tick was sent. Only sent at the
    /// end of the input of the client, as servers expect it right after the movement.
    pub fn send_client_tick_end(&self) {
        self.send_java(ServerboundClientTickEndPacket::PACKET_ID, |buf| {
            ServerboundClientTickEndPacket::new().encode(buf);
        });
    }

    // ==================== Upstream (Bedrock Client) Packet Sending ====================

    /// Queue a packet to the Bedrock client and report whether serialization and enqueueing worked.
    ///
    /// This method uses the new packet types from bedrock-protocol-rs crate.
    /// Packets are queued to a channel and sent asynchronously by a dedicated
    /// background task, ensuring reliable delivery and proper ordering.
    pub fn send_packet<P: bedrock_protocol_rs::packet::VersionedPacket>(&self, packet: &P) -> bool {
        // Most packets come here, and nobody else wants to see them
        if self.looks_at_packets() {
            return self.send_packet_with(packet, UpstreamSession::send);
        }
        self.send_unseen_packet(packet)
    }

    /// Sends a packet that only the client gets
    fn send_unseen_packet<P: bedrock_protocol_rs::packet::VersionedPacket>(&self, packet: &P) -> bool {
        let packet_id = P::packet_id();
        let upstream = self.upstream.read();
        let version = upstream.codec_version();
        let sent = with_written_packet(
            packet_id,
            |buf| packet.serialize(buf, version),
            |data| {
                if data.len() <= LARGEST_BORROWED {
                    upstream.send_borrowed(data)
                } else {
                    upstream.send(bytes::Bytes::copy_from_slice(data))
                }
            },
        );
        if sent == Some(false) {
            tracing::debug!("Not sending packet {packet_id}: the connection is closed");
        }
        sent == Some(true)
    }

    /// Whether what is sent to the client goes to somebody else as well
    fn looks_at_packets(&self) -> bool {
        #[cfg(feature = "packet-capture")]
        if self.packet_recorder().is_some() {
            return true;
        }
        cfg!(test) || self.network().has_packet_handlers()
    }

    fn send_packet_with<P: bedrock_protocol_rs::packet::VersionedPacket>(
        &self,
        packet: &P,
        send: fn(&UpstreamSession, bytes::Bytes) -> bool,
    ) -> bool {
        let packet_id = P::packet_id();
        let version = self.upstream.read().codec_version();
        let Some(data) = write_packet(packet_id, 0, |buf| packet.serialize(buf, version)) else { return false };
        let sent = self.send_packet_bytes(data, send);
        if !sent {
            tracing::debug!("Not sending packet {packet_id}: the connection is closed");
        }
        sent
    }

    /// Queues a packet that needs a lot of memory, which is only written once it is its turn. `size`
    /// is about how large it gets. It keeps its place among the others.
    ///
    /// `body` also tells where the parts are that other players get as well, see [`LargePacket::shared`].
    pub(crate) fn send_large_packet<P: bedrock_protocol_rs::packet::VersionedPacket>(
        &self,
        size: usize,
        body: impl Fn(
                &mut bytes::BytesMut,
                i32,
                &mut Vec<std::ops::Range<usize>>,
            ) -> bedrock_protocol_rs::types::ProtocolResult<()>
            + Send
            + 'static,
    ) -> bool {
        let packet_id = P::packet_id();
        let version = self.upstream.read().codec_version();
        let write = move || {
            let mut shared = Vec::new();
            let data = write_packet(packet_id, size, |buf| body(buf, version, &mut shared))?;
            Some(LargePacket { data, shared })
        };

        // Who looks at the packets has to see them at once
        let is_watched = self.network().has_packet_handlers();
        #[cfg(feature = "packet-capture")]
        let is_watched = is_watched || self.packet_recorder().is_some();
        if is_watched {
            return write().is_some_and(|packet| self.send_packet_bytes(packet.data, UpstreamSession::send));
        }
        #[cfg(test)]
        self.sent_packets.lock().extend(write().map(|packet| packet.data));

        let sent = self.upstream.read().send_large(write);
        if !sent {
            tracing::debug!("Not sending packet {packet_id}: the connection is closed");
        }
        sent
    }

    /// Sends a packet to the client in a batch of its own. It keeps its place among the others.
    ///
    /// Ported from: `GeyserSession.sendUpstreamPacketImmediately`
    pub fn send_packet_immediately<P: bedrock_protocol_rs::packet::VersionedPacket>(&self, packet: &P) {
        self.send_packet_with(packet, UpstreamSession::send_alone);
    }

    /// Tells the client how packets are compressed, and compresses everything after it
    pub async fn send_settings_and_enable_compression(
        &self,
        settings: &bedrock_protocol_rs::packet::NetworkSettingsPacket,
        level: u32,
    ) -> anyhow::Result<()> {
        use bedrock_protocol_rs::packet::{NetworkSettingsPacket, VersionedPacket};
        use bedrock_protocol_rs::types::VarIntWrite;

        let mut packet = bytes::BytesMut::new();
        packet.write_unsigned_var_int(NetworkSettingsPacket::packet_id());
        settings.serialize(&mut packet, self.protocol_version())?;
        let connection = self.upstream.read().connection();
        if let Some(packet) = self.before_bedrock_send(packet.freeze())? {
            connection.send_raw(packet).await?;
        }
        connection.enable_compression(settings.compression_threshold as usize, level);
        Ok(())
    }

    /// Enable Bedrock AES-CTR batch encryption after the plaintext handshake packet.
    pub fn enable_upstream_encryption(&self, key: [u8; 32]) -> anyhow::Result<()> {
        let connection = self.upstream.read().connection();
        connection.enable_encryption(key)?;
        Ok(())
    }

    /// Atomically sends the final plaintext handshake then enables Bedrock encryption.
    pub async fn send_handshake_and_enable_encryption(
        &self,
        packet: &bedrock_protocol_rs::packet::ServerToClientHandshakePacket,
        key: [u8; 32],
    ) -> anyhow::Result<()> {
        use bedrock_protocol_rs::packet::VersionedPacket;
        use bedrock_protocol_rs::types::VarIntWrite;
        use bytes::BytesMut;
        let mut buf = BytesMut::new();
        buf.write_unsigned_var_int(bedrock_protocol_rs::packet::ServerToClientHandshakePacket::packet_id());
        packet.serialize(&mut buf, self.upstream.read().protocol_version())?;
        let Some(data) = self.before_bedrock_send(buf.freeze())? else { return self.enable_upstream_encryption(key) };
        #[cfg(feature = "packet-capture")]
        if let Some(recorder) = self.packet_recorder() {
            let (packet_id, packet_name) = atomic_handshake_capture_metadata();
            recorder.record_bedrock_egress(packet_id, packet_name, self.debug_session_state_label(), &data);
        }
        let conn = self.upstream.read().connection();
        conn.send_raw_and_enable_encryption(data, key).await?;
        Ok(())
    }

    /// Whether the login still has to agree on a key for the Bedrock encryption. NetherNet does
    /// not, because DTLS already encrypts the data channel.
    pub fn uses_bedrock_encryption(&self) -> bool {
        self.upstream.read().connection().uses_bedrock_encryption()
    }

    /// Send a filter text response to the Bedrock client
    ///
    /// Based on Java's Geyser filter text handling.
    /// Sends the text back with from_server=true to indicate approval.
    pub fn send_filter_text_response(&self, text: String) {
        use bedrock_protocol_rs::packet::FilterTextPacket;

        let packet = FilterTextPacket::response(text);
        self.send_packet(&packet);
    }

    /// Queue a packet to be sent after the StartGame packet
    ///
    /// Based on Java's UpstreamSession.queuePostStartGamePacket() method.
    /// Some packets must wait until after the client receives StartGame.
    pub fn queue_post_start_game_packet<P: bedrock_protocol_rs::packet::VersionedPacket>(&self, packet: &P) {
        // If StartGame has already been sent, just send immediately
        if self.sent_spawn_packet.load(Ordering::SeqCst) {
            self.send_packet(packet);
        } else {
            // Serialize the packet WITH packet ID header (same as send_packet)
            use bedrock_protocol_rs::types::VarIntWrite;
            use bytes::BytesMut;

            let packet_id = P::packet_id();
            let protocol_version = self.upstream.read().codec_version();

            // Serialize: VarInt packet ID + packet data.
            //
            // The packet header is an UNSIGNED VarInt, per
            // BedrockPacketCodec_v3.encodeHeader's `VarInts.writeUnsignedInt(buf, header)`.
            // Using the signed (zigzag) writer here doubled every packet ID, so
            // every post-StartGame packet reached the client under a different
            // packet's ID and failed to parse.
            let mut buf = BytesMut::new();
            buf.write_unsigned_var_int(packet_id);
            if let Err(e) = packet.serialize(&mut buf, protocol_version) {
                tracing::error!("[QUEUE] Failed to serialize post-start-game packet: {}", e);
                return;
            }

            self.queue_post_start_game_bytes(buf.freeze());
        }
    }

    // ==================== Recipe System ====================

    /// Get the last recipe network ID
    ///
    /// Based on Java's `getLastRecipeNetId().get()` method.
    pub fn last_recipe_net_id(&self) -> i32 {
        self.last_recipe_net_id.load(Ordering::Acquire)
    }

    /// Set the last recipe network ID
    ///
    /// Based on Java's `getLastRecipeNetId().set()` method.
    pub fn set_last_recipe_net_id(&self, net_id: i32) {
        self.last_recipe_net_id.store(net_id, Ordering::Release);
    }

    /// Whether the next update-recipes packet must reset and rebuild Bedrock's base recipes.
    pub fn clean_recipes_required(&self) -> bool {
        self.recipe_cache.clean_recipes_required()
    }

    pub fn set_clean_recipes_required(&self, required: bool) {
        self.recipe_cache.set_clean_recipes_required(required);
    }

    /// The net id for a recipe that is made from the contents of an inventory
    ///
    /// Ported from: `getLastRecipeNetId().getAndIncrement()`
    pub fn next_recipe_net_id(&self) -> i32 {
        self.last_recipe_net_id.fetch_add(1, Ordering::AcqRel)
    }

    /// Return the next Bedrock item network ID, matching Java's `getAndIncrement()`.
    pub fn next_item_net_id(&self) -> i32 {
        self.item_net_id.fetch_add(1, Ordering::AcqRel)
    }

    /// Schedule a task 150ms from now, canceling (no-op'ing) any previously-scheduled
    /// container-output check.
    ///
    /// Ported from the cancel-then-reschedule pattern in
    /// `JavaContainerSetSlotTranslator.updateCraftingGrid`/`updateSmithingTableOutput`
    /// (`session.getContainerOutputFuture().cancel(false)` followed by
    /// `session.scheduleInEventLoop(..., 150, TimeUnit.MILLISECONDS)`). See
    /// `container_output_generation`'s doc comment for how the "cancel" effect is achieved here.
    pub fn schedule_container_output_check<F>(&self, task: F)
    where
        F: FnOnce(Arc<GeyserSession>) + Send + 'static,
    {
        let generation = self.container_output_generation.fetch_add(1, Ordering::AcqRel) + 1;
        self.schedule_in_event_loop(Duration::from_millis(150), move |session| {
            if session.container_output_generation.load(Ordering::Acquire) == generation {
                task(session);
            }
        });
    }

    /// Check if using old smithing table (pre-1.20 style)
    ///
    /// Based on Java's `isOldSmithingTable()` method.
    pub fn is_old_smithing_table(&self) -> bool {
        self.old_smithing_table.load(Ordering::Acquire)
    }

    /// Set whether using old smithing table
    ///
    /// Based on Java's `setOldSmithingTable()` method.
    pub fn set_old_smithing_table(&self, value: bool) {
        self.old_smithing_table.store(value, Ordering::Release);
    }

    // ==================== Experimental Features ====================

    /// Check if using experimental minecart logic
    ///
    /// Based on Java's experimental feature tracking.
    pub fn is_using_experimental_minecart_logic(&self) -> bool {
        self.using_experimental_minecart_logic.load(Ordering::Acquire)
    }

    /// Set whether using experimental minecart logic
    ///
    /// Based on Java's experimental feature tracking.
    pub fn set_using_experimental_minecart_logic(&self, using: bool) {
        self.using_experimental_minecart_logic.store(using, Ordering::Release);
    }

    // ==================== Commands System ====================

    pub fn set_command_names(&self, known: CommandNames, restricted: CommandNames) {
        *self.command_names.write() = [known, restricted].map(CommandNames::share);
    }

    /// Whether the Java server has this command
    pub fn is_known_command(&self, name: &str) -> bool {
        self.command_names.read()[0].contains(name)
    }

    /// Whether this command needs permissions, so that the player has to confirm it
    pub fn is_restricted_command(&self, name: &str) -> bool {
        self.command_names.read()[1].contains(name)
    }

    /// The worlds of the Java server
    pub fn levels(&self) -> Vec<String> {
        self.levels.read().clone()
    }

    pub fn set_levels(&self, levels: Vec<String>) {
        *self.levels.write() = levels;
    }

    // ==================== Cookie System ====================

    /// Get a cookie value by key
    ///
    /// Based on Java's `getCookies().get()` method.
    pub fn get_cookie(&self, key: &str) -> Option<Vec<u8>> {
        self.cookies.read().get(key).cloned()
    }

    /// Store a cookie value
    ///
    /// Based on Java's `getCookies().put()` method.
    pub fn set_cookie(&self, key: String, value: Vec<u8>) {
        self.cookies.write().insert(key, value);
    }

    /// Get all cookies
    ///
    /// Based on Java's `getCookies()` method.
    pub fn cookies(&self) -> HashMap<String, Vec<u8>> {
        self.cookies.read().clone()
    }

    // ==================== Dialog System ====================

    pub fn dialog_manager(&self) -> &DialogManager {
        &self.dialog_manager
    }

    fn dialogs_with_tag(&self, tag: &Tag<Arc<Dialog>>) -> Vec<Arc<Dialog>> {
        self.java_registries().tag(tag).cloned().collect()
    }

    /// Opens what the server adds to the pause menu
    pub fn open_pause_screen_additions(&self) {
        let additions = self.dialogs_with_tag(&DialogTag::PAUSE_SCREEN_ADDITIONS);
        match additions.as_slice() {
            [] if self.server_links().is_empty() => {}
            [] => self.dialog_manager.open_by_key(self, BuiltInDialog::SERVER_LINKS),
            [dialog] => self.dialog_manager.open_dialog(self, dialog.clone()),
            _ => self.dialog_manager.open_by_key(self, BuiltInDialog::CUSTOM_OPTIONS),
        }
    }

    pub fn open_quick_actions(&self) {
        let actions = self.dialogs_with_tag(&DialogTag::QUICK_ACTIONS);
        match actions.as_slice() {
            [] => {}
            [dialog] => self.dialog_manager.open_dialog(self, dialog.clone()),
            _ => self.dialog_manager.open_by_key(self, BuiltInDialog::QUICK_ACTIONS),
        }
    }

    /// Send a network stack latency packet to the Bedrock client with a callback
    ///
    /// Based on Java's `sendNetworkLatencyStackPacket(long timestamp, boolean ensureEventLoop, Runnable runnable)`
    /// Added in upstream commit 531221321.
    ///
    /// This is used for both keep alive and ping packets. The callback is stored in the
    /// latency_ping_cache and executed when the client responds with a NetworkStackLatencyPacket.
    ///
    /// # Arguments
    /// * `timestamp` - The timestamp to send (also used as a unique identifier)
    /// * `ensure_event_loop` - If true, the callback is wrapped to ensure it runs in the event loop
    /// * `callback` - The callback to execute when the client responds
    pub fn send_network_latency_stack_packet<F>(&self, timestamp: i64, ensure_event_loop: bool, callback: F)
    where
        F: FnOnce(&GeyserSession) + Send + Sync + 'static,
    {
        use bedrock_protocol_rs::packet::NetworkStackLatencyPacket;

        let ping: LatencyPing = if ensure_event_loop {
            Box::new(|session| session.ensure_in_event_loop(callback))
        } else {
            Box::new(callback)
        };
        self.latency_ping_cache.write().push_back(ping);
        if self.is_closed() {
            return self.forget_handlers();
        }

        // Send the latency packet to Bedrock client
        let latency_packet = NetworkStackLatencyPacket { timestamp, needs_response: true };
        self.send_packet(&latency_packet);
    }

    /// Poll the next latency ping callback from the cache
    ///
    /// Based on Java's `getLatencyPingCache().poll()` method.
    /// Returns None if the cache is empty.
    pub fn poll_latency_ping(&self) -> Option<LatencyPing> {
        self.latency_ping_cache.write().pop_front()
    }

    pub(super) fn clear_latency_pings(&self) {
        // They may do something when they are dropped, so not while this is locked
        let pings = std::mem::take(&mut *self.latency_ping_cache.write());
        drop(pings);
    }

    /// Check if the latency ping cache is empty
    pub fn latency_ping_cache_is_empty(&self) -> bool {
        self.latency_ping_cache.read().is_empty()
    }

    // ==================== Queued Immediately Packets ====================

    /// Get write access to the queued immediately packets list
    ///
    /// Based on Java's `getQueuedImmediatelyPackets()` method.
    /// Packets in this list are sent immediately at the end of each tick.
    /// Added in upstream commit 192c7551f for entity lerping.
    ///
    /// Usage: `session.queued_immediately_packets().push(serialized_packet);`
    pub fn queued_immediately_packets(&self) -> parking_lot::RwLockWriteGuard<'_, Vec<bytes::Bytes>> {
        self.queued_immediately_packets.write()
    }

    /// Queue a packet to be sent immediately at the end of this tick
    ///
    /// This is used by entity lerping to batch position updates.
    /// The packet will be serialized and queued for immediate sending.
    pub fn queue_packet_immediately<P: bedrock_protocol_rs::packet::VersionedPacket>(&self, packet: &P) {
        let version = self.upstream.read().codec_version();
        let data =
            with_written_packet(P::packet_id(), |buf| packet.serialize(buf, version), bytes::Bytes::copy_from_slice);
        let Some(data) = data else { return };
        #[cfg(test)]
        self.sent_packets.lock().push(data.clone());
        self.queued_immediately_packets.write().push(data);
    }

    /// Flush all queued immediately packets
    ///
    /// Called at the end of each tick to send all queued packets at once.
    /// Based on Java's `upstream.getSession().getPeer().sendPacketsImmediately(...)` call.
    pub(crate) fn flush_queued_immediately_packets(&self) {
        let packets = std::mem::take(&mut *self.queued_immediately_packets.write());
        let upstream = self.upstream.read();
        for packet in packets {
            upstream.send(packet);
        }
    }

    pub(super) fn clear_queued_immediately_packets(&self) {
        self.queued_immediately_packets.write().clear();
    }

    // ==================== Waypoint System ====================

    /// Get the waypoint cache for tracking waypoint markers
    ///
    /// Based on Java's `getWaypointCache()` method.
    pub fn waypoint_cache(&self) -> parking_lot::RwLockWriteGuard<'_, WaypointCache> {
        self.waypoint_cache.write()
    }

    /// Handle a waypoint packet (convenience method)
    ///
    /// Based on Java's `getWaypointCache().handlePacket()` method.
    pub fn handle_waypoint(
        &self,
        operation: super::cache::WaypointOperation,
        waypoint: crate::translator::protocol::java::tracked_waypoint::WaypointData,
    ) {
        self.waypoint_cache.write().handle_packet(self, operation, waypoint);
    }

    /// Clear all waypoints
    ///
    /// Based on Java's `getWaypointCache().clear()` method.
    pub fn clear_waypoints(&self) {
        self.waypoint_cache.write().clear();
    }

    /// Attach an already-tracked native waypoint to a newly spawned entity.
    pub fn waypoint_add_entity(&self, entity: &dyn Entity) {
        self.waypoint_cache.write().add_entity(self, entity);
    }

    /// Detach a native waypoint before its target entity is discarded.
    pub fn waypoint_remove_entity(&self, entity: &dyn Entity) {
        self.waypoint_cache.write().remove_entity(self, entity.uuid());
    }

    // ==================== Firework Rocket Elytra Boosting ====================

    /// Ported from: `FireworkEntity.setPlayerGliding(EntityMetadata<OptionalInt, ?>)`.
    ///
    /// `gliding_java_entity_id` is the metadata's `OptionalInt` value: `Some(id)` if the rocket
    /// is boosting some entity's elytra flight, `None` otherwise. In practice
    /// `attached_firework_rockets` only ever holds 0 or 1 geyser IDs at a time (Java's own
    /// comment: a rocket only ever boosts the local player), but it's modeled as a list to match
    /// Java's `CopyOnWriteArrayList` exactly, including its "was I the one that attached"
    /// semantics without needing a separate per-entity boolean field (this port has no per-type
    /// `FireworkEntity` struct - `FireworkRocket` lives in the generic entity bucket - so
    /// "was_attached" is derived from list membership instead of `this.attachedToSession`).
    pub fn set_firework_player_gliding(&self, rocket_geyser_id: u64, gliding_java_entity_id: Option<i32>) {
        let was_attached = {
            let mut rockets = self.attached_firework_rockets.write();
            let was_attached = rockets.contains(&rocket_geyser_id);
            rockets.retain(|&id| id != rocket_geyser_id);
            was_attached
        };

        if let Some(java_entity_id) = gliding_java_entity_id {
            if java_entity_id == self.player_entity().base().entity_id() {
                self.send_firework_elytra_boost(1_000_000);
                self.attached_firework_rockets.write().push(rocket_geyser_id);
                return;
            }
        }

        if was_attached && self.attached_firework_rockets.read().is_empty() {
            self.send_firework_elytra_boost(0);
        }
    }

    /// Ported from: `FireworkEntity.despawnEntity()`'s attached-rocket cleanup. Called at every
    /// entity-despawn call site alongside `waypoint_remove_entity`, matching Java's despawn
    /// override firing regardless of which code path removed the entity.
    pub fn despawn_firework_rocket(&self, rocket_geyser_id: u64) {
        let was_attached = {
            let mut rockets = self.attached_firework_rockets.write();
            let was_attached = rockets.contains(&rocket_geyser_id);
            rockets.retain(|&id| id != rocket_geyser_id);
            was_attached
        };
        if was_attached && self.attached_firework_rockets.read().is_empty() {
            self.send_firework_elytra_boost(0);
        }
    }

    /// Ported from: `FireworkEntity.sendElytraBoost(int)`.
    fn send_firework_elytra_boost(&self, duration: i32) {
        let packet = bedrock_protocol_rs::packet::MovementEffectPacket {
            entity_runtime_id: self.player_entity().geyser_id(),
            effect_type: bedrock_protocol_rs::packet::MovementEffectType::GlideBoost,
            duration,
            tick: self.client_ticks(),
        };
        self.send_packet(&packet);
    }

    // ==================== Dimension/World State ====================

    // ==================== Resource Pack Response ====================

    /// Send a command block update to the Java server
    ///
    /// Based on Java's ServerboundSetCommandBlockPacket.
    #[expect(clippy::too_many_arguments, reason = "the fields of the packet")]
    pub fn send_set_command_block(
        &self,
        x: i32,
        y: i32,
        z: i32,
        command: String,
        mode: geyserite_protocol_java::packets::serverbound::CommandBlockMode,
        track_output: bool,
        conditional: bool,
        automatic: bool,
    ) {
        use geyserite_protocol_java::packets::serverbound::ServerboundSetCommandBlockPacket;

        let packet =
            ServerboundSetCommandBlockPacket::new(x, y, z, command, mode, track_output, conditional, automatic);
        self.send_java(ServerboundSetCommandBlockPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Send a command block minecart update to the Java server
    ///
    /// Based on Java's ServerboundSetCommandMinecartPacket.
    pub fn send_set_command_minecart(&self, entity_id: i32, command: String, track_output: bool) {
        use geyserite_protocol_java::packets::serverbound::ServerboundSetCommandMinecartPacket;

        let packet = ServerboundSetCommandMinecartPacket::new(entity_id, command, track_output);
        self.send_java(ServerboundSetCommandMinecartPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Send a crafter slot state change to the Java server
    ///
    /// Used for toggling crafter slots between enabled/disabled.
    /// Based on Java's ServerboundContainerSlotStateChangedPacket.
    pub fn send_container_slot_state_changed(&self, slot_id: i32, container_id: i32, enabled: bool) {
        use geyserite_protocol_java::packets::serverbound::ServerboundContainerSlotStateChangedPacket;
        let packet = ServerboundContainerSlotStateChangedPacket::new(slot_id, container_id, enabled);
        self.send_java(ServerboundContainerSlotStateChangedPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Send a sign update to the Java server
    ///
    /// Used when a Bedrock client edits a sign.
    /// Based on Java's ServerboundSignUpdatePacket.
    pub fn send_sign_update(&self, x: i32, y: i32, z: i32, is_front_text: bool, lines: [String; 4]) {
        use geyserite_protocol_java::packets::serverbound::ServerboundSignUpdatePacket;

        let packet = ServerboundSignUpdatePacket::new(x, y, z, is_front_text, lines);
        self.send_java(ServerboundSignUpdatePacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Send a jigsaw block update to the Java server
    ///
    /// Used when a Bedrock client configures a jigsaw block.
    /// Based on Java's ServerboundSetJigsawBlockPacket.
    #[expect(clippy::too_many_arguments, reason = "the fields of the packet")]
    pub fn send_set_jigsaw_block(
        &self,
        x: i32,
        y: i32,
        z: i32,
        name: String,
        target: String,
        pool: String,
        final_state: String,
        joint_type: String,
    ) {
        use geyserite_protocol_java::packets::serverbound::ServerboundSetJigsawBlockPacket;

        // Bedrock doesn't have priority values yet, so we use 0 for both
        let packet = ServerboundSetJigsawBlockPacket::new(x, y, z, name, target, pool, final_state, joint_type, 0, 0);
        self.send_java(ServerboundSetJigsawBlockPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Send a keep alive response to the Java server
    ///
    /// Based on Java's ServerboundKeepAlivePacket.
    /// Called when the Bedrock client responds to a latency packet.
    ///
    /// Note: KeepAlive packets have different IDs in Configuration vs Game state:
    /// - Configuration state: serverbound ID 4
    /// - Game state: serverbound ID 0x1B (27)
    pub fn send_keep_alive_response(&self, id: i64) {
        self.send_java_packet(&geyserite_protocol_java::packets::serverbound::ServerboundKeepAlivePacket::new(id));
    }

    /// Send a pong response to the Java server
    ///
    /// Based on Java's ServerboundPongPacket.
    /// This is different from keep alive - it's a separate ping/pong mechanism
    /// used for latency measurement during gameplay.
    pub fn send_pong(&self, id: i32) {
        self.send_java_packet(&geyserite_protocol_java::packets::serverbound::ServerboundPongPacket::new(id));
    }

    /// Send a custom query answer to the Java server during login phase
    ///
    /// A vanilla client doesn't know any plugin messages in the login state,
    /// so it responds with null (None) for all queries. This is required for
    /// compatibility with mods like Fabric API.
    ///
    /// Based on Java's ServerboundCustomQueryAnswerPacket.
    pub fn send_custom_query_answer(&self, message_id: i32, data: Option<Vec<u8>>) {
        use geyserite_protocol_java::packets::serverbound::ServerboundCustomQueryAnswerPacket;

        let packet = ServerboundCustomQueryAnswerPacket::new(message_id, data);
        self.send_java_packet(&packet);
    }

    /// Get the pending/current Bedrock inventory ID
    ///
    /// Ported from: GeyserSession.getPendingOrCurrentBedrockInventoryId()
    ///
    /// Returns -1 if no inventory is pending.
    /// Used by NetworkStackLatencyTranslator to check if an inventory needs to be opened.
    pub fn pending_or_current_bedrock_inventory_id(&self) -> i32 {
        self.pending_bedrock_inventory_id.load(Ordering::Acquire)
    }

    /// Set the pending/current Bedrock inventory ID
    ///
    /// Ported from: GeyserSession.setPendingOrCurrentBedrockInventoryId()
    pub fn set_pending_or_current_bedrock_inventory_id(&self, id: i32) {
        self.pending_bedrock_inventory_id.store(id, Ordering::Release);
        tracing::trace!("Set pending/current bedrock inventory ID: {}", id);
    }

    /// Schedule URL image loading fix
    ///
    /// Schedules an UpdateAttributesPacket with EXPERIENCE_LEVEL after 500ms.
    /// This is a workaround for a Bedrock bug where form images don't load properly.
    /// Based on BedrockNetworkStackLatencyTranslator from Java Geyser.
    pub fn schedule_url_image_fix(&self) {
        use crate::entity::{BedrockAttribute, GeyserAttributeType};

        self.schedule_in_event_loop(Duration::from_millis(500), |session| {
            let player = session.player_entity();
            let level = GeyserAttributeType::ExperienceLevel;
            let attribute = BedrockAttribute::from_type(level, player.attribute_value(level));
            player.send_attributes(&session, attribute.as_slice());
        });
    }

    /// Schedule a task to run after a delay (in ticks)
    ///
    /// Convenience method that accepts a delay in game ticks instead of Duration.
    /// One tick is approximately 50ms at normal tick rate.
    ///
    /// # Arguments
    /// * `ticks` - Number of game ticks to wait
    /// * `task` - The closure to run
    pub fn schedule_in_event_loop_ticks<F>(&self, ticks: u32, task: F)
    where
        F: FnOnce(Arc<GeyserSession>) + Send + 'static,
    {
        let tick_duration = self.milliseconds_per_tick();
        let delay = Duration::from_millis((tick_duration * ticks as f32) as u64);
        self.schedule_in_event_loop(delay, task);
    }

    // ==================== Configuration Accessors ====================

    /// Check if player ping forwarding is enabled
    ///
    /// When enabled, keep alive packets are forwarded to the Bedrock client
    /// as NetworkStackLatencyPacket for accurate latency measurement.
    ///
    /// Based on Java's GeyserConfig.getGameplay().getForwardPlayerPing().
    pub fn forward_player_ping(&self) -> bool {
        Geyser::current_config().gameplay.forward_player_ping
    }

    /// Check if command suggestions are enabled
    ///
    /// When enabled, Java server commands are forwarded to the Bedrock client
    /// for autocomplete functionality.
    ///
    /// Based on Java's GeyserConfig.getGameplay().getCommandSuggestions().
    pub fn command_suggestions_enabled(&self) -> bool {
        Geyser::try_instance().map_or_else(Default::default, Geyser::config).gameplay.command_suggestions
    }

    /// Check if emotes are enabled
    ///
    /// When enabled, Bedrock emotes are broadcast to other players.
    /// Emotes are Bedrock-only - Java Edition has no equivalent.
    ///
    /// Based on Java's GeyserConfig.getGameplay().getEmotesEnabled().
    pub fn emotes_enabled(&self) -> bool {
        Geyser::current_config().gameplay.emotes_enabled
    }

    // ==================== Command System Methods ====================

    /// Get the player's UUID
    ///
    /// Returns the player's Java UUID, or a nil UUID if not yet authenticated.
    pub fn player_uuid(&self) -> Uuid {
        self.uuid.read().unwrap_or(Uuid::nil())
    }

    /// The UUID of this player in Bedrock's tab list, which is the one Bedrock logged in with.
    ///
    /// Ported from: `SessionPlayerEntity.getTabListUuid()`.
    pub fn tab_list_uuid(&self) -> Uuid {
        self.auth_chain_data().map(|auth| auth.identity.uuid).unwrap_or_else(|| self.player_uuid())
    }

    /// How many milliseconds the way to the client and back takes. Zero while that is unknown, before
    /// the client is in the world, and once it left.
    ///
    /// Ported from: `GeyserSession.ping()`.
    pub fn ping(&self) -> u128 {
        let upstream = self.upstream.read();
        if !upstream.is_initialized() || upstream.is_closed() {
            return 0;
        }
        upstream.connection().ping().as_millis()
    }

    /// Request to swap items between main hand and offhand
    ///
    /// Sends a ServerboundPlayerActionPacket with SwapItemInHand action.
    pub fn request_offhand_swap(&self) {
        use geyserite_protocol_java::packets::serverbound::{Direction, PlayerActionStatus};

        // Use the existing send_player_action method
        self.send_player_action(
            PlayerActionStatus::SwapItemInHand,
            0,               // x - doesn't matter for swap action
            0,               // y - doesn't matter for swap action
            0,               // z - doesn't matter for swap action
            Direction::Down, // face - doesn't matter for swap action
            0,               // sequence
        );
    }

    /// Drop item from held slot
    ///
    /// Sends a ServerboundPlayerActionPacket with DROP_ITEM or DROP_ITEM_STACK action.
    /// This is used when dropping items from the currently selected hotbar slot.
    /// For dropping from other slots, use `drop_item_from_slot` which uses container clicks.
    ///
    /// # Arguments
    /// * `drop_all` - If true, drops the entire stack. If false, drops one item.
    pub fn drop_held_item(&self, drop_all: bool) {
        use geyserite_protocol_java::packets::serverbound::{Direction, PlayerActionStatus};

        let status = if drop_all { PlayerActionStatus::DropItemStack } else { PlayerActionStatus::DropItem };

        self.send_player_action(
            status,
            0,               // x - doesn't matter for drop action
            0,               // y - doesn't matter for drop action
            0,               // z - doesn't matter for drop action
            Direction::Down, // face - doesn't matter for drop action
            0,               // sequence
        );

        // Update local inventory state
        {
            let inv = self.player_inventory().read();
            let held_slot = inv.held_item_slot();
            let hotbar_slot = held_slot + 36; // Convert to absolute slot index
            drop(inv);

            let mut inv = self.player_inventory().write();
            if drop_all {
                inv.clear_slot(hotbar_slot);
            } else {
                inv.decrement_slot(hotbar_slot, 1);
            }
        }
    }

    /// Request statistics from the Java server
    ///
    /// Sends a ServerboundClientCommandPacket with RequestStats action.
    pub fn request_statistics(&self) {
        use geyserite_protocol_java::packets::serverbound::{ClientCommand, ServerboundClientCommandPacket};

        let packet = ServerboundClientCommandPacket::new(ClientCommand::RequestStats);
        self.send_java(ServerboundClientCommandPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Get the advanced tooltips setting
    ///
    /// When enabled, items show additional debug info (like F3+H on Java).
    pub fn advanced_tooltips(&self) -> bool {
        self.advanced_tooltips.load(Ordering::Acquire)
    }

    /// Set the advanced tooltips setting
    pub fn set_advanced_tooltips(&self, enabled: bool) {
        self.advanced_tooltips.store(enabled, Ordering::Release);
    }

    /// Shows the advancements that the player looked at last.
    pub fn open_advancements_menu(&self) {
        self.advancements_cache.show(self);
    }

    pub fn game_rule_handler(&self) -> &GameRuleHandler {
        &self.game_rule_handler
    }
}

/// Chat text is never diagnostic output, regardless of address-logging configuration.
pub(crate) fn log_sent_chat_message(message_len: usize) {
    tracing::debug!("Sent chat message (message_len={message_len}, content=redacted)");
}

/// Commands can contain tokens or player-provided values, so diagnostics never include them.
pub(crate) fn log_command_delivery(command_len: usize, succeeded: bool) {
    if succeeded {
        tracing::debug!("Sent command (command_len={command_len}, content=redacted)");
    } else {
        tracing::error!("Failed to send command (command_len={command_len}, content=redacted)");
    }
}

// ==================== Packet Capture (Debug) ====================

impl GeyserSession {
    /// Initialize packet capture if enabled in config
    #[cfg(feature = "packet-capture")]
    pub fn init_packet_capture(&self, config: &crate::config::PacketCaptureConfig) {
        use geyserite_debug::{timeline::ClientInfo, PacketRecorder};

        if !config.enabled {
            return;
        }

        let session_id = format!("session_{}", self.session_id);

        // The recorder retains only the negotiated protocol. Do not copy client
        // identity or network values across the capture boundary.
        let client_info = ClientInfo {
            username: None,
            address: "redacted".to_owned(),
            protocol_version: self.protocol_version(),
            platform: None,
            version: None,
        };

        match PacketRecorder::new(session_id, client_info, config.clone()) {
            Ok(recorder) => {
                tracing::info!("Metadata-only packet capture enabled");
                *self.packet_recorder.write() = Some(recorder);
            }
            Err(e) => {
                tracing::warn!("Failed to initialize packet capture: {}", e);
            }
        }
    }

    /// Get the packet recorder if enabled
    #[cfg(feature = "packet-capture")]
    pub fn packet_recorder(&self) -> Option<Arc<geyserite_debug::PacketRecorder>> {
        self.packet_recorder.read().clone()
    }
}

/// Compares neither the net id nor the bytes of the NBT, as the client may write it in another order.
///
/// Ported from: `BaseItemData.equals`
fn looks_the_same(one: &bedrock_protocol_rs::packet::ItemData, other: &bedrock_protocol_rs::packet::ItemData) -> bool {
    let tag = |nbt: &[u8]| nbtx::from_le_bytes::<nbtx::Value, _>(&mut &*nbt).ok();
    one.runtime_id == other.runtime_id
        && one.count == other.count
        && one.damage == other.damage
        && one.blocking_ticks == other.blocking_ticks
        && one.can_place == other.can_place
        && one.can_break == other.can_break
        && (one.nbt_data == other.nbt_data || tag(&one.nbt_data).is_some_and(|nbt| Some(nbt) == tag(&other.nbt_data)))
}

/// Pure logic backing [`GeyserSession::debug_session_state_label`], split out so it's testable
/// without constructing a full session.
#[cfg(feature = "packet-capture")]
fn session_state_label(spawned: bool, logged_in: bool, logging_in: bool) -> &'static str {
    if spawned {
        "InGame"
    } else if logged_in || logging_in {
        "Configuration"
    } else {
        "Login"
    }
}

/// Writes a packet with its id. Nothing if that fails, which is logged. It only has the memory it needs, so `size`
/// only matters if the packet is large.
fn write_packet(
    packet_id: u32,
    size: usize,
    body: impl FnOnce(&mut bytes::BytesMut) -> bedrock_protocol_rs::types::ProtocolResult<()>,
) -> Option<bytes::Bytes> {
    if size <= LARGEST_KEPT {
        return with_written_packet(packet_id, body, bytes::Bytes::copy_from_slice);
    }
    let mut buf = bytes::BytesMut::with_capacity(size);
    write_with_id(packet_id, &mut buf, body).then(|| buf.freeze())
}

fn write_with_id(
    packet_id: u32,
    buf: &mut bytes::BytesMut,
    body: impl FnOnce(&mut bytes::BytesMut) -> bedrock_protocol_rs::types::ProtocolResult<()>,
) -> bool {
    use bedrock_protocol_rs::types::VarIntWrite;

    buf.write_unsigned_var_int(packet_id);
    if let Err(error) = body(buf) {
        tracing::error!("Failed to serialize packet {packet_id}: {error}");
        return false;
    }
    tracing::debug!(
        "[P→C] ID={packet_id} (0x{packet_id:02X}) Name={} Size={}",
        bedrock_protocol_rs::codec::packet_name(packet_id).unwrap_or("Unknown"),
        buf.len()
    );
    true
}

/// A packet with more bytes gets memory of its own at once
const LARGEST_BORROWED: usize = 1024;

/// What a thread keeps for the next packet it writes
const LARGEST_KEPT: usize = 16 * 1024;

thread_local! {
    static WRITTEN_PACKET: std::cell::RefCell<bytes::BytesMut> = std::cell::RefCell::default();
}

/// Writes a packet with its id into memory that only grows once, for somebody who doesn't need it for long
fn with_written_packet<T>(
    packet_id: u32,
    body: impl FnOnce(&mut bytes::BytesMut) -> bedrock_protocol_rs::types::ProtocolResult<()>,
    then: impl FnOnce(&[u8]) -> T,
) -> Option<T> {
    // Taken out, so that it doesn't matter if another packet is written meanwhile
    let mut buf = WRITTEN_PACKET.take();
    buf.clear();
    let result = write_with_id(packet_id, &mut buf, body).then(|| then(&buf));
    if buf.capacity() <= LARGEST_KEPT {
        WRITTEN_PACKET.set(buf);
    }
    result
}

#[cfg(feature = "packet-capture")]
fn atomic_handshake_capture_metadata() -> (u32, &'static str) {
    use bedrock_protocol_rs::packet::VersionedPacket;
    (bedrock_protocol_rs::packet::ServerToClientHandshakePacket::packet_id(), "ServerToClientHandshake")
}

#[cfg(all(test, feature = "packet-capture"))]
mod atomic_handshake_capture_tests {
    use super::atomic_handshake_capture_metadata;
    use bedrock_protocol_rs::packet::{ServerToClientHandshakePacket, VersionedPacket};
    #[test]
    fn atomic_handshake_uses_the_normalized_egress_capture_identity() {
        assert_eq!(
            atomic_handshake_capture_metadata(),
            (ServerToClientHandshakePacket::packet_id(), "ServerToClientHandshake")
        );
    }
}

#[cfg(all(test, feature = "packet-capture"))]
mod session_state_label_tests {
    use super::session_state_label;

    #[test]
    fn pre_login_is_login() {
        assert_eq!(session_state_label(false, false, false), "Login");
    }

    #[test]
    fn logging_in_but_not_yet_logged_in_is_configuration() {
        assert_eq!(session_state_label(false, false, true), "Configuration");
    }

    #[test]
    fn logged_in_but_not_yet_spawned_is_configuration() {
        assert_eq!(session_state_label(false, true, false), "Configuration");
    }

    #[test]
    fn spawned_is_in_game_regardless_of_login_flags() {
        assert_eq!(session_state_label(true, true, false), "InGame");
        assert_eq!(session_state_label(true, false, false), "InGame");
    }
}

#[cfg(test)]
mod connect_tests {
    use bedrock_protocol_rs::packet::{
        GameRuleValue, GameRulesChangedPacket, JigsawStructureDataPacket, SetCommandsEnabledPacket, StartGamePacket,
        SyncEntityPropertyPacket, UpdateAbilitiesPacket, UpdateAttributesPacket, VoxelShapesPacket,
    };

    use super::*;

    /// Nobody but the client sees most packets, which are then written in another way
    #[tokio::test]
    async fn the_client_gets_the_same_packet_if_nobody_else_sees_it() {
        use bedrock_protocol_rs::network::PacketCodec;
        use bedrock_protocol_rs::packet::{LevelChunkPacket, SetTimePacket};

        let mut listener = listener_for_test().await;
        let client = rak_rs::Client::default();
        let (client, connection) = tokio::join!(client.connect(listener.address()), listener.accept());
        let (client, session) = (client.unwrap(), GeyserSession::on_connection_for_test(connection.unwrap()));
        // Another place for each, or only the last one would be sent
        let chunk = |size: usize| LevelChunkPacket { chunk_x: size as i32, data: vec![7; size], ..Default::default() };
        // Around the size from which one gets memory of its own, and more than a thread keeps
        let chunks: Vec<_> = [1, 1000, 1010, 1020, 1030, 5000, 60_000].map(chunk).into();
        assert!(session.send_packet(&SetTimePacket { time: 5 }));
        chunks.iter().for_each(|chunk| assert!(session.send_packet(chunk)));
        let expected = session.sent_packets.lock().clone();
        assert_eq!(expected.len(), 8);
        let receive = async || {
            let mut received = Vec::new();
            while received.len() < expected.len() {
                let batch =
                    tokio::time::timeout(Duration::from_secs(20), client.recv()).await.unwrap().expect("disconnected");
                received.extend(PacketCodec::uncompressed().decode_batch(batch.slice(1..)).unwrap());
            }
            received
        };
        assert!(receive().await == expected);
        assert!(session.send_unseen_packet(&SetTimePacket { time: 5 }));
        chunks.iter().for_each(|chunk| assert!(session.send_unseen_packet(chunk)));
        assert!(receive().await == expected);
    }

    #[tokio::test]
    async fn every_session_tells_the_abilities_of_its_own_player() {
        crate::registry::Registries::load();
        for _ in 0..2 {
            let session = GeyserSession::shared_for_test().await;
            session.connect();
            let start = session.take_sent::<StartGamePacket>().pop().unwrap();
            session.send_adventure_settings();
            let abilities = session.take_sent::<UpdateAbilitiesPacket>().pop().unwrap();
            assert_eq!(abilities.unique_entity_id, start.unique_entity_id);
        }
    }

    #[tokio::test]
    async fn the_world_starts_with_what_the_config_says() {
        crate::registry::Registries::load();
        let session = GeyserSession::shared_for_test().await;
        session.connect();
        assert!(session.sent_spawn_packet());

        let start = session.take_sent::<StartGamePacket>().pop().unwrap();
        let gameplay = crate::config::GameplayConfig::default();
        assert_eq!(start.level_name, gameplay.server_name);
        assert_eq!(start.level_id, gameplay.server_name);
        assert_eq!(start.achievements_disabled, !gameplay.xbox_achievements_enabled);
        assert_eq!(start.commands_enabled, !gameplay.xbox_achievements_enabled);
        assert!(!start.world_template_id.is_nil());
        let commands = session.take_sent::<SetCommandsEnabledPacket>();
        assert_eq!(commands[0].commands_enabled, start.commands_enabled);

        assert_eq!(session.take_sent::<VoxelShapesPacket>().len(), 1);

        let speed = &session.take_sent::<UpdateAttributesPacket>()[0].attributes[0];
        assert_eq!((speed.name.as_str(), speed.value, speed.maximum), ("minecraft:movement", 0.1, 1024.0));

        let rules = session.take_sent::<GameRulesChangedPacket>().remove(0).game_rules;
        let rule = |name: &str| &rules.iter().find(|rule| rule.name == name).unwrap().value;
        assert!(matches!(rule("naturalregeneration"), GameRuleValue::Bool(false)));
        assert!(matches!(rule("keepinventory"), GameRuleValue::Bool(true)));
        assert!(matches!(rule("spawnradius"), GameRuleValue::Int(0)));
    }

    #[tokio::test]
    async fn the_time_goes_on_when_a_tick_fails() {
        use crate::entity::class::EntityClass;
        use crate::entity::{EntityBase, EntityDefinition, ENTITY_DEFINITIONS};

        static TICKED: AtomicU64 = AtomicU64::new(0);

        struct BrokenClass;

        impl EntityClass for BrokenClass {
            fn parent(&self) -> Option<&dyn EntityClass> {
                None
            }

            fn tick(&self, _: Cx) {
                TICKED.fetch_add(1, Ordering::Relaxed);
                panic!("a bug in an entity");
            }
        }

        struct Broken(EntityBase);

        impl Entity for Broken {
            fn base(&self) -> &EntityBase {
                &self.0
            }

            fn class(&self) -> &dyn EntityClass {
                &BrokenClass
            }

            fn definition(&self) -> &'static EntityDefinition {
                ENTITY_DEFINITIONS.get(JavaEntityType::Cow).unwrap()
            }
        }

        let session = GeyserSession::for_test().await;
        let broken: Arc<dyn Entity> = Arc::new(Broken(EntityBase::new(70)));
        assert!(session.spawn_entity(&broken));
        assert_eq!(session.entity_cache().read().tickable_count(), 1);
        let ticks = session.ticks();
        session.tick();
        session.tick();
        assert_eq!((session.ticks(), TICKED.load(Ordering::Relaxed)), (ticks + 2, 2));
    }

    #[tokio::test]
    async fn the_game_starts_with_what_the_version_needs() {
        Geyser::init(crate::config::GeyserConfig::default(), None);
        crate::registry::Registries::load();
        for (version, data_driven_blocks) in [(2168, 0), (2169, 0), (2193, 98), (2225, 98), (2259, 125)] {
            let session = GeyserSession::for_test().await;
            session.upstream().write().set_protocol_version(version);
            session.connect();
            assert_eq!(session.take_sent::<JigsawStructureDataPacket>().len(), 1, "v{version}");
            assert_eq!(session.take_sent::<VoxelShapesPacket>().len(), 1);
            let properties = session.take_sent::<SyncEntityPropertyPacket>();
            let mut entities: Vec<_> = properties
                .iter()
                .map(|packet| {
                    let data: nbtx::Value = nbtx::from_net_bytes(&mut packet.data.as_slice()).unwrap();
                    data.as_compound().unwrap()["type"].as_string().unwrap().to_owned()
                })
                .collect();
            entities.sort_unstable();
            // Each entity is there only once
            assert_eq!(
                entities.iter().map(|entity| entity.trim_start_matches("minecraft:")).collect::<Vec<_>>(),
                [
                    "armadillo",
                    "bee",
                    "chicken",
                    "copper_golem",
                    "cow",
                    "creaking",
                    "egg",
                    "frostbite",
                    "happy_ghast",
                    "pig",
                    "sulfur_cube",
                    "wolf",
                    "zombie_nautilus",
                ]
            );
            let start = session.take_sent::<StartGamePacket>().remove(0);
            let vanilla = start.block_properties.iter().filter(|block| block.name.starts_with("minecraft:"));
            assert_eq!(vanilla.count(), data_driven_blocks, "v{version}");
        }
    }

    /// The packets with the items are only made for the first player of a version. They have to be the
    /// same as if they were made for each of them.
    #[tokio::test]
    async fn players_of_a_version_share_the_packets_with_its_items() {
        use bedrock_protocol_rs::packet::{CreativeContentPacket, ItemComponentPacket, VersionedPacket};
        use bedrock_protocol_rs::types::VarIntWrite;

        fn written<P: VersionedPacket>(packet: P, codec: i32) -> bytes::Bytes {
            let mut bytes = bytes::BytesMut::new();
            bytes.write_unsigned_var_int(P::packet_id());
            packet.serialize(&mut bytes, codec).unwrap();
            bytes.freeze()
        }
        async fn join(protocol: i32, game: &str) -> (GeyserSession, [bytes::Bytes; 2]) {
            let session = GeyserSession::for_test().await;
            session.upstream().write().set_protocol_version(protocol);
            session.upstream().write().update_codec(game);
            session.connect();
            let sent = session.sent_packets.lock().clone();
            let item_packets = [ItemComponentPacket::packet_id(), CreativeContentPacket::packet_id()].map(|id| {
                let mut start = bytes::BytesMut::new();
                start.write_unsigned_var_int(id);
                let mut found = sent.iter().filter(|packet| packet.starts_with(&start));
                let packet = found.next().unwrap().clone();
                assert!(found.next().is_none());
                packet
            });
            (session, item_packets)
        }

        crate::registry::Registries::load();
        let versions = crate::network::SUPPORTED_PROTOCOLS.iter().map(|version| (version.protocol, ""));
        for (protocol, game) in versions.chain([(2168, "1.26.40")]) {
            let (session, first) = join(protocol, game).await;
            let (_, second) = join(protocol, game).await;
            let codec = session.upstream().read().codec_version();
            let mappings = session.item_mappings();
            let items = mappings.item_definitions(protocol).collect();
            let (groups, contents) = (mappings.creative_item_groups().collect(), mappings.creative_items().collect());
            let expected = [
                written(ItemComponentPacket { items }, codec),
                written(CreativeContentPacket::with_groups(groups, contents), codec),
            ];
            assert!(first == expected, "{protocol} {game}");
            let places = |packets: &[bytes::Bytes; 2]| packets.each_ref().map(|packet| packet.as_ptr());
            assert_eq!(places(&first), places(&second), "{protocol} {game}");
        }
    }

    #[tokio::test]
    async fn a_spectator_starts_the_game_as_a_survival_player() {
        use bedrock_protocol_rs::packet::{GameRuleValue, GameRulesChangedPacket, GameType, SetPlayerGameTypePacket};

        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        session.set_game_mode(3);
        session.upstream().write().set_protocol_version(2168);
        session.connect();
        assert_eq!(session.take_sent::<StartGamePacket>().remove(0).player_game_type, GameType::Survival);
        let game_types = session.take_sent::<SetPlayerGameTypePacket>();
        assert_eq!(game_types.last().unwrap().game_type, GameType::SurvivalViewer as i32);
        let rules = session.take_sent::<GameRulesChangedPacket>().remove(0).game_rules;
        let locator_bar = rules.iter().find(|rule| rule.name.eq_ignore_ascii_case("locatorBar")).unwrap();
        assert!(matches!(locator_bar.value, GameRuleValue::Bool(true)));
    }

    #[tokio::test]
    async fn another_slot_ends_the_use_of_the_item_in_the_main_hand() {
        use geyserite_protocol_java::packets::serverbound::Hand;

        let session = GeyserSession::for_test().await;
        session.set_spawned(true);
        let player = session.player_entity();
        for (slot, hand, still_used) in [(1, Hand::MainHand, false), (2, Hand::OffHand, true)] {
            player.set_used_item_hand(hand);
            player.base().set_flag(EntityFlag::UsingItem, true);
            session.switch_held_slot(slot);
            assert_eq!(player.base().get_flag(EntityFlag::UsingItem), still_used);
        }
    }

    #[test]
    fn there_are_no_jigsaw_structures() {
        // A compound with four lists of the type end and the length 0
        let data = no_jigsaw_structures();
        assert_eq!(data[..2], [10, 0]);
        let lists = [&b"\x07jigsaws"[..], b"\x0aprocessors", b"\x0estructure_sets", b"\x0etemplate_pools"];
        let lists: Vec<u8> = lists.iter().flat_map(|name| [&[9], *name, &[0, 0]].concat()).collect();
        assert_eq!(data[2..], [&lists[..], &[0]].concat());
    }
}

#[cfg(test)]
mod entity_identifiers_tests {
    use bedrock_protocol_rs::packet::{AvailableEntityIdentifiersPacket, VersionedPacket};
    use bedrock_protocol_rs::types::VarIntWrite;
    use bytes::BytesMut;

    #[test]
    fn test_entity_identifiers_serialization() {
        let identifiers = crate::resources::read("bedrock/entity_identifiers.dat").unwrap();
        println!("entity_identifiers.dat has {} bytes", identifiers.len());
        assert!(!identifiers.is_empty(), "entity_identifiers.dat should not be empty");

        let packet = AvailableEntityIdentifiersPacket::with_data(identifiers.to_vec());
        println!("Packet identifiers length: {} bytes", packet.identifiers.len());

        let mut buf = BytesMut::new();
        buf.write_unsigned_var_int(AvailableEntityIdentifiersPacket::packet_id());

        let result = packet.serialize(&mut buf, 776);
        assert!(result.is_ok(), "Serialization should succeed: {:?}", result.err());

        println!("Serialized buffer length: {} bytes", buf.len());
        println!("First 20 bytes: {:02X?}", &buf[..buf.len().min(20)]);

        // Packet ID 119 should be serialized as VarInt = 0x77
        assert_eq!(buf[0], 0x77, "First byte should be packet ID 119 (0x77)");
    }
}

/// Lets clients connect over RakNet
#[cfg(test)]
pub(crate) async fn listener_for_test() -> bedrock_protocol_rs::network::Listener {
    use bedrock_protocol_rs::network::nethernet::ServerStatus;
    use bedrock_protocol_rs::network::{Listener, ListenerConfig, RakNetConfig};

    let config = RakNetConfig {
        transport: ListenerConfig::default(),
        broadcast_port: 0,
        status: Box::new(|_| ServerStatus {
            motd: String::new(),
            sub_motd: String::new(),
            protocol: 0,
            version: String::new(),
            players: 0,
            max_players: 0,
            self_signed_auth: false,
        }),
        is_proxy: Box::new(|_| true),
        accepts: Box::new(|_, _| true),
    };
    Listener::bind("127.0.0.1:0".parse().unwrap(), config).await.unwrap()
}

#[cfg(test)]
mod ping_tests {
    use bedrock_protocol_rs::network::testing::slow_path;

    use super::*;

    #[tokio::test]
    async fn the_ping_is_the_one_of_the_connection_while_the_player_is_in_the_world() {
        let mut listener = listener_for_test().await;
        let path = slow_path(listener.address(), Duration::from_millis(30)).await;
        let client = rak_rs::Client::default();
        let (client, connection) = tokio::join!(client.connect(path), listener.accept());
        let _client = client.unwrap();
        let session = GeyserSession::on_connection_for_test(connection.unwrap());
        let connection = session.upstream().read().connection();
        while connection.ping().is_zero() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }

        assert_eq!(session.ping(), 0, "not in the world yet");
        session.set_upstream_initialized(true);
        assert!((60..1000).contains(&session.ping()), "{}", session.ping());
        session.upstream().write().close();
        assert_eq!(session.ping(), 0, "gone");
    }
}

#[cfg(test)]
mod write_packet_tests {
    use bedrock_protocol_rs::types::ProtocolError;
    use bytes::BufMut;

    use super::write_packet;
    use crate::test_allocator::allocations;

    #[test]
    fn packets_share_a_buffer_but_nothing_that_is_in_it() {
        let write = |byte: u8, count: usize| {
            write_packet(5, 0, |buf| {
                buf.put_bytes(byte, count);
                Ok(())
            })
            .unwrap()
        };
        let expected = |byte: u8, count: usize| [&[5], &vec![byte; count][..]].concat();
        let first = write(1, 100);
        let failed = write_packet(5, 0, |buf| {
            buf.put_bytes(9, 50);
            Err(ProtocolError::SerializeError("half of a packet".to_string()))
        });
        assert!(failed.is_none());
        let second = write(2, 10);
        let large = write(3, 100_000);
        let third = write(4, 20);
        assert_eq!(first, expected(1, 100));
        assert_eq!(second, expected(2, 10));
        assert_eq!(large, expected(3, 100_000));
        assert_eq!(third, expected(4, 20));

        // A packet can be written while another one is
        let outer = write_packet(5, 0, |buf| {
            buf.put_u8(7);
            assert_eq!(write(8, 3), expected(8, 3));
            Ok(())
        });
        assert_eq!(outer.unwrap(), expected(7, 1));

        // Only what the packet itself needs, without room for more
        write(1, 1000);
        assert_eq!(allocations(|| drop(write(1, 1000))), 1);
    }
}
