//! Bedrock server implementation - handles incoming Bedrock client connections
//!
//! Ported from: org/geysermc/geyser/network/netty/GeyserServer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/netty/GeyserServer.java

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use bedrockrs_proto::connection::Connection;
use bedrockrs_proto::listener::Listener;
use parking_lot::RwLock;
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

use crate::config::GeyserConfig;
use super::protocol::{DEFAULT_BEDROCK_PROTOCOL, DEFAULT_BEDROCK_VERSION};

/// Server name used in ping responses
pub const SERVER_NAME: &str = "Geyserite";

/// Bedrock server that listens for and handles incoming connections
///
/// Based on Java Geyser's GeyserServer class which uses Netty + CloudburstMC Protocol.
/// This Rust implementation uses bedrockrs_proto with rak-rs for RakNet.
pub struct GeyserServer {
    /// The underlying Bedrock listener
    listener: Option<Listener>,

    /// Socket address the server is bound to
    address: SocketAddr,

    /// Server configuration
    config: Arc<GeyserConfig>,

    /// Connection attempt counter (for debugging/stats)
    connection_attempts: AtomicU32,

    /// Broadcast port (may differ from bind port due to port forwarding)
    broadcast_port: u16,

    /// Whether the server is running
    running: RwLock<bool>,

    /// Channel to send new connections to the session manager
    connection_tx: Option<mpsc::Sender<Connection>>,

    /// Whether to log player IP addresses
    log_player_ips: bool,
}

impl GeyserServer {
    /// Create a new GeyserServer
    ///
    /// Based on GeyserServer constructor in Java:
    /// - Sets up the listener configuration
    /// - Prepares for binding (but doesn't bind yet)
    pub fn new(config: Arc<GeyserConfig>, log_player_ips: bool) -> Self {
        let address = config.bedrock.address;
        let broadcast_port = address.port(); // Use bind port by default

        Self {
            listener: None,
            address,
            config,
            connection_attempts: AtomicU32::new(0),
            broadcast_port,
            running: RwLock::new(false),
            connection_tx: None,
            log_player_ips,
        }
    }

    /// Bind the server to its configured address
    ///
    /// Based on GeyserServer.bind() in Java
    pub async fn bind(&mut self) -> anyhow::Result<()> {
        info!("Starting Bedrock server on {}", self.address);

        let listener = Listener::new_raknet(
            self.config.bedrock.motd1.clone(),
            self.config.bedrock.motd2.clone(),
            DEFAULT_BEDROCK_VERSION.to_string(),
            DEFAULT_BEDROCK_PROTOCOL,
            self.config.advanced.max_players,
            0, // Initial player count
            self.address,
            false, // nintendo_limited
        ).await?;

        self.listener = Some(listener);

        Ok(())
    }

    /// Start accepting connections
    ///
    /// This spawns a task that accepts connections and creates sessions.
    /// Based on the accept loop in GeyserServerInitializer.initSession()
    pub async fn start(&mut self, connection_tx: mpsc::Sender<Connection>) -> anyhow::Result<()> {
        let listener = self.listener.as_mut()
            .ok_or_else(|| anyhow::anyhow!("Server not bound"))?;

        listener.start().await?;
        self.connection_tx = Some(connection_tx);
        *self.running.write() = true;

        info!("Bedrock server started on {}", self.address);

        Ok(())
    }

    /// Run the accept loop - accepts new connections and sends them to the session manager
    ///
    /// This should be spawned as a separate task.
    pub async fn accept_loop(&mut self) {
        let tx = match self.connection_tx.clone() {
            Some(tx) => tx,
            None => {
                error!("Cannot run accept loop: no connection channel");
                return;
            }
        };

        info!("Accept loop started");

        loop {
            // Check if still running
            if !*self.running.read() {
                break;
            }

            // Get the listener, breaking if not available
            let listener = match self.listener.as_mut() {
                Some(l) => l,
                None => {
                    error!("Listener not available");
                    break;
                }
            };

            match listener.accept().await {
                Ok(connection) => {
                    self.connection_attempts.fetch_add(1, Ordering::Relaxed);
                    let addr = *connection.get_socket_addr();

                    if self.on_connection_request(&addr) {
                        debug!("Accepted connection from {}", addr);

                        if let Err(e) = tx.send(connection).await {
                            error!("Failed to send connection to session manager: {}", e);
                        }
                    } else {
                        debug!("Rejected connection from {}", addr);
                        connection.close().await;
                    }
                }
                Err(e) => {
                    if *self.running.read() {
                        warn!("Error accepting connection: {:?}", e);
                    }
                }
            }
        }

        info!("Accept loop stopped");
    }

    /// Check if a connection request should be accepted
    ///
    /// Based on GeyserServer.onConnectionRequest() in Java:
    /// - Checks IP whitelist for proxy protocol
    /// - Fires ConnectionRequestEvent
    /// - Logs connection attempt
    fn on_connection_request(&self, address: &SocketAddr) -> bool {
        // TODO: Check IP whitelist if proxy protocol is enabled
        // TODO: Fire ConnectionRequestEvent

        if self.log_player_ips {
            debug!("Connection request from {}", address);
        } else {
            debug!("Connection request from <IP address withheld>");
        }

        true
    }

    /// Shutdown the server
    ///
    /// Based on GeyserServer.shutdown() in Java
    pub async fn shutdown(&mut self) {
        info!("Shutting down Bedrock server");
        *self.running.write() = false;

        if let Some(listener) = self.listener.as_mut() {
            if let Err(e) = listener.stop().await {
                error!("Error stopping listener: {:?}", e);
            }
        }

        info!("Bedrock server stopped");
    }

    /// Get the number of connection attempts
    pub fn connection_attempts(&self) -> u32 {
        self.connection_attempts.load(Ordering::Relaxed)
    }

    /// Get the broadcast port
    pub fn broadcast_port(&self) -> u16 {
        self.broadcast_port
    }

    /// Check if the server is running
    pub fn is_running(&self) -> bool {
        *self.running.read()
    }
}
