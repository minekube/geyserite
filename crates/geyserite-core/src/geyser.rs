//! Main Geyser singleton - coordinates all subsystems
//!
//! Ported from: org/geysermc/geyser/GeyserImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserImpl.java

use std::sync::Arc;

use once_cell::sync::OnceCell;
use parking_lot::RwLock;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::{info, warn, error};

use crate::bootstrap::GeyserBootstrap;
use crate::config::GeyserConfig;
use crate::event::GeyserEventBus;
use crate::network::{ConnectionHandler, GeyserServer};
use crate::registry::Registries;
use crate::session::SessionManager;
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
    /// Configuration
    config: RwLock<GeyserConfig>,
    /// Whether Geyser has been started
    started: RwLock<bool>,
    /// Handle to the accept loop task (set after start)
    accept_task: RwLock<Option<JoinHandle<()>>>,
    /// Handle to the connection handler task (set after start)
    connection_handler_task: RwLock<Option<JoinHandle<()>>>,
}

impl Geyser {
    /// Initialize the global Geyser instance
    ///
    /// This should only be called once during bootstrap initialization.
    pub fn init(config: GeyserConfig) -> &'static Self {
        GEYSER.get_or_init(|| {
            info!("Initializing Geyserite...");
            Self {
                event_bus: Arc::new(GeyserEventBus::new()),
                session_manager: Arc::new(SessionManager::new()),
                inventory_translator_registry: Arc::new(init_registry()),
                config: RwLock::new(config),
                started: RwLock::new(false),
                accept_task: RwLock::new(None),
                connection_handler_task: RwLock::new(None),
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

        // TODO: Fire GeyserPostInitializeEvent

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

        // Abort the accept loop task
        if let Some(task) = self.accept_task.write().take() {
            task.abort();
        }

        // Abort the connection handler task
        if let Some(task) = self.connection_handler_task.write().take() {
            task.abort();
        }

        // TODO: Fire GeyserShutdownEvent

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
}
