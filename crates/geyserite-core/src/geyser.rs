//! Main Geyser singleton - coordinates all subsystems
//!
//! Ported from: org/geysermc/geyser/GeyserImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserImpl.java

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::config::GeyserConfig;
use crate::util::floodgate::FloodgateCipher;
use crate::entity::class::projectile::DANGEROUS_SKULL;
use crate::entity::{BedrockEntityDefinition, BedrockEntityDefinitionRegistry, ENTITY_DEFINITIONS};
use crate::event::GeyserEventBus;
use crate::extension::GeyserExtensionManager;
use crate::item::GeyserCustomItemDefinitionProvider;
use crate::network::{ConnectionHandler, GeyserServer};
use crate::privacy::{install_panic_hook, PrivacyPolicy};
use crate::registry::{populator::{custom_content, custom_item::CustomItemRegistry}, Registries};
use crate::scoreboard::ScoreboardUpdater;
use crate::session::{PendingMicrosoftAuthentication, SessionManager};
use crate::skin::uploader::FloodgateSkinUploader;
use crate::translator::inventory::{init_registry, InventoryTranslatorRegistry};
use geyserite_api::{
    install_custom_item_definition_provider, install_entity_definition_provider, EventBus, EventRegistrar,
    GeyserDefineEntitiesEvent, GeyserDefineEntityPropertiesEvent,
    GeyserPostInitializeEvent, GeyserShutdownEvent, Identifier,
};
use once_cell::sync::OnceCell;
use parking_lot::RwLock;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::{info, warn};

/// Global Geyser instance
static GEYSER: OnceCell<Geyser> = OnceCell::new();

/// Main Geyser coordinator - manages all subsystems
pub struct Geyser {
    /// Event bus for inter-component communication
    event_bus: Arc<GeyserEventBus>,
    /// Standalone extension manager. It is initialized before lifecycle events
    /// are fired, matching `GeyserImpl`'s extension/event ordering.
    extension_manager: Arc<RwLock<GeyserExtensionManager>>,
    /// Bedrock definitions announced during startup and used by entity-spawn
    /// listeners to select a custom representation.
    entity_definitions: Arc<BedrockEntityDefinitionRegistry>,
    /// Definitions loaded from standalone custom mappings before the per-protocol item palettes
    /// assign their runtime IDs.
    custom_item_registry: Arc<CustomItemRegistry>,
    /// Session manager for all connected players
    session_manager: Arc<SessionManager>,
    /// Inventory translator registry (shared across all sessions)
    inventory_translator_registry: Arc<InventoryTranslatorRegistry>,
    /// Only there with Floodgate
    skin_uploader: OnceCell<Arc<FloodgateSkinUploader>>,
    /// Configuration
    config: RwLock<GeyserConfig>,
    /// Runtime source of truth for player-identifying diagnostics.
    privacy_policy: Arc<PrivacyPolicy>,
    /// Startup-validated Floodgate cipher. It is opaque, immutable after initialization, and
    /// never re-read from disk per login.
    floodgate_cipher: Option<Arc<FloodgateCipher>>,
    /// Where the config lives, for state kept next to it.
    config_folder: OnceCell<PathBuf>,
    /// Whether Geyser has been started
    started: RwLock<bool>,
    /// Handle to the accept loop task (set after start)
    accept_task: RwLock<Option<JoinHandle<()>>>,
    /// Handle to the connection handler task (set after start)
    connection_handler_task: RwLock<Option<JoinHandle<()>>>,
    /// Updates the scoreboards that change too often to do it right away (set after start)
    scoreboard_updater: RwLock<Option<ScoreboardUpdater>>,
    /// Saved authentication chains for users in saved_user_logins config.
    /// Maps Bedrock username -> JSON-serialized auth chain.
    ///
    /// Based on Java's GeyserImpl.savedRefreshTokens
    saved_auth_chains: RwLock<HashMap<String, String>>,
    /// Pending Microsoft authentication tasks.
    /// Caches auth tasks by XUID so users can disconnect and reconnect
    /// while their authentication is pending.
    ///
    /// Based on Java's GeyserImpl.pendingMicrosoftAuthentication
    pending_microsoft_authentication: Arc<PendingMicrosoftAuthentication>,
}

