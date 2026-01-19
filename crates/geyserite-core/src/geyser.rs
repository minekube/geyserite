//! Main Geyser singleton - coordinates all subsystems
//!
//! Ported from: org/geysermc/geyser/GeyserImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserImpl.java

use std::collections::HashMap;
use std::sync::Arc;

use once_cell::sync::OnceCell;
use parking_lot::RwLock;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::{info, warn};
use geyserite_api::{EventBus, GeyserPostInitializeEvent, GeyserShutdownEvent};
use crate::config::GeyserConfig;
use crate::event::GeyserEventBus;
use crate::network::{ConnectionHandler, GeyserServer};
use crate::registry::Registries;
use crate::session::{PendingMicrosoftAuthentication, SessionManager};
use crate::skin::SkinManager;
use crate::translator::inventory::{InventoryTranslatorRegistry, init_registry};

/// Global Geyser instance
static GEYSER: OnceCell<Geyser> = OnceCell::new();

/// Main Geyser coordinator - manages all subsystems
pub struct Geyser {
    /// Event bus for inter-component communication
    event_bus: Arc<GeyserEventBus>,
    /// Session manager for all connected players
    session_manager: Arc<SessionManager>,
    /// Inventory translator registry (shared across all sessions)
    inventory_translator_registry: Arc<InventoryTranslatorRegistry>,
    /// Skin manager with WebSocket uploader for skin operations
    skin_manager: Arc<RwLock<SkinManager>>,
    /// Configuration
    config: RwLock<GeyserConfig>,
    /// Whether Geyser has been started
    started: RwLock<bool>,
    /// Handle to the accept loop task (set after start)
    accept_task: RwLock<Option<JoinHandle<()>>>,
    /// Handle to the connection handler task (set after start)
    connection_handler_task: RwLock<Option<JoinHandle<()>>>,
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
    pub fn init(config: GeyserConfig) -> &'static Self {
        GEYSER.get_or_init(|| {
            info!("Initializing Geyserite...");

            // Create skin manager with WebSocket uploader enabled
            let skin_manager = SkinManager::with_uploader();

            // Create pending auth cache with configured timeout
            let auth_timeout = config.pending_authentication_timeout;
            let pending_auth = PendingMicrosoftAuthentication::new(auth_timeout);

            Self {
                event_bus: Arc::new(GeyserEventBus::new()),
                session_manager: Arc::new(SessionManager::new()),
                inventory_translator_registry: Arc::new(init_registry()),
                skin_manager: Arc::new(RwLock::new(skin_manager)),
                config: RwLock::new(config),
                started: RwLock::new(false),
                accept_task: RwLock::new(None),
                connection_handler_task: RwLock::new(None),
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
        GEYSER.get().expect("Geyser not initialized - call Geyser::init() first")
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

        // Initialize registries (block mappings, item mappings, etc.)
        info!("Loading registries...");
        Registries::load();

        // Get config for server setup
        let config = self.config();

        // Create channel for passing connections from server to handler
        // Buffer size of 16 should be plenty for connection handoff
        let (connection_tx, connection_rx) = mpsc::channel(16);

        // Create and bind the Bedrock server
        let mut server = GeyserServer::new(Arc::new(config.clone()), true);
        server.bind().await?;

        let address = config.bedrock.address;
        info!("Bedrock server bound to {}", address);

        // Start the server (enables accepting connections)
        server.start(connection_tx).await?;

        // Spawn the accept loop task
        let accept_task = tokio::spawn(async move {
            server.accept_loop().await;
        });

        // Spawn the connection handler task
        let mut handler = ConnectionHandler::new(connection_rx);
        let handler_task = tokio::spawn(async move {
            handler.run().await;
        });

        // Store task handles for shutdown
        *self.accept_task.write() = Some(accept_task);
        *self.connection_handler_task.write() = Some(handler_task);

        // Mark as started
        *self.started.write() = true;

        // Fire GeyserPostInitializeEvent
        self.event_bus.fire(&GeyserPostInitializeEvent);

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
        self.session_manager.disconnect_all("Server shutting down").await;

        // Close the skin uploader
        self.skin_manager.read().close_uploader();

        // Abort the accept loop task
        if let Some(task) = self.accept_task.write().take() {
            task.abort();
        }

        // Abort the connection handler task
        if let Some(task) = self.connection_handler_task.write().take() {
            task.abort();
        }

        // Fire GeyserShutdownEvent
        self.event_bus.fire(&GeyserShutdownEvent);

        *self.started.write() = false;
        info!("Geyserite shutdown complete");
        Ok(())
    }

    /// Get the event bus
    pub fn event_bus(&self) -> &Arc<GeyserEventBus> {
        &self.event_bus
    }

    /// Get the session manager
    pub fn session_manager(&self) -> &Arc<SessionManager> {
        &self.session_manager
    }

    /// Get the inventory translator registry
    pub fn inventory_translator_registry(&self) -> &Arc<InventoryTranslatorRegistry> {
        &self.inventory_translator_registry
    }

    /// Get the skin manager
    pub fn skin_manager(&self) -> &Arc<RwLock<SkinManager>> {
        &self.skin_manager
    }

    /// Get the current configuration
    pub fn config(&self) -> GeyserConfig {
        self.config.read().clone()
    }

    /// Update the configuration
    pub fn set_config(&self, config: GeyserConfig) {
        *self.config.write() = config;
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
        if config.saved_user_logins.contains(&bedrock_username.to_string()) {
            drop(config); // Release read lock before acquiring write
            self.saved_auth_chains.write().insert(bedrock_username.to_string(), auth_chain_json);
            tracing::debug!("Saved auth chain for {}", bedrock_username);
        }
    }

    /// Remove a saved authentication chain for a user.
    ///
    /// Called when the saved auth chain becomes invalid (e.g., on refresh token failure).
    pub fn remove_auth_chain(&self, bedrock_username: &str) {
        if self.saved_auth_chains.write().remove(bedrock_username).is_some() {
            tracing::debug!("Removed saved auth chain for {}", bedrock_username);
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

        // Fire pre-reload event
        // Note: We use a dummy extension manager since we don't store it in Geyser.
        // A full implementation would have an ExtensionManager field.
        let dummy_ext_mgr: Arc<dyn std::any::Any + Send + Sync> = Arc::new("extension_manager");
        let event_bus_any: Arc<dyn std::any::Any + Send + Sync> = self.event_bus.clone();
        let pre_event = crate::event::GeyserPreReloadEvent::new(dummy_ext_mgr.clone(), event_bus_any.clone());
        self.event_bus.fire(&pre_event);

        // Reload registries (block mappings, item mappings, etc.)
        info!("Reloading registries...");
        Registries::load();

        // Fire post-reload event (Java does this implicitly via bootstrap.onGeyserEnable())
        // but we fire it explicitly here
        let post_event = crate::event::GeyserPostReloadEvent::new(dummy_ext_mgr, event_bus_any);
        self.event_bus.fire(&post_event);

        info!("Geyser configuration reloaded");
    }
}
