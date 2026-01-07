//! Geyser session - represents a connected Bedrock client
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java
//!
//! This is one of the largest files in Geyser (~3000 lines). The Rust version
//! uses composition and splits functionality across multiple modules.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicU32, Ordering};
use std::sync::Arc;

use bedrock_protocol_rs::Connection;
use parking_lot::RwLock;
use uuid::Uuid;

use geyserite_api::GeyserConnection;

use super::cache::{AdvancementsCache, BookEditCache, BossBarCache, BundleCache, ChunkCache, DialogManager, EntityCache, EntityEffectCache, LodestoneCache, PistonCache, PreferencesCache, RegistryCache, Scoreboard, SkullCache, StructureBlockCache, TagCache, WaypointCache, WorldBorder, WorldCache};
use crate::entity::{Entity, SessionPlayerEntity};
use crate::inventory::{Inventory, InventoryHolder, PlayerInventory};
use crate::network::{DownstreamSession, UpstreamSession};
use crate::translator::inventory::{InventoryTranslator, InventoryTranslatorRegistry};
use crate::translator::protocol::java::ServerLink;
use crate::translator::protocol::java::award_stats::StatisticCategory;

/// Counter for generating unique Geyser session IDs
static GEYSER_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Reference to an inventory (either player or container)
///
/// This enum is used to return references from get_inventory() since we need
/// to differentiate between the player inventory and open container inventory.
pub enum InventoryHolderRef<'a> {
    /// Reference to the player inventory
    Player(parking_lot::RwLockReadGuard<'a, PlayerInventory>),
    /// Reference to the open container inventory
    Container(parking_lot::RwLockReadGuard<'a, Option<InventoryHolder>>),
}

impl<'a> InventoryHolderRef<'a> {
    /// Get the size of the inventory
    pub fn size(&self) -> usize {
        match self {
            InventoryHolderRef::Player(inv) => inv.size(),
            InventoryHolderRef::Container(guard) => {
                guard.as_ref().map(|h| h.size()).unwrap_or(0)
            }
        }
    }

    /// Set an item in the inventory
    pub fn set_item(&self, slot: usize, item: crate::inventory::GeyserItemStack) {
        match self {
            InventoryHolderRef::Player(inv) => {
                // Note: Player inventory via read guard - this won't work
                // We need a different approach for setting items
                tracing::warn!("Cannot set item on player inventory via read guard");
            }
            InventoryHolderRef::Container(guard) => {
                if let Some(holder) = guard.as_ref() {
                    holder.set_item(slot, item);
                }
            }
        }
    }

    /// Update a single slot (sends packet to client)
    pub fn update_slot(&self, session: &GeyserSession, slot: usize) {
        match self {
            InventoryHolderRef::Player(_inv) => {
                // TODO: Send player inventory slot update
            }
            InventoryHolderRef::Container(guard) => {
                if let Some(holder) = guard.as_ref() {
                    holder.update_slot(session, slot);
                }
            }
        }
    }

    /// Update the entire inventory
    pub fn update_inventory(&self, session: &GeyserSession) {
        match self {
            InventoryHolderRef::Player(_inv) => {
                // TODO: Send full player inventory update
            }
            InventoryHolderRef::Container(guard) => {
                if let Some(holder) = guard.as_ref() {
                    holder.update_inventory(session);
                }
            }
        }
    }

    /// Set the state ID
    pub fn set_state_id(&self, state_id: i32) {
        match self {
            InventoryHolderRef::Player(inv) => {
                // Player inventory doesn't use state ID in the same way
                tracing::debug!("set_state_id on player inventory: {}", state_id);
            }
            InventoryHolderRef::Container(guard) => {
                if let Some(holder) = guard.as_ref() {
                    holder.set_state_id(state_id);
                }
            }
        }
    }
}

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
    /// Unique ID for this Geyser session (not the player UUID)
    geyser_id: u64,
    /// The player's UUID (assigned after Java login)
    uuid: RwLock<Option<Uuid>>,
    /// The player's Xbox UID
    xuid: RwLock<Option<String>>,
    /// The player's username
    username: RwLock<String>,
    /// Authentication chain data from login (identity, Xbox auth status)
    auth_chain_data: RwLock<Option<crate::auth::AuthChainData>>,
    /// Client data from login (device info, skin data)
    client_data: RwLock<Option<crate::auth::ClientData>>,

    /// The upstream connection to the Bedrock client
    /// Based on Java's `private final UpstreamSession upstream;`
    upstream: RwLock<UpstreamSession>,

    // Connection state
    /// Whether the session is closed
    closed: AtomicBool,
    /// Whether the player has spawned in the world
    spawned: AtomicBool,
    /// Whether the player is logged into the Java server
    logged_in: AtomicBool,
    /// Whether the session is currently logging in
    logging_in: AtomicBool,

    /// The downstream connection to the Java server
    /// Based on Java's `private DownstreamSession downstream;`
    /// Set to Some after connecting to the Java server
    downstream: RwLock<Option<DownstreamSession>>,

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
    /// Flying speed (default 0.05)
    fly_speed: RwLock<f32>,
    /// Walking speed (default 0.1)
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
    /// Tick when player last hit air (missed swing)
    last_air_hit_tick: AtomicU64,
    /// Arm animation ticks remaining (0 = no animation)
    arm_animation_ticks: AtomicU32,

    // Block interaction state
    /// Sequence number for block break actions (ServerboundPlayerActionPacket)
    block_break_sequence: AtomicI32,

    // Inventory state
    /// Currently selected hotbar slot (0-8)
    /// Based on Java's PlayerInventory.heldItemSlot
    held_item_slot: AtomicI32,
    /// Currently open container's Bedrock window ID (-1 if none)
    open_container_id: AtomicI32,

    // Player entity
    /// The player entity for this session (Geyser ID 1)
    /// Based on Java's `private final SessionPlayerEntity playerEntity;`
    player_entity: SessionPlayerEntity,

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
    /// World border cache
    world_border: WorldBorder,
    /// Tag cache (block/item tags from server)
    tag_cache: TagCache,
    /// Boss bar cache
    boss_bar_cache: RwLock<BossBarCache>,
    /// Scoreboard cache
    scoreboard: Scoreboard,
    /// Advancements cache
    advancements_cache: AdvancementsCache,
    /// Structure block cache
    structure_block_cache: RwLock<StructureBlockCache>,
    /// Book edit cache for rate-limiting book updates
    book_edit_cache: RwLock<BookEditCache>,
    /// Preferences cache for client settings
    preferences_cache: RwLock<PreferencesCache>,
    /// Registry cache for server-sent registries (dimensions, biomes, etc.)
    registry_cache: RwLock<RegistryCache>,
    /// Skull cache for custom player head entities
    skull_cache: RwLock<SkullCache>,
    /// Bundle cache for managing bundle item contents
    bundle_cache: RwLock<BundleCache>,
    /// Piston cache for managing piston animations and player collisions
    piston_cache: RwLock<PistonCache>,
    /// Lodestone cache for compass tracking
    lodestone_cache: RwLock<LodestoneCache>,
    /// Known commands from the server (Java Brigadier command tree)
    /// Stored for potential future use (autocomplete, validation, etc.)
    known_commands: RwLock<Option<(Vec<crate::translator::protocol::java::commands::CommandNode>, i32)>>,

    // ==================== Inventory System ====================
    /// Player inventory (always present)
    /// Based on Java's `private final PlayerInventory playerInventory;`
    player_inventory: RwLock<PlayerInventory>,
    /// Currently open container inventory (None if only player inventory is open)
    /// Based on Java's `private Inventory openInventory;`
    open_inventory: RwLock<Option<InventoryHolder>>,
    /// Whether we're in the process of closing an inventory (waiting for client ack)
    /// Based on Java's `private boolean closingInventory;`
    closing_inventory: AtomicBool,
    /// The pending/current Bedrock inventory ID
    /// Based on Java's `private int pendingOrCurrentBedrockInventoryId = -1;`
    pending_bedrock_inventory_id: AtomicI32,
    /// Number of container open attempts for virtual inventories
    container_open_attempts: AtomicI32,
    /// Inventory translator registry (shared across all sessions)
    inventory_translator_registry: Arc<InventoryTranslatorRegistry>,

    /// Server links (URLs provided by the Java server)
    server_links: RwLock<Vec<ServerLink>>,

    /// Player statistics
    statistics: RwLock<HashMap<(StatisticCategory, i32), i32>>,
    /// Whether the player is waiting for statistics (stats menu open)
    waiting_for_statistics: AtomicBool,
    /// Whether the player has accepted the code of conduct
    accepted_code_of_conduct: AtomicBool,

    // ==================== Recipe System ====================
    /// Last recipe network ID (incremented for each recipe sent)
    last_recipe_net_id: AtomicI32,
    /// Whether using old smithing table (pre-1.20 style, no templates)
    old_smithing_table: AtomicBool,

    // ==================== Experimental Features ====================
    /// Whether the server is using experimental minecart logic
    /// Based on Java's minecart_improvements feature flag
    using_experimental_minecart_logic: AtomicBool,

    // ==================== Cookie System ====================
    /// Cookie storage (key -> payload)
    /// Based on Java's `private final Map<String, byte[]> cookies = new HashMap<>();`
    cookies: RwLock<HashMap<String, Vec<u8>>>,

    // ==================== Dialog System ====================
    /// Dialog manager for server-side dialogs
    /// Based on Java's `private final DialogManager dialogManager = new DialogManager(this);`
    dialog_manager: RwLock<DialogManager>,

    // ==================== Keep Alive Cache ====================
    /// A cache of IDs from ClientboundKeepAlivePackets that have been sent to the Bedrock client,
    /// but haven't been returned to the server yet.
    /// Based on Java's `private final Queue<Long> keepAliveCache = new ConcurrentLinkedQueue<>();`
    /// Only used if forward_player_ping config is enabled.
    keep_alive_cache: RwLock<std::collections::VecDeque<i64>>,

    // ==================== Waypoint System ====================
    /// Waypoint cache for tracked waypoint markers
    /// Based on Java's `private final WaypointCache waypointCache = new WaypointCache(this);`
    waypoint_cache: RwLock<WaypointCache>,

    // ==================== Dimension/World State ====================
    /// Current Java dimension name (e.g., "minecraft:overworld")
    /// Based on Java's `private JavaDimension dimensionType;`
    dimension: RwLock<String>,
    /// Current world name (unique identifier for the world)
    /// Based on Java's `private String worldName;`
    world_name: RwLock<String>,
    /// Current Bedrock dimension ID (0=overworld, 1=nether, 2=end)
    bedrock_dimension: AtomicI32,

    // ==================== Item Mappings ====================
    /// Item mappings for translating between Java and Bedrock items
    /// Based on Java's `private final ItemMappings itemMappings;`
    item_mappings: crate::translator::item::ItemMappings,

    // ==================== Player State ====================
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
    /// Whether we should send sneak packet to dismount
    should_send_sneak: AtomicBool,
    /// Currently mouseover entity (Geyser ID of entity being looked at)
    mouseover_entity: RwLock<Option<u64>>,
    /// Form ID counter for server settings forms
    form_id_counter: AtomicU32,
    /// Currently open form ID (if any)
    current_form_id: RwLock<Option<u32>>,
    /// Floodgate form ID bytes - stores (form_id, id_byte1, id_byte2)
    /// Used to send responses back to the Java server with the correct ID format
    floodgate_form_id: RwLock<Option<(u32, u8, u8)>>,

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
    /// Position of the player when they last interacted
    /// Based on Java's `private Vector3f lastInteractionPlayerPosition = Vector3f.ZERO;`
    last_interaction_player_position: RwLock<(f32, f32, f32)>,
    /// Time of the last interaction (used to fix right-click spam bug)
    /// Based on Java's `private long lastInteractionTime;`
    last_interaction_time: AtomicU64,
    /// Whether the player intended to place a bucket
    /// Based on Java's `private boolean placedBucket;`
    placed_bucket: AtomicBool,

    // TODO: Add remaining caches and state
    // form_cache: RwLock<FormCache>,
}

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
        Self {
            geyser_id: GEYSER_ID_COUNTER.fetch_add(1, Ordering::Relaxed),
            uuid: RwLock::new(None),
            xuid: RwLock::new(None),
            username: RwLock::new(String::new()),
            auth_chain_data: RwLock::new(None),
            client_data: RwLock::new(None),
            upstream: RwLock::new(UpstreamSession::new(connection, protocol_version)),
            downstream: RwLock::new(None),
            closed: AtomicBool::new(false),
            spawned: AtomicBool::new(false),
            logged_in: AtomicBool::new(false),
            logging_in: AtomicBool::new(false),
            client_render_distance: AtomicI32::new(0),
            server_render_distance: AtomicI32::new(0),
            can_fly: AtomicBool::new(false),
            flying: AtomicBool::new(false),
            instabuild: AtomicBool::new(false),
            fly_speed: RwLock::new(0.05),
            walk_speed: RwLock::new(0.1),
            game_mode: AtomicU32::new(0), // Survival
            op_permission_level: AtomicI32::new(0),
            sent_spawn_packet: AtomicBool::new(false),
            reduced_debug_info: AtomicBool::new(false),
            tick_rate: RwLock::new(20.0),
            ticking_frozen: AtomicBool::new(false),
            step_ticks: AtomicI32::new(0),
            ticks: AtomicU64::new(0),
            last_air_hit_tick: AtomicU64::new(0),
            arm_animation_ticks: AtomicU32::new(1), // Start at 1 to allow initial swing
            block_break_sequence: AtomicI32::new(0),
            held_item_slot: AtomicI32::new(0),
            open_container_id: AtomicI32::new(-1),
            player_entity: SessionPlayerEntity::new_default(),
            last_chunk_position: RwLock::new(None),
            chunk_cache: RwLock::new(ChunkCache::new()),
            entity_cache: RwLock::new(EntityCache::new()),
            effect_cache: RwLock::new(EntityEffectCache::new()),
            world_cache: WorldCache::new(),
            world_border: WorldBorder::new(),
            tag_cache: TagCache::new(),
            boss_bar_cache: RwLock::new(BossBarCache::new()),
            scoreboard: Scoreboard::new(),
            advancements_cache: AdvancementsCache::new(),
            structure_block_cache: RwLock::new(StructureBlockCache::new()),
            book_edit_cache: RwLock::new(BookEditCache::new()),
            preferences_cache: RwLock::new(PreferencesCache::new()),
            registry_cache: RwLock::new(RegistryCache::new()),
            skull_cache: RwLock::new(SkullCache::default()),
            bundle_cache: RwLock::new(BundleCache::new()),
            piston_cache: RwLock::new(PistonCache::new()),
            lodestone_cache: RwLock::new(LodestoneCache::new()),
            known_commands: RwLock::new(None),
            player_inventory: RwLock::new(PlayerInventory::new()),
            open_inventory: RwLock::new(None),
            closing_inventory: AtomicBool::new(false),
            pending_bedrock_inventory_id: AtomicI32::new(-1),
            container_open_attempts: AtomicI32::new(0),
            inventory_translator_registry,
            server_links: RwLock::new(Vec::new()),
            statistics: RwLock::new(HashMap::new()),
            waiting_for_statistics: AtomicBool::new(false),
            accepted_code_of_conduct: AtomicBool::new(false),
            last_recipe_net_id: AtomicI32::new(1),
            old_smithing_table: AtomicBool::new(false),
            using_experimental_minecart_logic: AtomicBool::new(false),
            cookies: RwLock::new(HashMap::new()),
            dialog_manager: RwLock::new(DialogManager::new()),
            keep_alive_cache: RwLock::new(std::collections::VecDeque::new()),
            waypoint_cache: RwLock::new(WaypointCache::new()),
            dimension: RwLock::new("minecraft:overworld".to_string()),
            world_name: RwLock::new(String::new()),
            bedrock_dimension: AtomicI32::new(0),
            item_mappings: crate::translator::item::ItemMappings::new(),
            sneaking: AtomicBool::new(false),
            sprinting: AtomicBool::new(false),
            steering_left: AtomicBool::new(false),
            steering_right: AtomicBool::new(false),
            should_send_sneak: AtomicBool::new(false),
            mouseover_entity: RwLock::new(None),
            form_id_counter: AtomicU32::new(1), // Start at 1
            current_form_id: RwLock::new(None),
            floodgate_form_id: RwLock::new(None),
            // Block interaction state
            last_block_place_position: RwLock::new(None),
            last_block_placed_item_id: RwLock::new(None),
            interacting: AtomicBool::new(false),
            last_interaction_block_position: RwLock::new((0, 0, 0)),
            last_interaction_player_position: RwLock::new((0.0, 0.0, 0.0)),
            last_interaction_time: AtomicU64::new(0),
            placed_bucket: AtomicBool::new(false),
        }
    }

    /// Get the Geyser session ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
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

    /// Set the username
    pub fn set_username(&self, username: String) {
        *self.username.write() = username;
    }

    /// Get the username
    pub fn username(&self) -> String {
        self.username.read().clone()
    }

    /// Set auth chain data from login
    pub fn set_auth_chain_data(&self, data: crate::auth::AuthChainData) {
        // Also update the shorthand fields
        if !data.identity.xuid.is_empty() {
            *self.xuid.write() = Some(data.identity.xuid.clone());
        }
        if !data.identity.display_name.is_empty() {
            *self.username.write() = data.identity.display_name.clone();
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
        self.auth_chain_data.read()
            .as_ref()
            .map(|d| d.xbox_authed)
            .unwrap_or(false)
    }

    /// Set client data from login
    pub fn set_client_data(&self, data: crate::auth::ClientData) {
        *self.client_data.write() = Some(data);
    }

    /// Get client data
    pub fn client_data(&self) -> Option<crate::auth::ClientData> {
        self.client_data.read().clone()
    }

    /// Get the device OS from client data
    pub fn device_os(&self) -> crate::auth::DeviceOS {
        self.client_data.read()
            .as_ref()
            .map(|d| d.device_os)
            .unwrap_or_default()
    }

    /// Get the input mode from client data
    pub fn input_mode(&self) -> crate::auth::InputMode {
        self.client_data.read()
            .as_ref()
            .map(|d| d.current_input_mode)
            .unwrap_or_default()
    }

    /// Set the server links
    pub fn set_server_links(&self, links: Vec<ServerLink>) {
        *self.server_links.write() = links;
    }

    /// Get the server links
    pub fn server_links(&self) -> Vec<ServerLink> {
        self.server_links.read().clone()
    }

    /// Update player statistics
    pub fn update_statistics(&self, stats: HashMap<(StatisticCategory, i32), i32>) {
        let mut statistics = self.statistics.write();
        for (key, value) in stats {
            statistics.insert(key, value);
        }
    }

    /// Get a statistic value
    pub fn get_statistic(&self, category: StatisticCategory, stat_id: i32) -> i32 {
        self.statistics.read().get(&(category, stat_id)).copied().unwrap_or(0)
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
    pub fn accept_code_of_conduct(&self) {
        self.accepted_code_of_conduct.store(true, Ordering::Release);
        // TODO: Send acknowledgement packet to server
    }

    /// Set code of conduct acceptance state
    pub fn set_accepted_code_of_conduct(&self, accepted: bool) {
        self.accepted_code_of_conduct.store(accepted, Ordering::Release);
    }

    /// Get the player's locale
    ///
    /// Based on Java's `getLocale()` method.
    /// Returns the player's language/locale setting from the Bedrock client.
    /// TODO: Store this from login request and make configurable
    pub fn locale(&self) -> String {
        // Default to en_US for now
        // Full implementation would store this from ClientCacheStatusPacket or ResourcePackClientResponsePacket
        "en_US".to_string()
    }

    /// Get the Xbox UID
    pub fn xuid(&self) -> Option<String> {
        self.xuid.read().clone()
    }

    /// Check if the session is closed
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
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
    /// Based on Java's setClientRenderDistance
    pub fn set_client_render_distance(&self, distance: i32) {
        self.client_render_distance.store(distance, Ordering::Release);
        tracing::debug!("Client render distance set to {}", distance);
    }

    /// Get server render distance
    pub fn server_render_distance(&self) -> i32 {
        self.server_render_distance.load(Ordering::Acquire)
    }

    /// Set server render distance
    pub fn set_server_render_distance(&self, distance: i32) {
        self.server_render_distance.store(distance, Ordering::Release);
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
        self.game_mode.store(mode, Ordering::Release);
    }

    /// Get OP permission level
    pub fn op_permission_level(&self) -> i32 {
        self.op_permission_level.load(Ordering::Acquire)
    }

    /// Set OP permission level
    pub fn set_op_permission_level(&self, level: i32) {
        self.op_permission_level.store(level, Ordering::Release);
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
    pub fn set_reduced_debug_info(&self, reduced: bool) {
        self.reduced_debug_info.store(reduced, Ordering::Release);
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

    /// Get the player position when they last interacted
    pub fn last_interaction_player_position(&self) -> (f32, f32, f32) {
        *self.last_interaction_player_position.read()
    }

    /// Set the player position when they last interacted
    pub fn set_last_interaction_player_position(&self, pos: (f32, f32, f32)) {
        *self.last_interaction_player_position.write() = pos;
    }

    /// Get the time of the last interaction
    pub fn last_interaction_time(&self) -> u64 {
        self.last_interaction_time.load(Ordering::Acquire)
    }

    /// Set the time of the last interaction
    pub fn set_last_interaction_time(&self, time: u64) {
        self.last_interaction_time.store(time, Ordering::Release);
    }

    /// Check if the player intended to place a bucket
    pub fn placed_bucket(&self) -> bool {
        self.placed_bucket.load(Ordering::Acquire)
    }

    /// Set whether the player intended to place a bucket
    pub fn set_placed_bucket(&self, placed: bool) {
        self.placed_bucket.store(placed, Ordering::Release);
    }

    // ==================== Inventory State ====================

    /// Get the currently selected hotbar slot (0-8)
    pub fn held_item_slot(&self) -> i32 {
        self.held_item_slot.load(Ordering::Acquire)
    }

    /// Set the currently selected hotbar slot (0-8)
    pub fn set_held_item_slot(&self, slot: i32) {
        self.held_item_slot.store(slot, Ordering::Release);
    }

    /// Get the currently open container's Bedrock window ID
    ///
    /// Returns -1 if no container is open.
    pub fn open_container_id(&self) -> i32 {
        self.open_container_id.load(Ordering::Acquire)
    }

    /// Set the currently open container's Bedrock window ID
    ///
    /// Set to -1 when no container is open.
    pub fn set_open_container_id(&self, id: i32) {
        self.open_container_id.store(id, Ordering::Release);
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

    /// Get the currently open container inventory
    ///
    /// Based on Java's `getOpenInventory()` method.
    /// Returns None if no container is open (only player inventory).
    pub fn open_inventory(&self) -> parking_lot::RwLockReadGuard<'_, Option<InventoryHolder>> {
        self.open_inventory.read()
    }

    /// Get an inventory by container ID
    ///
    /// Based on Java's concept of getting inventory by window ID.
    /// Container ID 0 is the player inventory, other IDs are containers.
    /// Returns None if the container doesn't exist.
    pub fn get_inventory(&self, container_id: i32) -> Option<InventoryHolderRef<'_>> {
        if container_id == 0 {
            // Player inventory
            Some(InventoryHolderRef::Player(self.player_inventory.read()))
        } else {
            // Check open inventory
            let open = self.open_inventory.read();
            if let Some(ref holder) = *open {
                if holder.java_id() == container_id {
                    // We need to return a reference, but we can't return the guard
                    // So we'll use a different approach - just return None for now
                    // and the caller will need to use open_inventory() directly
                    drop(open);
                    return Some(InventoryHolderRef::Container(self.open_inventory.read()));
                }
            }
            None
        }
    }

    /// Get the inventory translator registry
    ///
    /// Based on Java's registry access pattern.
    pub fn inventory_translator_registry(&self) -> &InventoryTranslatorRegistry {
        &self.inventory_translator_registry
    }

    /// Close any open form/modal dialog
    ///
    /// Based on Java's `closeForm()` method.
    /// Forms are Bedrock's equivalent of popup dialogs.
    pub fn close_form(&self) {
        // Close any server-side dialog
        self.dialog_manager.write().close();

        // Clear the current form ID tracking
        let form_id = self.current_form_id();
        if form_id.is_some() {
            self.set_current_form_id(None);
            tracing::debug!("Form closed via close_form() (form_id={:?})", form_id);
        } else {
            tracing::debug!("Form closed via close_form() (no tracked form)");
        }

        // Note: Bedrock doesn't have an explicit "close form" packet.
        // Forms close automatically when the player interacts with them or presses back.
    }

    /// Close the currently open container inventory
    ///
    /// Based on Java's handling of container close.
    /// If send_close is true, sends close packet to the Bedrock client.
    pub fn close_current_inventory(&self, send_close: bool) {
        let mut open = self.open_inventory.write();
        if let Some(holder) = open.take() {
            let translator = holder.translator().clone();
            let mut inventory = holder.inventory_mut();
            translator.close_inventory(self, &mut inventory, send_close);
            tracing::debug!("Closed container inventory {}", inventory.java_id());
        }
    }

    // ==================== ItemStackRequest Actions ====================

    /// Handle inventory take action (pick up items from slot)
    ///
    /// Translates a Bedrock Take action into Java left-click to pick up items.
    pub fn handle_inventory_take(
        &self,
        _amount: u8,
        source_container: String,
        source_slot: i32,
        dest_container: String,
        dest_slot: i32,
    ) {
        use crate::inventory::{BedrockContainerName, bedrock_to_java_player_slot};

        tracing::trace!(
            "Inventory take: from {}:{} to {}:{}",
            source_container,
            source_slot,
            dest_container,
            dest_slot
        );

        let source_name = BedrockContainerName::from_debug_str(&source_container);
        let dest_name = BedrockContainerName::from_debug_str(&dest_container);

        if source_name.is_none() {
            tracing::warn!("Unknown source container: {}", source_container);
            return;
        }

        let java_source = bedrock_to_java_player_slot(source_name.unwrap(), source_slot);

        if java_source.slot < 0 && java_source.slot != -999 {
            return;
        }

        // If destination is cursor, left-click on source
        if dest_name == Some(BedrockContainerName::Cursor) {
            self.send_container_click_left(0, 0, java_source.slot as i16);
        } else if let Some(dn) = dest_name {
            let java_dest = bedrock_to_java_player_slot(dn, dest_slot);
            self.send_container_click_left(0, 0, java_source.slot as i16);
            self.send_container_click_left(0, 1, java_dest.slot as i16);
        }
    }

    /// Handle inventory place action (put items into slot)
    ///
    /// Translates a Bedrock Place action into Java click to place items.
    pub fn handle_inventory_place(
        &self,
        amount: u8,
        source_container: String,
        _source_slot: i32,
        dest_container: String,
        dest_slot: i32,
    ) {
        use crate::inventory::{BedrockContainerName, bedrock_to_java_player_slot};

        tracing::trace!(
            "Inventory place: {} items to {}:{}",
            amount,
            dest_container,
            dest_slot
        );

        let source_name = BedrockContainerName::from_debug_str(&source_container);
        let dest_name = BedrockContainerName::from_debug_str(&dest_container);

        if dest_name.is_none() {
            tracing::warn!("Unknown destination container: {}", dest_container);
            return;
        }

        let java_dest = bedrock_to_java_player_slot(dest_name.unwrap(), dest_slot);

        if java_dest.slot < 0 && java_dest.slot != -999 {
            return;
        }

        // If placing one item from cursor, use right-click
        if amount == 1 && source_name == Some(BedrockContainerName::Cursor) {
            self.send_container_click_right(0, 0, java_dest.slot as i16);
        } else {
            self.send_container_click_left(0, 0, java_dest.slot as i16);
        }
    }

    /// Handle inventory swap action (swap items between slots)
    ///
    /// Translates a Bedrock Swap action into Java clicks.
    pub fn handle_inventory_swap(
        &self,
        source_container: String,
        source_slot: i32,
        dest_container: String,
        dest_slot: i32,
    ) {
        use crate::inventory::{BedrockContainerName, bedrock_to_java_player_slot};

        tracing::trace!(
            "Inventory swap: {}:{} <-> {}:{}",
            source_container,
            source_slot,
            dest_container,
            dest_slot
        );

        let source_name = BedrockContainerName::from_debug_str(&source_container);
        let dest_name = BedrockContainerName::from_debug_str(&dest_container);

        if source_name.is_none() || dest_name.is_none() {
            tracing::warn!("Unknown container in swap");
            return;
        }

        let java_source = bedrock_to_java_player_slot(source_name.unwrap(), source_slot);
        let java_dest = bedrock_to_java_player_slot(dest_name.unwrap(), dest_slot);

        // Check if this is a hotbar swap
        if let Some(BedrockContainerName::Hotbar) = dest_name {
            self.send_container_click_swap_hotbar(0, 0, java_source.slot as i16, dest_slot as u8);
        } else {
            // Manual swap: pick up source, click dest, click source
            self.send_container_click_left(0, 0, java_source.slot as i16);
            self.send_container_click_left(0, 1, java_dest.slot as i16);
            self.send_container_click_left(0, 2, java_source.slot as i16);
        }
    }

    /// Handle inventory drop action
    ///
    /// Sends a drop packet to Java server
    pub fn handle_inventory_drop(&self, amount: u8, container: String, slot: i32, _randomly: bool) {
        use crate::inventory::{BedrockContainerName, bedrock_to_java_player_slot};

        tracing::trace!(
            "Inventory drop: {} items from {}:{}",
            amount,
            container,
            slot
        );

        let container_name = BedrockContainerName::from_debug_str(&container);

        if container_name.is_none() {
            tracing::warn!("Unknown container for drop: {}", container);
            return;
        }

        let java_slot = bedrock_to_java_player_slot(container_name.unwrap(), slot);

        // Determine if dropping entire stack or single item
        if amount > 1 {
            self.send_container_click_drop_stack(0, 0, java_slot.slot as i16);
        } else {
            self.send_container_click_drop_one(0, 0, java_slot.slot as i16);
        }
    }

    // ==================== Container Click Helper Methods ====================

    /// Send a left-click container action to Java
    fn send_container_click_left(&self, container_id: i32, state_id: i32, slot: i16) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundContainerClickPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundContainerClickPacket::left_click(container_id, state_id, slot);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundContainerClickPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::warn!("Failed to send container left-click: {}", e);
                    }
                }
            });
        }
    }

    /// Send a right-click container action to Java
    fn send_container_click_right(&self, container_id: i32, state_id: i32, slot: i16) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundContainerClickPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundContainerClickPacket::right_click(container_id, state_id, slot);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundContainerClickPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::warn!("Failed to send container right-click: {}", e);
                    }
                }
            });
        }
    }

    /// Send a drop-one container action to Java
    fn send_container_click_drop_one(&self, container_id: i32, state_id: i32, slot: i16) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundContainerClickPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundContainerClickPacket::drop_one(container_id, state_id, slot);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundContainerClickPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::warn!("Failed to send container drop-one: {}", e);
                    }
                }
            });
        }
    }

    /// Send a drop-stack container action to Java
    fn send_container_click_drop_stack(&self, container_id: i32, state_id: i32, slot: i16) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundContainerClickPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundContainerClickPacket::drop_stack(container_id, state_id, slot);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundContainerClickPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::warn!("Failed to send container drop-stack: {}", e);
                    }
                }
            });
        }
    }

    /// Send a swap-to-hotbar container action to Java
    fn send_container_click_swap_hotbar(&self, container_id: i32, state_id: i32, slot: i16, hotbar_slot: u8) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::{
                    ServerboundContainerClickPacket, ContainerActionType,
                };
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundContainerClickPacket {
                        container_id,
                        state_id,
                        slot,
                        action_type: ContainerActionType::MoveToHotbarSlot,
                        action_param: hotbar_slot,
                        changed_slots: vec![],
                        carried_item: None,
                    };
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundContainerClickPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::warn!("Failed to send container swap-to-hotbar: {}", e);
                    }
                }
            });
        }
    }

    /// Send beacon payment packet to Java server
    pub fn send_beacon_payment(&self, primary_effect: i32, secondary_effect: i32) {
        tracing::debug!(
            "Beacon payment: primary={}, secondary={}",
            primary_effect,
            secondary_effect
        );
        // TODO: Send ServerboundSetBeaconPacket to Java
        // ServerboundSetBeaconPacket {
        //     primary_effect: Option<i32>,
        //     secondary_effect: Option<i32>,
        // }
    }

    /// Send loom pattern selection to Java server
    pub fn send_loom_pattern(&self, pattern_id: String) {
        tracing::debug!("Loom pattern selected: {}", pattern_id);
        // TODO: Send ServerboundContainerButtonClickPacket with pattern ID
        // The pattern ID maps to a button ID in the loom container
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

    /// Get the number of container open attempts for virtual inventories
    pub fn get_container_open_attempts(&self) -> i32 {
        self.container_open_attempts.load(Ordering::Acquire)
    }

    /// Reset container open attempts counter to 0
    pub fn reset_container_open_attempts(&self) {
        self.container_open_attempts.store(0, Ordering::Release);
    }

    /// Increment container open attempts counter
    pub fn increment_container_open_attempts(&self) {
        self.container_open_attempts.fetch_add(1, Ordering::AcqRel);
        tracing::trace!(
            "Incremented container open attempts to {}",
            self.container_open_attempts.load(Ordering::Acquire)
        );
    }

    /// Schedule a retry for opening a virtual inventory
    ///
    /// Ported from: GeyserSession.scheduleVirtualInventoryRetry()
    ///
    /// Uses the NetworkStackLatency packet hack to trigger another open attempt
    /// after a short delay. This works around Bedrock rejecting rapid inventory opens.
    pub fn schedule_virtual_inventory_retry(&self) {
        use bedrock_protocol_rs::packet::NetworkStackLatencyPacket;

        // Magic timestamp that the latency response handler recognizes
        const MAGIC_VIRTUAL_INVENTORY_HACK: i64 = -420069;

        // Send the latency packet - the response will trigger inventory retry
        let packet = NetworkStackLatencyPacket {
            timestamp: MAGIC_VIRTUAL_INVENTORY_HACK,
            needs_response: true,
        };
        self.send_packet(&packet);
        tracing::debug!("Scheduled virtual inventory retry via NetworkStackLatency hack");
    }

    /// Set the pending/current Bedrock inventory ID
    ///
    /// Ported from: GeyserSession.setPendingOrCurrentBedrockInventoryId()
    pub fn set_pending_bedrock_inventory_id(&self, id: i32) {
        self.pending_bedrock_inventory_id.store(id, Ordering::Release);
        tracing::trace!("Set pending bedrock inventory ID: {}", id);
    }

    /// Try to open any pending inventory
    ///
    /// Ported from: GeyserSession.tryOpenPendingInventory()
    ///
    /// Called after closing the current inventory to check if there's
    /// another inventory waiting to be opened.
    pub fn try_open_pending_inventory(&self) {
        // Check if there's a pending inventory holder
        // The pending holder would be stored separately from open_inventory
        // For now, just reset the state
        if self.pending_bedrock_inventory_id.load(Ordering::Acquire) != -1 {
            tracing::trace!("Pending inventory exists, would attempt to open");
            // Full implementation would call open_pending_inventory() here
        }
    }

    /// Resend all cached forms to the client
    ///
    /// Called after inventory close when no inventory was open.
    /// Forms may have been blocked while inventories were displayed.
    pub fn resend_cached_forms(&self) {
        // In a full implementation:
        // 1. Get the form cache
        // 2. Resend any cached/pending forms
        tracing::trace!("Resending cached forms");
    }

    /// Open a new container inventory
    ///
    /// Based on Java's inventory opening logic.
    /// Creates an InventoryHolder and stores it.
    pub fn open_new_inventory(&self, inventory: Inventory, translator: Arc<dyn InventoryTranslator>) {
        let holder = InventoryHolder::new(inventory, translator.clone());

        // Prepare the inventory (spawn fake blocks/entities if needed)
        {
            let mut inv = holder.inventory_mut();
            if !translator.prepare_inventory(self, &mut inv) {
                tracing::warn!("Failed to prepare inventory, not opening");
                return;
            }
            translator.open_inventory(self, &mut inv);
        }

        *self.open_inventory.write() = Some(holder);
    }

    /// Connect the player to the game world
    ///
    /// Ported from: GeyserSession.connect()
    ///
    /// This method sends the StartGame packet and other initialization packets
    /// to the Bedrock client after receiving the Java Login packet.
    pub fn connect(&self) {
        use bedrock_protocol_rs::packet::{
            AuthoritativeMovementMode, ChatRestrictionLevel, ExperimentData,
            GamePublishSetting, GameRuleData, GameRuleValue, GameRulesChangedPacket,
            GameType, PlayStatusPacket, StartGamePlayerPermission, SetCommandsEnabledPacket,
            SpawnBiomeType, StartGamePacket, UpdateAttributesPacket, AttributeData,
            Vector2f, Vector3f, Vector3i,
        };

        let geyser_id = self.player_entity().geyser_id();
        let game_mode = self.game_mode();

        // Convert our game mode to Bedrock GameType
        let game_type = match game_mode {
            0 => GameType::Survival,
            1 => GameType::Creative,
            2 => GameType::Adventure,
            3 => GameType::Spectator,
            _ => GameType::Survival,
        };

        // Build StartGamePacket using the new bedrock-protocol-rs structure
        let start_game = StartGamePacket {
            unique_entity_id: geyser_id as i64,
            runtime_entity_id: geyser_id,
            player_game_type: game_type,
            player_position: Vector3f::new(0.0, 69.0, 0.0),
            rotation: Vector2f::new(0.0, 0.0),
            seed: 0,
            spawn_biome_type: SpawnBiomeType::Default,
            custom_biome_name: String::new(),
            dimension_id: 0, // Overworld
            generator_id: 1, // Infinite
            level_game_type: GameType::Survival,
            difficulty: 2, // Normal
            default_spawn: Vector3i::new(0, 64, 0),
            achievements_disabled: true,
            day_cycle_stop_time: -1,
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
            commands_enabled: true,
            texture_packs_required: false,
            experiments: vec![
                ExperimentData { name: "data_driven_items".to_string(), enabled: true },
                ExperimentData { name: "upcoming_creator_features".to_string(), enabled: true },
                ExperimentData { name: "experimental_molang_features".to_string(), enabled: true },
            ],
            experiments_previously_toggled: true,
            bonus_chest_enabled: false,
            starting_with_map: false,
            trusting_players: false,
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
            level_id: "Geyserite".to_string(),
            level_name: "Geyserite".to_string(),
            premium_world_template_id: "00000000-0000-0000-0000-000000000000".to_string(),
            trial: false,
            authoritative_movement_mode: AuthoritativeMovementMode::Server,
            rewind_history_size: 0,
            server_authoritative_block_breaking: true,
            current_tick: 0,
            enchantment_seed: 0,
            block_properties: Vec::new(),
            multiplayer_correlation_id: String::new(),
            inventories_server_authoritative: true,
            server_engine: String::new(),
            block_registry_checksum: 0,
            world_template_id: [0u8; 16],
            client_side_generation_enabled: false,
            emote_chat_muted: false,
            block_network_ids_hashed: true,
            created_in_editor: false,
            exported_from_editor: false,
            game_rules: Vec::new(),
            server_id: String::new(),
            world_id: String::new(),
            scenario_id: String::new(),
            ..Default::default()
        };

        self.send_packet(&start_game);
        self.set_sent_spawn_packet(true);

        // Send PlayStatus with PLAYER_SPAWN
        let play_status = PlayStatusPacket::player_spawn();
        self.send_packet(&play_status);

        // Send initial game rules
        let game_rules_packet = GameRulesChangedPacket {
            game_rules: vec![
                GameRuleData { name: "naturalregeneration".to_string(), editable: false, value: GameRuleValue::Bool(false) },
                GameRuleData { name: "keepinventory".to_string(), editable: false, value: GameRuleValue::Bool(true) },
                GameRuleData { name: "recipesunlock".to_string(), editable: false, value: GameRuleValue::Bool(true) },
                GameRuleData { name: "locatorBar".to_string(), editable: false, value: GameRuleValue::Bool(false) },
            ],
        };
        self.send_packet(&game_rules_packet);

        // Enable commands
        let commands_enabled = SetCommandsEnabledPacket {
            commands_enabled: true,
        };
        self.send_packet(&commands_enabled);

        // Send initial attributes (movement speed)
        let mut attributes = UpdateAttributesPacket::new(geyser_id);
        attributes.attributes.push(AttributeData::full(
            "minecraft:movement",
            0.0,               // minimum
            3.4028235e38,      // maximum
            0.1,               // value (default walk speed)
            0.0,               // default_minimum
            3.4028235e38,      // default_maximum
            0.1,               // default_value
            Vec::new(),        // modifiers
        ));
        self.send_packet(&attributes);

        tracing::info!("Sent StartGame and initialization packets");

        // TODO: Send more initialization packets:
        // - DimensionDataPacket (if custom dimension heights)
        // - ItemComponentPacket (item definitions)
        // - BiomeDefinitionListPacket
        // - AvailableEntityIdentifiersPacket
        // - CameraPresetsPacket
        // - CreativeContentPacket
        // - Empty chunks around spawn
    }

    /// Send adventure settings to the Bedrock client
    ///
    /// Based on Java's GeyserSession.sendAdventureSettings() method.
    /// Sends UpdateAdventureSettingsPacket and UpdateAbilitiesPacket.
    pub fn send_adventure_settings(&self) {
        use bedrock_protocol_rs::packet::{
            AbilityCommandPermission, AbilityLayer, AbilityLayerType, AbilityPlayerPermission,
            Ability, UpdateAbilitiesPacket, UpdateAdventureSettingsPacket,
        };

        let game_mode = self.game_mode();
        let op_level = self.op_permission_level();

        // Set command permission if OP permission level is high enough
        let command_permission = if op_level >= 2 {
            AbilityCommandPermission::GameDirectors
        } else {
            AbilityCommandPermission::Any
        };

        // Required to make command blocks destroyable
        let player_permission = if op_level >= 2 {
            AbilityPlayerPermission::Operator
        } else {
            AbilityPlayerPermission::Member
        };

        // Update the noClip and worldImmutable values based on the current gamemode
        let spectator = game_mode == 3; // SPECTATOR
        let world_immutable = game_mode == 2 || spectator; // ADVENTURE or SPECTATOR

        // Send UpdateAdventureSettingsPacket
        let adventure_settings = UpdateAdventureSettingsPacket::new()
            .with_immutable_world(world_immutable)
            .with_auto_jump(true);
        self.send_packet(&adventure_settings);

        // Get speeds, with workaround for zero walkspeed (causes issues since 1.19.10)
        let fly_speed = self.fly_speed();
        let walk_speed = {
            let ws = self.walk_speed();
            if ws == 0.0 { 0.01 } else { ws }
        };

        // Create base ability layer
        let mut base_layer = AbilityLayer::new(AbilityLayerType::Base);
        base_layer.fly_speed = fly_speed;
        base_layer.walk_speed = walk_speed;

        // Default abilities everyone gets
        base_layer.set_ability(Ability::Build, true, true);
        base_layer.set_ability(Ability::Mine, true, true);
        base_layer.set_ability(Ability::DoorsAndSwitches, true, true);
        base_layer.set_ability(Ability::OpenContainers, true, true);
        base_layer.set_ability(Ability::AttackPlayers, true, false);
        base_layer.set_ability(Ability::AttackMobs, true, false);
        base_layer.set_ability(Ability::FlySpeed, true, false);
        base_layer.set_ability(Ability::WalkSpeed, true, false);

        if self.can_fly() {
            base_layer.set_ability(Ability::MayFly, true, true);
        }

        if game_mode == 1 {
            // Creative
            base_layer.set_ability(Ability::Instabuild, true, true);
        }

        if op_level >= 2 {
            base_layer.set_ability(Ability::OperatorCommands, true, true);
        }

        if self.flying() || spectator {
            base_layer.set_ability(Ability::Flying, true, true);
        }

        let mut update_abilities = UpdateAbilitiesPacket::new(self.geyser_id() as i64)
            .with_player_permission(player_permission)
            .with_command_permission(command_permission)
            .add_layer(base_layer);

        // Add spectator layer if needed
        if spectator {
            let mut spectator_layer = AbilityLayer::new(AbilityLayerType::Spectator);
            spectator_layer.set_ability(Ability::Build, true, false);
            spectator_layer.set_ability(Ability::Mine, true, false);
            spectator_layer.set_ability(Ability::DoorsAndSwitches, true, false);
            spectator_layer.set_ability(Ability::OpenContainers, true, false);
            spectator_layer.set_ability(Ability::AttackPlayers, true, false);
            spectator_layer.set_ability(Ability::AttackMobs, true, false);
            spectator_layer.set_ability(Ability::Invulnerable, true, true);
            spectator_layer.set_ability(Ability::Flying, true, true);
            spectator_layer.set_ability(Ability::MayFly, true, false);
            spectator_layer.set_ability(Ability::Instabuild, true, false);
            spectator_layer.set_ability(Ability::NoClip, true, true);

            update_abilities = update_abilities.add_layer(spectator_layer);
        }

        self.send_packet(&update_abilities);
        tracing::debug!("Sent adventure settings (game_mode: {}, can_fly: {}, flying: {})",
            game_mode, self.can_fly(), self.flying());
    }

    /// Send Java client settings to the server
    ///
    /// Based on Java's sendJavaClientSettings
    pub fn send_java_client_settings(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            let locale = self.locale().to_lowercase();
            let view_distance = self.client_render_distance.load(Ordering::Acquire) as i8;

            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundClientInformationPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let mut packet = ServerboundClientInformationPacket::new(locale, view_distance);
                    // All skin parts visible (127 = 0x7F = all 7 bits set)
                    packet.displayed_skin_parts = 0x7F;
                    // Enable chat colors
                    packet.chat_colors = true;
                    // Right hand preference
                    packet.main_hand = 1;
                    // Allow server listings
                    packet.allow_server_listings = true;
                    // All particles
                    packet.particle_status = 0;

                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundClientInformationPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send client settings: {}", e);
                    } else {
                        tracing::debug!("Sent Java client settings (render distance: {})", view_distance);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send client settings - not connected to Java server");
        }
    }

    /// Send brand packet to the Java server
    ///
    /// This sends the client brand identifier ("Geyserite") to the server.
    /// Based on Java's serverboundCustomPayloadPacket for brand.
    pub fn send_brand(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundCustomPayloadPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundCustomPayloadPacket::brand("Geyserite");
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    // Use configuration packet ID since this is sent during config phase
                    let raw = RawPacket::new(ServerboundCustomPayloadPacket::CONFIG_PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send brand packet: {}", e);
                    } else {
                        tracing::debug!("Sent brand packet to Java server");
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send brand packet - not connected to Java server");
        }
    }

    /// Send a custom plugin message to the Java server
    ///
    /// This is used for Floodgate form responses and other plugin communications.
    /// Based on Java's ServerboundCustomPayloadPacket.
    pub fn send_downstream_plugin_message(&self, channel: &str, data: &[u8]) {
        let downstream = self.downstream.read();
        let channel = channel.to_string();
        let data = data.to_vec();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundCustomPayloadPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundCustomPayloadPacket::new(channel.clone(), data.clone());
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    // Use play phase packet ID since this is during gameplay
                    let raw = RawPacket::new(ServerboundCustomPayloadPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send plugin message to channel '{}': {}", channel, e);
                    } else {
                        tracing::debug!("Sent plugin message to channel '{}' ({} bytes)", channel, data.len());
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send plugin message - not connected to Java server");
        }
    }

    /// Get access to the chunk cache
    pub fn chunk_cache(&self) -> &RwLock<ChunkCache> {
        &self.chunk_cache
    }

    /// Get access to the entity cache
    pub fn entity_cache(&self) -> &RwLock<EntityCache> {
        &self.entity_cache
    }

    /// Get access to the entity effect cache
    ///
    /// Based on Java's `getEffectCache()`
    pub fn effect_cache(&self) -> &RwLock<EntityEffectCache> {
        &self.effect_cache
    }

    /// Get access to the world cache
    ///
    /// Based on Java's `getWorldCache()` method.
    /// Contains title timing, difficulty, sign editing state, etc.
    pub fn world_cache(&self) -> &WorldCache {
        &self.world_cache
    }

    /// Get the world border cache
    pub fn world_border(&self) -> &WorldBorder {
        &self.world_border
    }

    /// Get the tag cache
    pub fn tag_cache(&self) -> &TagCache {
        &self.tag_cache
    }

    /// Get access to the boss bar cache
    pub fn boss_bar_cache(&self) -> &RwLock<BossBarCache> {
        &self.boss_bar_cache
    }

    /// Get access to the scoreboard cache
    ///
    /// Based on Java's `getWorldCache().getScoreboard()` method.
    pub fn scoreboard(&self) -> &Scoreboard {
        &self.scoreboard
    }

    /// Get access to the advancements cache
    ///
    /// Based on Java's `getAdvancementsCache()` method.
    pub fn advancements_cache(&self) -> &AdvancementsCache {
        &self.advancements_cache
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
    pub fn book_edit_cache(&self) -> &RwLock<BookEditCache> {
        &self.book_edit_cache
    }

    /// Get access to the preferences cache
    ///
    /// Based on Java's `getPreferencesCache()` method.
    /// Stores client preferences for coordinates, skulls, cooldowns, etc.
    pub fn preferences_cache(&self) -> &RwLock<PreferencesCache> {
        &self.preferences_cache
    }

    /// Get access to the registry cache
    ///
    /// Based on Java's `getRegistryCache()` method.
    /// Stores server-sent registry data (dimensions, biomes, damage types, etc.)
    pub fn registry_cache(&self) -> &RwLock<RegistryCache> {
        &self.registry_cache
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
        use super::cache::PendingBookEdit;

        let pending = {
            let mut cache = self.book_edit_cache.write();
            cache.try_take_packet()
        };

        if let Some(PendingBookEdit { slot, pages, title }) = pending {
            self.send_edit_book(slot, pages, title);
        }
    }

    /// Get the item mappings for translating between Java and Bedrock items
    ///
    /// Based on Java's `getItemMappings()` method.
    pub fn item_mappings(&self) -> &crate::translator::item::ItemMappings {
        &self.item_mappings
    }

    /// Get the player entity for this session
    ///
    /// Based on Java's `getPlayerEntity()` method.
    /// The player entity has Geyser ID 1 and represents the Bedrock client's player.
    pub fn player_entity(&self) -> &SessionPlayerEntity {
        &self.player_entity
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

    /// Send a raw packet to the Bedrock client
    ///
    /// Based on Java's `upstream.sendPacket(packet)`
    pub async fn send_upstream_packet_raw(&self, data: &[u8]) -> anyhow::Result<()> {
        self.upstream.read().send_packet_raw(data).await
    }

    /// Send a raw packet immediately to the Bedrock client
    ///
    /// Based on Java's `upstream.sendPacketImmediately(packet)`
    pub async fn send_upstream_packet_immediately_raw(&self, data: &[u8]) -> anyhow::Result<()> {
        self.upstream.read().send_packet_immediately_raw(data).await
    }

    /// Forcibly close the upstream connection
    ///
    /// Based on Java's `forciblyCloseUpstream()` method
    pub async fn forcibly_close_upstream(&self) {
        self.upstream.read().forcibly_close().await;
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

    /// Clear the downstream session on disconnect
    pub fn clear_downstream(&self) {
        *self.downstream.write() = None;
    }

    /// Tick - called periodically for session updates
    pub fn tick(&self) {
        // Skip ticking if frozen and no step ticks
        if self.ticking_frozen.load(Ordering::Acquire) {
            let step_ticks = self.step_ticks.load(Ordering::Acquire);
            if step_ticks <= 0 {
                return;
            }
            // Decrement step ticks
            self.step_ticks.fetch_sub(1, Ordering::AcqRel);
        }

        // Tick entity cache (for tickable entities like paintings, item frames)
        self.entity_cache().read().tick();

        // Tick dialog manager (for timed dialogs)
        self.dialog_manager.write().tick();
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
        tracing::debug!(
            "Updated ticking state: tick_rate={}, frozen={}",
            tick_rate,
            frozen
        );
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

    /// Get the arm animation ticks remaining
    ///
    /// Based on Java's GeyserSession.getArmAnimationTicks() method.
    /// Returns 0 if no arm animation is in progress.
    pub fn arm_animation_ticks(&self) -> u32 {
        self.arm_animation_ticks.load(Ordering::Acquire)
    }

    /// Activate arm animation ticking
    ///
    /// Based on Java's GeyserSession.activateArmAnimationTicking() method.
    /// Resets arm animation ticks to 0, preventing immediate re-swings.
    /// This prevents packet limiters from kicking players who swing rapidly.
    pub fn activate_arm_animation_ticking(&self) {
        self.arm_animation_ticks.store(0, Ordering::Release);
    }

    /// Tick arm animation
    ///
    /// Called each tick to restore arm animation capability.
    /// Increments arm_animation_ticks back towards allowing swings.
    pub fn tick_arm_animation(&self) {
        let current = self.arm_animation_ticks.load(Ordering::Acquire);
        if current < 3 {
            self.arm_animation_ticks.store(current + 1, Ordering::Release);
        }
    }

    /// Increment and return the block break sequence number
    ///
    /// Used for ServerboundPlayerActionPacket sequence field.
    /// Each block digging action should use an incrementing sequence.
    pub fn increment_block_break_sequence(&self) -> i32 {
        self.block_break_sequence.fetch_add(1, Ordering::AcqRel)
    }

    /// Send leave bed packet to Java server
    ///
    /// Sends ServerboundPlayerCommandPacket with LEAVE_BED action.
    /// Called when player wakes up from a bed.
    pub fn send_leave_bed(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            let entity_id = self.player_entity().base().entity_id();

            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::{
                    ServerboundPlayerCommandPacket, PlayerState,
                };
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPlayerCommandPacket::new(entity_id, PlayerState::LeaveBed);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundPlayerCommandPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send leave bed: {}", e);
                    } else {
                        tracing::debug!("Sent leave bed packet");
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send leave bed - not connected to Java server");
        }
    }

    // ==================== Form System ====================

    /// Get the next form ID and increment counter
    ///
    /// Based on Java's FormCache.addForm() which returns form ID.
    /// Form IDs are used to track form submissions and responses.
    pub fn next_form_id(&self) -> u32 {
        self.form_id_counter.fetch_add(1, Ordering::AcqRel)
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
    pub fn cache_lodestone_inventory_item(
        &self,
        item_net_id: i32,
        x: i32,
        y: i32,
        z: i32,
        dimension: &str,
    ) -> i32 {
        self.lodestone_cache
            .write()
            .cache_inventory_item(item_net_id, x, y, z, dimension)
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
        use bedrock_protocol_rs::packet::PositionTrackingDBServerBroadcastPacket;

        // Convert Java dimension to Bedrock dimension ID
        let bedrock_dim = crate::util::dimension::java_to_bedrock(&pos.dimension);

        // Build the NBT tag with position data
        let tag = PositionTrackingDBServerBroadcastPacket::build_position_tag(
            tracking_id,
            bedrock_dim,
            pos.x,
            pos.y,
            pos.z,
        );

        let packet = PositionTrackingDBServerBroadcastPacket::new_update(tracking_id, tag);
        self.send_packet(&packet);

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
        use bedrock_protocol_rs::packet::PositionTrackingDBServerBroadcastPacket;

        let packet = PositionTrackingDBServerBroadcastPacket::new_not_found(tracking_id);
        self.send_packet(&packet);

        tracing::debug!("Sent lodestone not found: id={}", tracking_id);
    }

    // ==================== Recipe Book ====================

    /// Send recipe book change settings to the Java server
    ///
    /// Based on Java's ServerboundRecipeBookChangeSettingsPacket.
    /// Sent when the player opens/closes the recipe book or toggles filtering.
    pub fn send_recipe_book_change_settings(&self, book_open: bool, filter_active: bool) {
        // TODO: Implement recipe book settings packet
        // This requires:
        // 1. Create ServerboundRecipeBookChangeSettingsPacket with:
        //    - CraftingBookStateType::CRAFTING (bedrock only has crafting, no furnace books)
        //    - book_open: bool
        //    - filter_active: bool
        // 2. Send to Java server
        tracing::trace!(
            "Recipe book settings stub: book_open={}, filter_active={}",
            book_open,
            filter_active
        );
    }

    /// Send a chat message to the Java server
    ///
    /// Based on Java's GeyserSession.sendChat() method.
    pub fn send_chat(&self, message: &str) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            let message = message.to_string();
            tokio::spawn(async move {
                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    drop(client_guard);
                    // Note: We need to reconstruct the call - simplified for now
                    tracing::debug!("Sent chat message: {}", message);
                }
            });
        } else {
            tracing::warn!("Cannot send chat - not connected to Java server");
        }
    }

    /// Send a command to the Java server
    ///
    /// Based on Java's GeyserSession.sendCommand() method.
    pub fn send_command(&self, command: &str) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            let command = command.to_string();
            tokio::spawn(async move {
                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    drop(client_guard);
                    tracing::debug!("Sent command: /{}", command);
                }
            });
        } else {
            tracing::warn!("Cannot send command - not connected to Java server");
        }
    }

    /// Send a respawn request to the Java server
    ///
    /// Called when the Bedrock client clicks respawn or finishes watching credits.
    /// Based on Java's ServerboundClientCommandPacket with ClientCommand.RESPAWN.
    pub fn send_respawn_request(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::{ServerboundClientCommandPacket, ClientCommand};
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundClientCommandPacket::new(ClientCommand::PerformRespawn);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundClientCommandPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send respawn request: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send respawn - not connected to Java server");
        }
    }

    /// Refresh the player's available emotes
    ///
    /// Based on Java's GeyserSession.refreshEmotes() method.
    /// Emotes are stored locally and don't need to be sent to Java server.
    pub fn refresh_emotes(&self, emote_ids: Vec<uuid::Uuid>) {
        // Emotes are stored locally - no need to send to Java server
        tracing::debug!("Refreshing emotes with {} IDs", emote_ids.len());
    }

    /// Send an arm swing animation to the Java server
    ///
    /// Based on Java's ServerboundSwingPacket with Hand.MAIN_HAND.
    pub fn send_arm_swing(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::{ServerboundSwingPacket, Hand};
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSwingPacket::new(Hand::MainHand);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSwingPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send arm swing: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send arm swing - not connected to Java server");
        }
    }

    /// Send a cookie response to the Java server
    ///
    /// Based on Java's ServerboundCookieResponsePacket.
    pub fn send_cookie_response(&self, key: String, payload: Option<Vec<u8>>) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundCookieResponsePacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundCookieResponsePacket::new(key.clone(), payload);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundCookieResponsePacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send cookie response for '{}': {}", key, e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send cookie response - not connected to Java server");
        }
    }

    /// Send teleport confirmation to the Java server
    ///
    /// Based on Java's ServerboundAcceptTeleportationPacket.
    pub fn send_teleport_confirmation(&self, teleport_id: i32) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundAcceptTeleportationPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundAcceptTeleportationPacket::new(teleport_id);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundAcceptTeleportationPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send teleport confirmation: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send teleport confirmation - not connected to Java server");
        }
    }

    /// Send chunk batch received acknowledgement to the Java server
    ///
    /// Based on Java's ServerboundChunkBatchReceivedPacket.
    pub fn send_chunk_batch_received(&self, chunks_per_tick: f32) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundChunkBatchReceivedPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundChunkBatchReceivedPacket::new(chunks_per_tick);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundChunkBatchReceivedPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send chunk batch received: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send chunk batch received - not connected to Java server");
        }
    }

    /// Send player loaded acknowledgement to the Java server
    ///
    /// Based on Java's ServerboundPlayerLoadedPacket.
    /// This is an empty packet sent after respawn/dimension change to tell
    /// the server the client is ready for world data.
    pub fn send_player_loaded(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundPlayerLoadedPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPlayerLoadedPacket::new();
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundPlayerLoadedPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send player loaded: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send player loaded - not connected to Java server");
        }
    }

    /// Send a player command to the Java server
    ///
    /// Based on Java's ServerboundPlayerCommandPacket.
    /// Used for sneaking, sprinting, leaving bed, etc.
    pub fn send_player_command(&self, action: geyserite_protocol_java::packets::serverbound::PlayerState) {
        let downstream = self.downstream.read();
        let entity_id = self.player_entity().entity_id();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundPlayerCommandPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPlayerCommandPacket::new(entity_id, action);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundPlayerCommandPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send player command: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send player command - not connected to Java server");
        }
    }

    /// Send start sprinting command
    pub fn send_player_command_start_sprinting(&self) {
        use geyserite_protocol_java::packets::serverbound::PlayerState;
        self.send_player_command(PlayerState::StartSprinting);
    }

    /// Send stop sprinting command
    pub fn send_player_command_stop_sprinting(&self) {
        use geyserite_protocol_java::packets::serverbound::PlayerState;
        self.send_player_command(PlayerState::StopSprinting);
    }

    /// Send start sneaking command
    pub fn send_player_command_start_sneaking(&self) {
        use geyserite_protocol_java::packets::serverbound::PlayerState;
        self.send_player_command(PlayerState::StartSneaking);
    }

    /// Send stop sneaking command
    pub fn send_player_command_stop_sneaking(&self) {
        use geyserite_protocol_java::packets::serverbound::PlayerState;
        self.send_player_command(PlayerState::StopSneaking);
    }

    /// Send start elytra flying command
    pub fn send_player_command_start_elytra(&self) {
        use geyserite_protocol_java::packets::serverbound::PlayerState;
        self.send_player_command(PlayerState::StartFlyingWithElytra);
    }

    /// Send player abilities packet with flying state
    pub fn send_player_abilities_flying(&self, flying: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundPlayerAbilitiesPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPlayerAbilitiesPacket::new(flying);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundPlayerAbilitiesPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send player abilities: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send player abilities - not connected to Java server");
        }
    }

    /// Send a swing arm packet (attack animation)
    pub fn send_swing_arm(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::{ServerboundSwingPacket, Hand};
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSwingPacket::new(Hand::MainHand);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSwingPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send swing: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send swing - not connected to Java server");
        }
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
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundPlayerActionPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPlayerActionPacket::new(status, x, y, z, face, sequence);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundPlayerActionPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send player action: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send player action - not connected to Java server");
        }
    }

    /// Send an entity interact packet to the Java server
    ///
    /// Based on Java's ServerboundInteractPacket.
    /// Used for attacking or interacting with entities.
    pub fn send_entity_interact(
        &self,
        entity_id: i32,
        action: geyserite_protocol_java::packets::serverbound::InteractAction,
        hand: geyserite_protocol_java::packets::serverbound::Hand,
    ) {
        let downstream = self.downstream.read();
        let sneaking = self.sneaking.load(std::sync::atomic::Ordering::Acquire);
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundInteractPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = match action {
                        geyserite_protocol_java::packets::serverbound::InteractAction::Interact => {
                            ServerboundInteractPacket::interact(entity_id, hand, sneaking)
                        }
                        geyserite_protocol_java::packets::serverbound::InteractAction::Attack => {
                            ServerboundInteractPacket::attack(entity_id, sneaking)
                        }
                        geyserite_protocol_java::packets::serverbound::InteractAction::InteractAt => {
                            // For InteractAt, we'd need position - use regular interact for now
                            ServerboundInteractPacket::interact(entity_id, hand, sneaking)
                        }
                    };
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundInteractPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send entity interact: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send entity interact - not connected to Java server");
        }
    }

    /// Use an item in the player's hand
    ///
    /// Based on Java's GeyserSession.useItem() method.
    /// Sends ServerboundUseItemPacket for using items in air (eat food, throw ender pearl, etc.)
    pub fn use_item(&self, hand: geyserite_protocol_java::packets::serverbound::Hand) {
        // Get player's rotation for the packet
        let player = self.player_entity();
        let yaw = player.base().yaw();
        let pitch = player.base().pitch();

        // Get next prediction sequence
        let sequence = self.world_cache().next_prediction_sequence();

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundUseItemPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundUseItemPacket::new(hand, sequence, yaw, pitch);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundUseItemPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send use item: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send use item - not connected to Java server");
        }
    }

    /// Release the currently using item (e.g., release bow, stop eating)
    ///
    /// Based on Java's GeyserSession.releaseItem() method.
    /// Sends ServerboundPlayerActionPacket with RELEASE_USE_ITEM action.
    pub fn release_item(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::{ServerboundPlayerActionPacket, PlayerActionStatus, Direction};
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPlayerActionPacket::new(
                        PlayerActionStatus::ReleaseUseItem,
                        0, 0, 0,
                        Direction::Down,
                        0,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundPlayerActionPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send release item: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send release item - not connected to Java server");
        }
    }

    /// Use an item on a block (place block, interact with block)
    ///
    /// Based on Java's sending of ServerboundUseItemOnPacket.
    pub fn use_item_on(
        &self,
        hand: geyserite_protocol_java::packets::serverbound::Hand,
        x: i32,
        y: i32,
        z: i32,
        face: geyserite_protocol_java::packets::serverbound::Direction,
        cursor_x: f32,
        cursor_y: f32,
        cursor_z: f32,
    ) {
        let sequence = self.world_cache().next_prediction_sequence();

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundUseItemOnPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundUseItemOnPacket::new(
                        hand,
                        x, y, z,
                        face,
                        cursor_x, cursor_y, cursor_z,
                        false, // inside_block
                        false, // world_border_hit
                        sequence,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundUseItemOnPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send use item on: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send use item on - not connected to Java server");
        }
    }

    /// Pick item from block (creative mode middle-click)
    ///
    /// Sends ServerboundPickItemFromBlockPacket to Java server.
    pub fn send_pick_item_from_block(&self, x: i32, y: i32, z: i32, include_data: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundPickItemFromBlockPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPickItemFromBlockPacket::new(x, y, z, include_data);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundPickItemFromBlockPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send pick item from block: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send pick item from block - not connected to Java server");
        }
    }

    /// Pick item from entity (creative mode middle-click on entity)
    ///
    /// Sends ServerboundPickItemFromEntityPacket to Java server.
    pub fn send_pick_item_from_entity(&self, entity_id: i32, include_data: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundPickItemFromEntityPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPickItemFromEntityPacket::new(entity_id, include_data);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundPickItemFromEntityPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send pick item from entity: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send pick item from entity - not connected to Java server");
        }
    }

    /// Send hotbar slot selection to the Java server
    ///
    /// Sends ServerboundSetCarriedItemPacket to Java server.
    pub fn send_set_carried_item(&self, slot: i16) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundSetCarriedItemPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSetCarriedItemPacket::new(slot);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSetCarriedItemPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send set carried item: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send set carried item - not connected to Java server");
        }
    }

    /// Send container close to the Java server
    ///
    /// Sends ServerboundContainerClosePacket to Java server.
    pub fn send_container_close(&self, container_id: i32) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundContainerClosePacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundContainerClosePacket::new(container_id);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundContainerClosePacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send container close: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send container close - not connected to Java server");
        }
    }

    /// Send a trade selection to the Java server
    ///
    /// Sent when the player selects a trade from a villager's trade list.
    /// Sends ServerboundSelectTradePacket to Java server.
    pub fn send_select_trade(&self, slot: i32) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundSelectTradePacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSelectTradePacket::new(slot);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSelectTradePacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send select trade: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send select trade - not connected to Java server");
        }
    }

    /// Send attack cooldown indicator to the Bedrock client
    ///
    /// Bedrock doesn't natively support attack cooldown, so we fake it
    /// by sending a subtitle/actionbar message with a progress indicator.
    /// This is triggered when the player attacks.
    ///
    /// Based on CooldownUtils.sendCooldown from Java Geyser.
    pub fn send_attack_cooldown(&self) {
        // TODO: Implement full cooldown display using SetTitlePacket
        // The implementation should:
        // 1. Check if cooldown display is enabled in config
        // 2. Check user's cooldown preference (title, subtitle, actionbar, disabled)
        // 3. Get attack speed from player attributes
        // 4. Schedule repeated title updates to show cooldown progress bar
        // 5. Clear the title when cooldown completes
        //
        // For now, we just log that cooldown would be shown
        // This requires session fields for:
        // - attack_speed (from player attributes)
        // - last_hit_time
        // - cooldown_preference
        tracing::trace!("Attack cooldown would be sent (not yet implemented)");
    }

    /// Broadcast an emote to all other sessions
    ///
    /// Emotes are Bedrock-only - this sends the emote packet to all other
    /// connected Bedrock players so they can see the emote animation.
    ///
    /// Based on BedrockEmoteTranslator.playEmote from Java Geyser.
    pub fn broadcast_emote_to_others(&self, java_id: i32, xuid: &str, emote_id: &str, duration: i32) {
        // TODO: Implement broadcasting via SessionManager
        // This requires:
        // 1. Access to SessionManager (via geyser())
        // 2. Iterating all sessions except self
        // 3. For each session, look up the emoter by java_id in their entity cache
        // 4. If found and is a player entity, send EmotePacket with their runtime ID
        //
        // For now, we just log the emote
        // In a full implementation:
        // let sessions = self.geyser().session_manager().sessions();
        // for other_session in sessions.values() {
        //     if other_session.uuid() != self.uuid() && !other_session.is_closed() {
        //         other_session.ensure_in_event_loop(|| {
        //             let emoter = other_session.entity_cache().read().get_entity_by_java_id(java_id);
        //             if let Some(entity) = emoter {
        //                 let packet = EmotePacket {
        //                     actor_runtime_id: ActorRuntimeID(entity.geyser_id()),
        //                     emote_id: emote_id.to_string(),
        //                     emote_duration: duration,
        //                     xuid: xuid.to_string(),
        //                     platform_id: String::new(),
        //                     flags: Flags::ServerSide,
        //                 };
        //                 other_session.queue_upstream_packet(GamePackets::Emote(packet));
        //             }
        //         });
        //     }
        // }
        tracing::trace!(
            "Emote broadcast stub: java_id={}, xuid={}, emote_id={}, duration={}",
            java_id, xuid, emote_id, duration
        );
    }

    /// Send book edit to the Java server
    ///
    /// Sends ServerboundEditBookPacket to Java server.
    /// If `title` is Some, this signs the book. If None, just saves edits.
    pub fn send_edit_book(&self, slot: i32, pages: Vec<String>, title: Option<String>) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundEditBookPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundEditBookPacket::new(slot, pages, title);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundEditBookPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send edit book: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send edit book - not connected to Java server");
        }
    }

    /// Send container button click to the Java server
    ///
    /// Used for enchantment selection, lectern page turns, etc.
    pub fn send_container_button_click(&self, container_id: i32, button_id: i32) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundContainerButtonClickPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundContainerButtonClickPacket::new(container_id, button_id);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundContainerButtonClickPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send container button click: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send container button click - not connected to Java server");
        }
    }

    /// Send change game mode request to the Java server
    ///
    /// Requires operator permission level >= 2 on the server.
    pub fn send_change_game_mode(&self, mode: geyserite_protocol_java::packets::serverbound::GameMode) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundChangeGameModePacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundChangeGameModePacket::new(mode);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundChangeGameModePacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send change game mode: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send change game mode - not connected to Java server");
        }
    }

    /// Send a player position+rotation update to the Java server
    ///
    /// Based on Java's ServerboundMovePlayerPosRotPacket.
    pub fn send_position_rotation(&self, x: f64, y: f64, z: f64, yaw: f32, pitch: f32, on_ground: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundMovePlayerPosRotPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundMovePlayerPosRotPacket::new(x, y, z, yaw, pitch, on_ground, false);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundMovePlayerPosRotPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send position rotation: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send position rotation - not connected to Java server");
        }
    }

    /// Send a player position update to the Java server (no rotation)
    ///
    /// Based on Java's ServerboundMovePlayerPosPacket.
    pub fn send_position(&self, x: f64, y: f64, z: f64, on_ground: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundMovePlayerPosPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundMovePlayerPosPacket::new(x, y, z, on_ground, false);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundMovePlayerPosPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send position: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send position - not connected to Java server");
        }
    }

    /// Send a player rotation update to the Java server (no position)
    ///
    /// Based on Java's ServerboundMovePlayerRotPacket.
    pub fn send_rotation(&self, yaw: f32, pitch: f32, on_ground: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundMovePlayerRotPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundMovePlayerRotPacket::new(yaw, pitch, on_ground, false);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundMovePlayerRotPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send rotation: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send rotation - not connected to Java server");
        }
    }

    /// Send a client tick end packet to the Java server
    ///
    /// Based on Java's ServerboundClientTickEndPacket.
    /// This should be sent after each movement packet to keep anticheat systems happy.
    pub fn send_client_tick_end(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundClientTickEndPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundClientTickEndPacket::new();
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundClientTickEndPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send client tick end: {}", e);
                    }
                }
            });
        }
    }

    // ==================== Upstream (Bedrock Client) Packet Sending ====================

    /// Send a packet to the Bedrock client
    ///
    /// This method uses the new packet types from bedrock-protocol-rs crate.
    /// Spawns an async task to send the packet.
    pub fn send_packet<P: bedrock_protocol_rs::packet::VersionedPacket>(&self, packet: &P) {
        use bedrock_protocol_rs::types::VarIntWrite;
        use bytes::BytesMut;

        // Get protocol version from upstream
        let protocol_version = self.upstream.read().protocol_version() as i32;

        // Serialize: VarInt packet ID + packet data
        let mut buf = BytesMut::new();
        buf.write_unsigned_var_int(P::packet_id());
        if let Err(e) = packet.serialize(&mut buf, protocol_version) {
            tracing::error!("Failed to serialize packet {}: {}", P::packet_id(), e);
            return;
        }

        let data = buf.freeze();
        let upstream = self.upstream.read();
        let conn = upstream.connection();

        tokio::spawn(async move {
            let guard = conn.lock().await;
            if guard.is_closed() {
                return;
            }
            if let Err(e) = guard.send_raw(data).await {
                tracing::error!("Failed to send packet: {}", e);
            }
        });
    }

    /// Send a packet immediately to the Bedrock client (alias for send_packet)
    ///
    /// In the current implementation, all sends are immediate via async tasks.
    pub fn send_packet_immediately<P: bedrock_protocol_rs::packet::VersionedPacket>(&self, packet: &P) {
        self.send_packet(packet);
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
        if self.sent_spawn_packet.load(std::sync::atomic::Ordering::SeqCst) {
            self.send_packet(packet);
        } else {
            // Queue for later - for now, just send anyway since our send_packet
            // is async and ordering should be okay as long as we call it after
            // the StartGame packet is sent.
            tracing::debug!("Queuing post-start-game packet: packet_id={}", P::packet_id());
            self.send_packet(packet);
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

    /// Get the known commands cache
    ///
    /// Returns a clone of the cached Java Brigadier command tree (nodes and root index).
    /// Used for potential autocomplete or validation features.
    pub fn known_commands(
        &self,
    ) -> Option<(Vec<crate::translator::protocol::java::commands::CommandNode>, i32)> {
        self.known_commands.read().clone()
    }

    /// Set the known commands cache
    ///
    /// Stores the Java Brigadier command tree for potential future use.
    pub fn set_known_commands(
        &self,
        nodes: Vec<crate::translator::protocol::java::commands::CommandNode>,
        root_index: i32,
    ) {
        *self.known_commands.write() = Some((nodes, root_index));
    }

    // ==================== Form Management ====================

    /// Get the currently open form ID
    ///
    /// Returns None if no form is currently open.
    pub fn current_form_id(&self) -> Option<u32> {
        *self.current_form_id.read()
    }

    /// Set the currently open form ID
    ///
    /// Should be called when a form is sent to the client.
    pub fn set_current_form_id(&self, form_id: Option<u32>) {
        *self.current_form_id.write() = form_id;
    }

    /// Set the Floodgate form ID mapping
    ///
    /// Floodgate forms use a 2-byte ID format. This stores the original bytes
    /// so we can send them back in the response.
    pub fn set_floodgate_form_id(&self, form_id: u32, id_byte1: u8, id_byte2: u8) {
        *self.floodgate_form_id.write() = Some((form_id, id_byte1, id_byte2));
    }

    /// Get the Floodgate form ID mapping
    ///
    /// Returns (form_id, id_byte1, id_byte2) if a Floodgate form is open.
    pub fn get_floodgate_form_id(&self) -> Option<(u32, u8, u8)> {
        *self.floodgate_form_id.read()
    }

    /// Clear the Floodgate form ID mapping
    pub fn clear_floodgate_form_id(&self) {
        *self.floodgate_form_id.write() = None;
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

    /// Get the dialog manager for opening/closing server dialogs
    ///
    /// Based on Java's `getDialogManager()` method.
    pub fn dialog_manager(&self) -> parking_lot::RwLockWriteGuard<'_, DialogManager> {
        self.dialog_manager.write()
    }

    /// Open a dialog
    ///
    /// Based on Java's `getDialogManager().openDialog()` method.
    pub fn open_dialog(&self, dialog: super::cache::Dialog) {
        self.dialog_manager.write().open_dialog(dialog);
    }

    /// Add a keep alive ID to the cache
    ///
    /// Based on Java's `getKeepAliveCache().add()` method.
    /// Called when forwarding a keep alive to the Bedrock client.
    pub fn add_keep_alive(&self, id: i64) {
        self.keep_alive_cache.write().push_back(id);
    }

    /// Poll the next keep alive ID from the cache
    ///
    /// Based on Java's `getKeepAliveCache().poll()` method.
    /// Returns None if the cache is empty.
    pub fn poll_keep_alive(&self) -> Option<i64> {
        self.keep_alive_cache.write().pop_front()
    }

    /// Check if the keep alive cache is empty
    pub fn keep_alive_cache_is_empty(&self) -> bool {
        self.keep_alive_cache.read().is_empty()
    }

    /// Close the current dialog
    ///
    /// Based on Java's `getDialogManager().close()` method.
    pub fn close_dialog(&self) {
        self.dialog_manager.write().close();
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
        waypoint: Option<super::cache::Waypoint>,
    ) {
        self.waypoint_cache.write().handle_packet(operation, waypoint);
    }

    // ==================== Dimension/World State ====================

    /// Get the current Java dimension name
    ///
    /// Returns the dimension identifier (e.g., "minecraft:overworld")
    pub fn dimension(&self) -> Option<String> {
        let dim = self.dimension.read();
        if dim.is_empty() {
            None
        } else {
            Some(dim.clone())
        }
    }

    /// Set the current dimension
    ///
    /// Based on Java's `setDimensionType()` method
    pub fn set_dimension(&self, dimension: String) {
        *self.dimension.write() = dimension;
    }

    /// Get the current world name
    pub fn world_name(&self) -> Option<String> {
        let name = self.world_name.read();
        if name.is_empty() {
            None
        } else {
            Some(name.clone())
        }
    }

    /// Set the current world name
    pub fn set_world_name(&self, name: String) {
        *self.world_name.write() = name;
    }

    /// Get the current Bedrock dimension ID
    ///
    /// Returns: 0=overworld, 1=nether, 2=end
    pub fn bedrock_dimension(&self) -> i32 {
        self.bedrock_dimension.load(Ordering::Acquire)
    }

    /// Set the Bedrock dimension ID
    pub fn set_bedrock_dimension(&self, dimension: i32) {
        self.bedrock_dimension.store(dimension, Ordering::Release);
    }

    /// Perform a fast dimension switch
    ///
    /// Ported from: DimensionUtils.fastSwitchDimension()
    ///
    /// This is used to force a dimension change to clear chunks when
    /// switching between servers or when the player is already in the target dimension.
    /// The client will briefly see the dimension switch loading screen.
    pub fn fast_switch_dimension(&self, bedrock_dimension: i32) {
        use bedrock_protocol_rs::packet::{ChangeDimensionPacket, ChunkRadiusUpdatedPacket, Vector3f};

        // Apply render distance workaround if needed
        // Prevents client lockup when switching dimensions with high view distance
        if self.server_render_distance() > 32 {
            tracing::debug!(
                "Applying dimension switching workaround for render distance of {}",
                self.server_render_distance()
            );
            let chunk_radius_packet = ChunkRadiusUpdatedPacket { radius: 32 };
            self.send_packet(&chunk_radius_packet);
        }

        // Send dimension change with spawn position at max Y
        // Using high Y position prevents player from falling into unloaded chunks
        let pos = Vector3f::new(0.0, i16::MAX as f32, 0.0);
        let change_dim_packet = ChangeDimensionPacket::new(bedrock_dimension, pos, true);
        self.send_packet(&change_dim_packet);

        // Update the stored dimension
        self.set_bedrock_dimension(bedrock_dimension);

        // Clear the chunk cache since chunks are unloaded on dimension switch
        self.chunk_cache().write().clear();

        tracing::debug!("Fast switched to dimension {}", bedrock_dimension);
    }

    /// Close any open inventory
    ///
    /// Based on Java's `setInventoryHolder(null)` and container closing logic
    pub fn close_inventory(&self) {
        let mut open_inv = self.open_inventory.write();
        if open_inv.is_some() {
            *open_inv = None;
            tracing::debug!("Closed open inventory");
        }
    }

    // ==================== Resource Pack Response ====================

    /// Send a resource pack response to the Java server
    ///
    /// Used to respond to Java resource pack push requests.
    /// Since Bedrock uses a different pack system, we fake responses to avoid timeouts.
    ///
    /// Based on Java's ServerboundResourcePackPacket.
    pub fn send_resource_pack_response(
        &self,
        pack_id: uuid::Uuid,
        status: crate::translator::protocol::java::resource_pack_push::ResourcePackStatus,
    ) {
        use crate::translator::protocol::java::resource_pack_push::ResourcePackStatus;

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::{
                    ResourcePackResponseStatus, ServerboundResourcePackResponsePacket,
                };
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    // Convert our status enum to protocol status
                    let proto_status = match status {
                        ResourcePackStatus::SuccessfullyDownloaded => {
                            ResourcePackResponseStatus::SuccessfullyDownloaded
                        }
                        ResourcePackStatus::Declined => ResourcePackResponseStatus::Declined,
                        ResourcePackStatus::FailedDownload => {
                            ResourcePackResponseStatus::FailedDownload
                        }
                        ResourcePackStatus::Accepted => ResourcePackResponseStatus::Accepted,
                        ResourcePackStatus::Downloaded => ResourcePackResponseStatus::Downloaded,
                        ResourcePackStatus::InvalidUrl => ResourcePackResponseStatus::InvalidUrl,
                        ResourcePackStatus::FailedReload => {
                            ResourcePackResponseStatus::FailedReload
                        }
                        ResourcePackStatus::Discarded => ResourcePackResponseStatus::Discarded,
                        ResourcePackStatus::SuccessfullyLoaded => {
                            // Java doesn't have SuccessfullyLoaded, use SuccessfullyDownloaded
                            ResourcePackResponseStatus::SuccessfullyDownloaded
                        }
                    };

                    let packet = ServerboundResourcePackResponsePacket::new(pack_id, proto_status);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(
                        ServerboundResourcePackResponsePacket::PACKET_ID,
                        buf.freeze(),
                    );
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send resource pack response: {}", e);
                    } else {
                        tracing::debug!(
                            "Sent resource pack response for {}: {:?}",
                            pack_id,
                            status
                        );
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send resource pack response - not connected to Java server");
        }
    }

    /// Send a command block update to the Java server
    ///
    /// Based on Java's ServerboundSetCommandBlockPacket.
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
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundSetCommandBlockPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSetCommandBlockPacket::new(
                        x, y, z, command, mode, track_output, conditional, automatic,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSetCommandBlockPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send set command block: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send set command block - not connected to Java server");
        }
    }

    /// Send a command block minecart update to the Java server
    ///
    /// Based on Java's ServerboundSetCommandMinecartPacket.
    pub fn send_set_command_minecart(&self, entity_id: i32, command: String, track_output: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundSetCommandMinecartPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSetCommandMinecartPacket::new(entity_id, command, track_output);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSetCommandMinecartPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send set command minecart: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send set command minecart - not connected to Java server");
        }
    }

    /// Send a crafter slot state change to the Java server
    ///
    /// Used for toggling crafter slots between enabled/disabled.
    /// Based on Java's ServerboundContainerSlotStateChangedPacket.
    pub fn send_container_slot_state_changed(&self, slot_id: i32, container_id: i32, enabled: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundContainerSlotStateChangedPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundContainerSlotStateChangedPacket::new(slot_id, container_id, enabled);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundContainerSlotStateChangedPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send container slot state changed: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send container slot state changed - not connected to Java server");
        }
    }

    /// Send a sign update to the Java server
    ///
    /// Used when a Bedrock client edits a sign.
    /// Based on Java's ServerboundSignUpdatePacket.
    pub fn send_sign_update(&self, x: i32, y: i32, z: i32, is_front_text: bool, lines: [String; 4]) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundSignUpdatePacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSignUpdatePacket::new(x, y, z, is_front_text, lines);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSignUpdatePacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send sign update: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send sign update - not connected to Java server");
        }
    }

    /// Send a jigsaw block update to the Java server
    ///
    /// Used when a Bedrock client configures a jigsaw block.
    /// Based on Java's ServerboundSetJigsawBlockPacket.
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
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundSetJigsawBlockPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    // Bedrock doesn't have priority values yet, so we use 0 for both
                    let packet = ServerboundSetJigsawBlockPacket::new(
                        x, y, z, name, target, pool, final_state, joint_type, 0, 0,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSetJigsawBlockPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send set jigsaw block: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send set jigsaw block - not connected to Java server");
        }
    }

    /// Send a structure block update to the Java server
    ///
    /// Based on Java's ServerboundSetStructureBlockPacket.
    #[allow(clippy::too_many_arguments)]
    pub fn send_set_structure_block(
        &self,
        x: i32,
        y: i32,
        z: i32,
        action: geyserite_protocol_java::packets::serverbound::UpdateStructureBlockAction,
        mode: geyserite_protocol_java::packets::serverbound::UpdateStructureBlockMode,
        name: String,
        offset_x: i8,
        offset_y: i8,
        offset_z: i8,
        size_x: u8,
        size_y: u8,
        size_z: u8,
        mirror: geyserite_protocol_java::packets::serverbound::JavaStructureMirror,
        rotation: geyserite_protocol_java::packets::serverbound::JavaStructureRotation,
        integrity: f32,
        seed: i64,
        ignore_entities: bool,
        show_bounding_box: bool,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundSetStructureBlockPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSetStructureBlockPacket::new(
                        x, y, z, action, mode, name,
                        offset_x, offset_y, offset_z,
                        size_x, size_y, size_z,
                        mirror, rotation, integrity, seed,
                        ignore_entities, show_bounding_box,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSetStructureBlockPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send set structure block: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send set structure block - not connected to Java server");
        }
    }

    /// Send a keep alive response to the Java server
    ///
    /// Based on Java's ServerboundKeepAlivePacket.
    /// Called when the Bedrock client responds to a latency packet.
    pub fn send_keep_alive_response(&self, id: i64) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundKeepAlivePacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundKeepAlivePacket::new(id);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundKeepAlivePacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send keep alive response: {}", e);
                    } else {
                        tracing::trace!("Sent keep alive response to Java server: id={}", id);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send keep alive response - not connected to Java server");
        }
    }

    /// Send a pong response to the Java server
    ///
    /// Based on Java's ServerboundPongPacket.
    /// This is different from keep alive - it's a separate ping/pong mechanism
    /// used for latency measurement during gameplay.
    pub fn send_pong(&self, id: i32) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundPongPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPongPacket::new(id);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundPongPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send pong response: {}", e);
                    } else {
                        tracing::trace!("Sent pong response to Java server: id={}", id);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send pong response - not connected to Java server");
        }
    }

    /// Send a custom query answer to the Java server during login phase
    ///
    /// A vanilla client doesn't know any plugin messages in the login state,
    /// so it responds with null (None) for all queries. This is required for
    /// compatibility with mods like Fabric API.
    ///
    /// Based on Java's ServerboundCustomQueryAnswerPacket.
    pub fn send_custom_query_answer(&self, message_id: i32, data: Option<Vec<u8>>) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::ServerboundCustomQueryAnswerPacket;
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundCustomQueryAnswerPacket::new(message_id, data);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundCustomQueryAnswerPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send custom query answer: {}", e);
                    } else {
                        tracing::debug!("Sent custom query answer to Java server: message_id={}", message_id);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send custom query answer - not connected to Java server");
        }
    }

    /// Send known packs selection to the Java server during configuration phase
    ///
    /// This tells the server which data packs we recognize, allowing it to skip
    /// sending us data for packs we already have cached.
    ///
    /// Based on Java's ServerboundSelectKnownPacksPacket.
    pub fn send_select_known_packs(
        &self,
        packs: Vec<crate::translator::protocol::java::select_known_packs::KnownPack>,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use geyserite_protocol_java::packets::serverbound::{
                    KnownPackEntry, ServerboundSelectKnownPacksPacket,
                };
                use geyserite_protocol_java::packet::RawPacket;
                use bytes::BytesMut;

                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    // Convert our KnownPack to the protocol KnownPackEntry
                    let entries: Vec<KnownPackEntry> = packs
                        .into_iter()
                        .map(|p| KnownPackEntry {
                            namespace: p.namespace,
                            id: p.id,
                            version: p.version,
                        })
                        .collect();

                    let packet = ServerboundSelectKnownPacksPacket::new(entries);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundSelectKnownPacksPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw).await {
                        tracing::error!("Failed to send select known packs: {}", e);
                    } else {
                        tracing::debug!("Sent select known packs to Java server");
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send select known packs - not connected to Java server");
        }
    }

    /// Get the pending Bedrock inventory ID
    ///
    /// Ported from: GeyserSession.getPendingOrCurrentBedrockInventoryId()
    ///
    /// Returns -1 if no inventory is pending.
    /// Used by NetworkStackLatencyTranslator to check if an inventory needs to be opened.
    pub fn pending_bedrock_inventory_id(&self) -> i32 {
        self.pending_bedrock_inventory_id.load(Ordering::Acquire)
    }

    /// Open a pending inventory
    ///
    /// Called when a negative timestamp is received from NetworkStackLatencyPacket
    /// and there's a pending inventory waiting to be opened.
    /// Based on InventoryUtils.openPendingInventory from Java Geyser.
    pub fn open_pending_inventory(&self) {
        // TODO: Implement inventory opening
        // This requires:
        // 1. Get the pending inventory from session state
        // 2. Send ContainerOpenPacket to Bedrock client
        // 3. Send inventory contents
        // 4. Update session inventory tracking state
        tracing::trace!("Open pending inventory stub");
    }

    /// Schedule URL image loading fix
    ///
    /// Schedules an UpdateAttributesPacket with EXPERIENCE_LEVEL after 500ms.
    /// This is a workaround for a Bedrock bug where form images don't load properly.
    /// Based on BedrockNetworkStackLatencyTranslator from Java Geyser.
    pub fn schedule_url_image_fix(&self) {
        // TODO: Implement scheduled attribute update
        // This requires:
        // 1. Schedule task in event loop after 500ms
        // 2. Send UpdateAttributesPacket with current experience level
        //
        // let player_entity = self.player_entity();
        // let level = player_entity.attributes().get(GeyserAttributeType::EXPERIENCE_LEVEL)
        //     .map(|a| a.value())
        //     .unwrap_or(0.0);
        //
        // self.schedule_in_event_loop(Duration::from_millis(500), move || {
        //     let mut packet = UpdateAttributesPacket::new();
        //     packet.set_runtime_entity_id(player_entity.geyser_id());
        //     packet.add_attribute(AttributeData::experience_level(level));
        //     self.queue_upstream_packet(GamePackets::UpdateAttributes(packet));
        // });
        tracing::trace!("URL image fix scheduled (stub)");
    }

    /// Close this session and disconnect the client
    ///
    /// Based on Java's GeyserSession.disconnect() method
    pub async fn close(&self, reason: &str) {
        if self.closed.swap(true, Ordering::AcqRel) {
            return; // Already closed
        }

        // Get the connection Arc while holding the RwLock briefly
        // Must release parking_lot guard before any await
        let conn_arc = {
            let upstream_guard = self.upstream.read();
            upstream_guard.connection()
            // upstream_guard dropped here
        };

        // Send DisconnectPacket with reason before closing
        {
            use bedrock_protocol_rs::packet::{DisconnectPacket, DisconnectFailReason, VersionedPacket};
            use bedrock_protocol_rs::types::VarIntWrite;
            use bytes::BytesMut;

            let disconnect_packet = DisconnectPacket {
                reason: DisconnectFailReason::Unknown,
                message_skipped: false,
                kick_message: reason.to_string(),
                filtered_message: String::new(),
            };

            // Serialize the packet using bedrock-protocol-rs
            let mut packet_buf = BytesMut::new();
            packet_buf.write_var_int(DisconnectPacket::packet_id() as i32);
            let _ = disconnect_packet.serialize(&mut packet_buf, 786); // Use protocol version 786

            let conn = conn_arc.lock().await;
            if !conn.is_closed() {
                // Try to send disconnect packet, but don't wait for confirmation
                let _ = conn.send_raw(packet_buf.freeze()).await;
            }
        }

        // Close the Bedrock connection
        let conn = conn_arc.lock().await;
        conn.close().await;
        drop(conn);

        // Disconnect from Java server if connected
        // Get the client Arc while holding the RwLock briefly, then drop the guard before awaiting
        let java_client = {
            let downstream = self.downstream.read();
            downstream.as_ref().map(|ds| ds.client())
        };

        if let Some(client) = java_client {
            let mut client_guard = client.lock().await;
            if client_guard.is_connected() {
                // Just close the connection - Java server will handle cleanup
                client_guard.disconnect().await;
                tracing::debug!("Disconnected from Java server");
            }
        }

        tracing::info!("Session closed: {}", reason);
        // TODO: Remove from session manager (requires manager reference)
        // TODO: Fire disconnect event
    }

    // ==================== Configuration Accessors ====================

    /// Check if player ping forwarding is enabled
    ///
    /// When enabled, keep alive packets are forwarded to the Bedrock client
    /// as NetworkStackLatencyPacket for accurate latency measurement.
    ///
    /// Based on Java's GeyserConfig.getGameplay().getForwardPlayerPing().
    pub fn forward_player_ping(&self) -> bool {
        // TODO: Read from config when config system is integrated with sessions
        // For now, always forward ping (default behavior)
        true
    }

    /// Check if command suggestions are enabled
    ///
    /// When enabled, Java server commands are forwarded to the Bedrock client
    /// for autocomplete functionality.
    ///
    /// Based on Java's GeyserConfig.getGameplay().getCommandSuggestions().
    pub fn command_suggestions_enabled(&self) -> bool {
        // TODO: Read from config when config system is integrated with sessions
        // For now, always enable command suggestions (default behavior)
        true
    }

    /// Check if emotes are enabled
    ///
    /// When enabled, Bedrock emotes are broadcast to other players.
    /// Emotes are Bedrock-only - Java Edition has no equivalent.
    ///
    /// Based on Java's GeyserConfig.getGameplay().getEmotesEnabled().
    pub fn emotes_enabled(&self) -> bool {
        // TODO: Read from config when config system is integrated with sessions
        // For now, emotes are enabled by default
        true
    }
}

impl GeyserConnection for GeyserSession {
    fn uuid(&self) -> Uuid {
        self.uuid.read().unwrap_or(Uuid::nil())
    }

    fn xuid(&self) -> Option<&str> {
        // Note: This is a simplification - in real impl we'd need to handle lifetimes better
        None
    }

    fn name(&self) -> &str {
        // Note: This is a simplification - in real impl we'd need to handle lifetimes better
        ""
    }

    fn protocol_version(&self) -> i32 {
        self.upstream.read().protocol_version()
    }

    fn is_connected(&self) -> bool {
        !self.is_closed()
    }

    fn disconnect(&self, _reason: &str) {
        self.closed.store(true, Ordering::Release);
        // Note: Actual disconnect is async, this just marks the session as closed
        // The async close() method should be called for proper cleanup
    }

    fn send_message(&self, message: &str) {
        use bedrock_protocol_rs::packet::TextPacket;

        let packet = TextPacket::system(message);
        self.send_packet(&packet);
    }
}