impl Geyser {
    /// Initialize the global Geyser instance
    ///
    /// This should only be called once during bootstrap initialization.
    pub fn init(config: GeyserConfig, floodgate_cipher: Option<FloodgateCipher>) -> &'static Self {
        GEYSER.get_or_init(|| {
            info!("Initializing Geyserite...");

            let privacy_policy = Arc::new(PrivacyPolicy::new(config.log_player_ip_addresses));
            install_panic_hook(privacy_policy.clone());

            // Create pending auth cache with configured timeout
            let auth_timeout = config.pending_authentication_timeout;
            let pending_auth = PendingMicrosoftAuthentication::new_with_privacy_policy(auth_timeout, privacy_policy.clone());

            let extension_manager =
                Arc::new(RwLock::new(GeyserExtensionManager::with_default_directory()));
            // Creates a folder where Geyser is started, which tests shouldn't do
            if !cfg!(test) {
                extension_manager.write().init();
            }
            let entity_definitions = Arc::new(BedrockEntityDefinitionRegistry::new());
            // Several types of Java are the same entity on Bedrock, like all boats. Only one of
            // them can have properties.
            let (with_properties, others): (Vec<_>, Vec<_>) =
                ENTITY_DEFINITIONS.values().partition(|definition| !definition.properties.is_empty());
            let vanilla = with_properties
                .into_iter()
                .chain(others)
                .map(|definition| (definition.identifier, definition.properties.clone()))
                // This is only a metadata type in Java
                .chain([(DANGEROUS_SKULL, Vec::new())]);
            for (identifier, properties) in vanilla {
                let identifier =
                    Identifier::parse(identifier).expect("static vanilla entity identifier is valid");
                let _ = entity_definitions.register_vanilla(BedrockEntityDefinition::new(identifier, properties));
            }
            install_entity_definition_provider(entity_definitions.clone());
            install_custom_item_definition_provider(Arc::new(GeyserCustomItemDefinitionProvider));
            let custom_item_registry = Arc::new(CustomItemRegistry::default());

            Self {
                event_bus: Arc::new(GeyserEventBus::new()),
                extension_manager,
                entity_definitions,
                custom_item_registry,
                session_manager: Arc::new(SessionManager::new()),
                inventory_translator_registry: Arc::new(init_registry()),
                skin_uploader: OnceCell::new(),
                config: RwLock::new(config),
                privacy_policy,
                floodgate_cipher: floodgate_cipher.map(Arc::new),
                config_folder: OnceCell::new(),
                started: RwLock::new(false),
                accept_task: RwLock::new(None),
                connection_handler_task: RwLock::new(None),
                scoreboard_updater: RwLock::new(None),
                saved_auth_chains: RwLock::new(HashMap::new()),
                pending_microsoft_authentication: Arc::new(pending_auth),
            }
        })
    }

    /// Get the global Geyser instance
    ///
    /// # Panics
    /// Panics if Geyser has not been initialized
    pub fn instance() -> &'static Self {
        GEYSER
            .get()
            .expect("Geyser not initialized - call Geyser::init() first")
    }

    /// Tells where the config lives, once and before [`Self::start`]. Until then it is the
    /// working directory.
    pub fn set_config_folder(&self, config_folder: PathBuf) {
        if self.config_folder.set(config_folder).is_err() {
            warn!("The config folder is already set");
        }
    }

    pub fn config_folder(&self) -> &Path {
        self.config_folder.get().map_or(Path::new(""), PathBuf::as_path)
    }

    /// Try to get the global Geyser instance
    pub fn try_instance() -> Option<&'static Self> {
        GEYSER.get()
    }

    /// Start Geyser - initialize all subsystems and start accepting connections
    ///
    /// Based on GeyserImpl startup logic in Java.
    /// This creates the Bedrock server, starts accepting connections, and
    /// spawns the connection handler to create sessions.
    pub async fn start(&self) -> anyhow::Result<()> {
        {
            let started = self.started.read();
            if *started {
                warn!("Geyser is already started");
                return Ok(());
            }
        }

        info!("Starting Geyserite...");

        // Java initializes extensions before its pre-initialize lifecycle
        // event, allowing extensions and standalone embedding callers to
        // define resources before registries are frozen.
        let extension_manager_any: Arc<dyn std::any::Any + Send + Sync> =
            self.extension_manager.clone();
        let event_bus_any: Arc<dyn std::any::Any + Send + Sync> = self.event_bus.clone();
        let mut pre_initialize =
            crate::event::GeyserPreInitializeEvent::new(extension_manager_any, event_bus_any);
        self.event_bus.fire(&mut pre_initialize);

        let registrar: Arc<dyn geyserite_api::EntityDefinitionRegistrar> =
            self.entity_definitions.clone();
        let mut define_entities = GeyserDefineEntitiesEvent::new(registrar);
        self.event_bus.fire(&mut define_entities);
        let property_registrar: Arc<dyn geyserite_api::EntityPropertyRegistrar> =
            self.entity_definitions.clone();
        let mut define_properties = GeyserDefineEntityPropertiesEvent::new(property_registrar);
        self.event_bus.fire(&mut define_properties);
        self.entity_definitions.freeze();

        // Ported from: `GeyserImpl.initialize()`'s early
        // `eventBus.subscribe(this, GeyserDefineCustomItemsEvent.class, BuiltInMappings::registerItems)`.
        self.event_bus.subscribe(|event: &mut geyserite_api::event::lifecycle::GeyserDefineCustomItemsEvent| {
            crate::registry::mappings::built_in_mappings::BuiltInMappings::register_items(event);
        });

        // Ported from: `GeyserImpl.initialize()`'s early
        // `eventBus.subscribe(this, GeyserDefineCustomBlocksEvent.class, BuiltInMappings::registerBlocks)`.
        self.event_bus.subscribe(|event: &mut geyserite_api::event::lifecycle::GeyserDefineCustomBlocksEvent| {
            crate::registry::mappings::built_in_mappings::BuiltInMappings::register_blocks(event);
        });

        if self.config.read().gameplay.enable_custom_content {
            self.custom_item_registry.load(&self.event_bus);
        }

        // Initialize registries (block mappings, item mappings, etc.)
        info!("Loading registries...");
        Registries::load();
        if self.config.read().gameplay.enable_custom_content {
            for protocol in [924, 944, 975, 1001, 2168, 2169] {
                custom_content::populate(&self.custom_item_registry, protocol);
            }
        }

        // Get config for server setup
        let config = self.config();

        // Create channel for passing connections from server to handler
        // Buffer size of 16 should be plenty for connection handoff
        let (connection_tx, connection_rx) = mpsc::channel(16);

        // Create and bind the Bedrock server
        let mut server = GeyserServer::new_with_privacy_policy(Arc::new(config.clone()), self.privacy_policy.clone())
            .with_config_folder(self.config_folder().to_path_buf());
        server.bind().await?;

        let address = config.bedrock.address;
        info!("Bedrock server bound to {}", address);

        // Start the server (enables accepting connections)
        server.start(connection_tx).await?;

        crate::skin::provided::load(self.config_folder());
        crate::skin::provider::register_cache_image_task(
            self.config_folder(),
            config.advanced.cache_images,
        );
        if self.floodgate_cipher.is_some() && config.advanced.bedrock.validate_bedrock_login {
            self.skin_uploader.get_or_init(FloodgateSkinUploader::start);
        }

        // Spawn the accept loop task
        let accept_task = tokio::spawn(async move {
            server.accept_loop().await;
        });

        // Spawn the connection handler task
        let mut handler = ConnectionHandler::new_with_privacy_policy(connection_rx, self.privacy_policy.clone());
        let handler_task = tokio::spawn(async move {
            handler.run().await;
        });

        // Store task handles for shutdown
        *self.accept_task.write() = Some(accept_task);
        *self.connection_handler_task.write() = Some(handler_task);
        *self.scoreboard_updater.write() = Some(ScoreboardUpdater::start(self.session_manager.clone())?);

        // Mark as started
        *self.started.write() = true;

        // Fire GeyserPostInitializeEvent
        let mut event = GeyserPostInitializeEvent;
        self.event_bus.fire(&mut event);

        info!("Geyserite started successfully on {}!", address);
        Ok(())
    }

    /// Shutdown Geyser
    pub async fn shutdown(&self) -> anyhow::Result<()> {
        {
            let started = self.started.read();
            if !*started {
                return Ok(());
            }
        }

        info!("Shutting down Geyserite...");

        // Disconnect all sessions
        self.session_manager
            .disconnect_all("Server shutting down")
            .await;

        if let Some(updater) = self.scoreboard_updater.write().take() {
            updater.shutdown();
        }

        // Close the skin uploader
        if let Some(uploader) = self.skin_uploader.get() {
            uploader.close();
        }

        // Abort the accept loop task
        if let Some(task) = self.accept_task.write().take() {
            task.abort();
        }

        // Abort the connection handler task
        if let Some(task) = self.connection_handler_task.write().take() {
            task.abort();
        }

        // Fire GeyserShutdownEvent
        let mut event = GeyserShutdownEvent;
        self.event_bus.fire(&mut event);
        self.extension_manager.write().disable_extensions();

        *self.started.write() = false;
        info!("Geyserite shutdown complete");
        Ok(())
    }

    /// Get the event bus
    pub fn event_bus(&self) -> &Arc<GeyserEventBus> {
        &self.event_bus
    }

    /// The standalone extension manager initialized with this Geyser runtime.
    pub fn extension_manager(&self) -> &Arc<RwLock<GeyserExtensionManager>> {
        &self.extension_manager
    }

    /// Entity definitions frozen before the first Bedrock session is accepted.
    pub fn entity_definitions(&self) -> &Arc<BedrockEntityDefinitionRegistry> {
        &self.entity_definitions
    }

    /// Standalone custom-item definitions and their per-protocol runtime IDs.
    pub fn custom_item_registry(&self) -> &Arc<CustomItemRegistry> {
        &self.custom_item_registry
    }

    /// Get the session manager
    pub fn session_manager(&self) -> &Arc<SessionManager> {
        &self.session_manager
    }

    /// Get the inventory translator registry
    pub fn inventory_translator_registry(&self) -> &Arc<InventoryTranslatorRegistry> {
        &self.inventory_translator_registry
    }

    /// Uploads the skins of Bedrock players for Java players, if the server has Floodgate
    pub fn skin_uploader(&self) -> Option<&Arc<FloodgateSkinUploader>> {
        self.skin_uploader.get()
    }

    /// Get the current configuration
    pub fn config(&self) -> GeyserConfig {
        self.config.read().clone()
    }

    /// Update the configuration
    pub fn set_config(&self, config: GeyserConfig) {
        self.privacy_policy.update(config.log_player_ip_addresses);
        *self.config.write() = config;
    }

    /// Get the shared, atomically updatable diagnostics privacy policy.
    pub(crate) fn privacy_policy(&self) -> &Arc<PrivacyPolicy> {
        &self.privacy_policy
    }

    pub fn floodgate_cipher(&self) -> Option<Arc<FloodgateCipher>> {
        self.floodgate_cipher.clone()
    }

    /// Check if Geyser has been started
    pub fn is_started(&self) -> bool {
        *self.started.read()
    }

    /// Get the saved authentication chain for a user, if any.
    ///
    /// Returns the JSON-serialized auth chain for users in the saved_user_logins
    /// config who have previously authenticated.
    ///
    /// Based on Java's GeyserImpl.authChainFor()
    pub fn auth_chain_for(&self, bedrock_username: &str) -> Option<String> {
        self.saved_auth_chains.read().get(bedrock_username).cloned()
    }

    /// Save an authentication chain for a user.
    ///
    /// This stores the auth chain in memory (and could persist to disk).
    /// Only called for users in the saved_user_logins config.
    ///
    /// Based on Java's GeyserImpl.saveAuthChain()
    pub fn save_auth_chain(&self, bedrock_username: &str, auth_chain_json: String) {
        // Only save for users in the config
        let config = self.config.read();
        if config
            .saved_user_logins
            .contains(&bedrock_username.to_string())
        {
            drop(config); // Release read lock before acquiring write
            self.saved_auth_chains
                .write()
                .insert(bedrock_username.to_string(), auth_chain_json);
            tracing::debug!("Saved auth chain for {}", self.privacy_policy.detail(bedrock_username));
        }
    }

    /// Remove a saved authentication chain for a user.
    ///
    /// Called when the saved auth chain becomes invalid (e.g., on refresh token failure).
    pub fn remove_auth_chain(&self, bedrock_username: &str) {
        if self
            .saved_auth_chains
            .write()
            .remove(bedrock_username)
            .is_some()
        {
            tracing::debug!("Removed saved auth chain for {}", self.privacy_policy.detail(bedrock_username));
        }
    }

    /// Get the pending Microsoft authentication cache
    ///
    /// Used to manage authentication tasks that persist across session reconnects.
    /// Based on Java's GeyserImpl.getPendingMicrosoftAuthentication()
    pub fn pending_microsoft_authentication(&self) -> &Arc<PendingMicrosoftAuthentication> {
        &self.pending_microsoft_authentication
    }

    /// Reload Geyser configuration
    ///
    /// Reloads the configuration from disk and applies changes.
    /// Based on Java's GeyserImpl.reloadGeyser()
    ///
    /// Java implementation:
    /// 1. Sets isReloading = true
    /// 2. Fires GeyserPreReloadEvent
    /// 3. Calls bootstrap.onGeyserDisable() then bootstrap.onGeyserEnable()
    /// 4. Sets isReloading = false
    ///
    /// In Rust, we reload config and registries directly since we don't
    /// have the bootstrap pattern.
    pub fn reload_geyser(&self) {
        info!("Reloading Geyser configuration...");

        // Fire pre-reload event with the real standalone extension manager.
        let extension_manager_any: Arc<dyn std::any::Any + Send + Sync> =
            self.extension_manager.clone();
        let event_bus_any: Arc<dyn std::any::Any + Send + Sync> = self.event_bus.clone();
        let mut pre_event = crate::event::GeyserPreReloadEvent::new(
            extension_manager_any.clone(),
            event_bus_any.clone(),
        );
        self.event_bus.fire(&mut pre_event);

        // Reload registries (block mappings, item mappings, etc.)
        info!("Reloading registries...");
        Registries::load();

        // Fire post-reload event (Java does this implicitly via bootstrap.onGeyserEnable())
        // but we fire it explicitly here
        let mut post_event =
            crate::event::GeyserPostReloadEvent::new(extension_manager_any, event_bus_any);
        self.event_bus.fire(&mut post_event);

        info!("Geyser configuration reloaded");
    }
}
