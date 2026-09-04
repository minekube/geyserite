//! Bedrock server implementation - handles incoming Bedrock client connections
//!
//! Ported from: org/geysermc/geyser/network/netty/GeyserServer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/netty/GeyserServer.java

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use bedrock_protocol_rs::network::{Connection, Listener};
use parking_lot::RwLock;
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

use super::protocol::{DEFAULT_BEDROCK_PROTOCOL, DEFAULT_BEDROCK_VERSION};
use crate::config::GeyserConfig;
use crate::privacy::PrivacyPolicy;
use crate::util::cidr::{parse_cidr_list, CIDRMatcher};

/// Server name used in ping responses
pub const SERVER_NAME: &str = "Geyserite";

/// Bedrock server that listens for and handles incoming connections
///
/// Based on Java Geyser's GeyserServer class which uses Netty + CloudburstMC Protocol.
/// This Rust implementation uses bedrock-protocol-rs with rak-rs for RakNet.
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

    /// Shared runtime policy for player diagnostics.
    privacy_policy: Arc<PrivacyPolicy>,

    /// Pre-parsed CIDR matchers for proxy protocol IP whitelist
    proxy_whitelist_matchers: Vec<CIDRMatcher>,
}

impl GeyserServer {
    /// Create a new GeyserServer
    ///
    /// Based on GeyserServer constructor in Java:
    /// - Sets up the listener configuration
    /// - Parses proxy whitelist CIDR addresses
    /// - Prepares for binding (but doesn't bind yet)
    /// Compatibility constructor for embedders that previously supplied the
    /// address-logging flag directly. The runtime uses [`Self::new_with_privacy_policy`]
    /// so every active Bedrock path shares its policy instance.
    pub fn new(config: Arc<GeyserConfig>, log_player_ip_addresses: bool) -> Self {
        Self::new_with_privacy_policy(
            config,
            Arc::new(PrivacyPolicy::new(log_player_ip_addresses)),
        )
    }

    pub(crate) fn new_with_privacy_policy(
        config: Arc<GeyserConfig>,
        privacy_policy: Arc<PrivacyPolicy>,
    ) -> Self {
        let address = config.bedrock.address;
        let broadcast_port = address.port(); // Use bind port by default

        // Parse proxy protocol whitelist addresses into CIDR matchers
        let proxy_whitelist_matchers = parse_cidr_list(&config.bedrock.proxy_protocol_whitelist);
        if !proxy_whitelist_matchers.is_empty() {
            info!(
                "Loaded {} proxy protocol whitelist entries",
                proxy_whitelist_matchers.len()
            );
        }

        Self {
            listener: None,
            address,
            config,
            connection_attempts: AtomicU32::new(0),
            broadcast_port,
            running: RwLock::new(false),
            connection_tx: None,
            privacy_policy,
            proxy_whitelist_matchers,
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
            self.config.motd.max_players,
            0, // Initial player count
            self.address,
            false, // nintendo_limited
        )
        .await?;

        self.listener = Some(listener);

        Ok(())
    }

    /// Start accepting connections
    ///
    /// This spawns a task that accepts connections and creates sessions.
    /// Based on the accept loop in GeyserServerInitializer.initSession()
    pub async fn start(&mut self, connection_tx: mpsc::Sender<Connection>) -> anyhow::Result<()> {
        let listener = self
            .listener
            .as_mut()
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
        let privacy_policy = self.privacy_policy.clone();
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
                    let addr = connection.address();

                    if self.on_connection_request(&addr) {
                        debug!("Accepted connection from {}", privacy_policy.address(addr));

                        if let Err(e) = tx.send(connection).await {
                            error!("Failed to send connection to session manager: {}", e);
                        }
                    } else {
                        debug!("Rejected connection from {}", privacy_policy.address(addr));
                        connection.close().await;
                    }
                }
                Err(e) => {
                    if *self.running.read() {
                        // Accept errors can include a peer socket address, so keep their
                        // detail behind the same privacy policy as connection diagnostics.
                        warn!("Error accepting connection: {}", privacy_policy.detail(&e));
                    }
                }
            }
        }

        info!("Accept loop stopped");
    }

    /// Handle a query/ping request and return the MOTD data
    ///
    /// Build the query/ping response string for RakNet MOTD.
    ///
    /// Based on GeyserServer.onQuery() in Java.
    ///
    /// # Note
    /// In the Rust implementation, rak-rs handles RakNet ping responses internally.
    /// The MOTD, protocol version, and player counts are configured when creating
    /// the Listener via `Listener::new_raknet()`. This method exists for structural
    /// compatibility with the Java port reference but is not called in practice.
    /// To update MOTD or player counts dynamically, use `Listener::set_motd()` or
    /// similar methods on the rak-rs Listener.
    ///
    /// # Type Parameters
    /// * `C` - Channel type (intentionally unused - rak-rs handles this internally)
    /// * `A` - Address type (intentionally unused - rak-rs handles this internally)
    pub fn on_query<C, A>(&self, _: C, _: A) -> String {
        // Return format matching RakNet unconnected pong data
        format!(
            "MCPE;{};{};{};{};{};{};{};Survival",
            self.config.bedrock.motd1,
            DEFAULT_BEDROCK_PROTOCOL,
            DEFAULT_BEDROCK_VERSION,
            0, // Online players (not tracked here)
            self.config.motd.max_players,
            1, // Server unique ID
            self.config.bedrock.motd2
        )
    }

    /// Check if a connection request should be accepted
    ///
    /// Based on GeyserServer.onConnectionRequest() in Java:
    /// - Checks IP whitelist for proxy protocol
    /// - Fires ConnectionRequestEvent
    /// - Logs connection attempt
    pub fn on_connection_request(&self, address: &SocketAddr) -> bool {
        use crate::event::ConnectionRequestEvent;
        use crate::geyser::Geyser;
        use crate::util::cidr::matches_any;
        use geyserite_api::EventBus;

        let privacy_policy = &self.privacy_policy;

        // Check HAProxy whitelist if proxy protocol is enabled
        // Java: if config.useHaproxyProtocol() && !allowedProxyIPs.isEmpty()
        //       check if address matches whitelistedIPsMatchers (CIDRMatcher list)
        if self.config.bedrock.enable_proxy_protocol && !self.proxy_whitelist_matchers.is_empty() {
            if !matches_any(&self.proxy_whitelist_matchers, &address.ip()) {
                self.connection_attempts.fetch_add(1, Ordering::Relaxed);
                debug!(
                    "Rejecting connection from {} - not in proxy protocol whitelist",
                    privacy_policy.address(*address)
                );
                return false;
            }
        }

        // Fire ConnectionRequestEvent
        let mut event = ConnectionRequestEvent::new(*address, None); // No proxy support yet
        Geyser::instance().event_bus().fire(&mut event);

        if event.is_cancelled() {
            debug!(
                "Connection request from {} was cancelled by event handler",
                privacy_policy.address(*address)
            );
            return false;
        }

        debug!("Connection request from {}", privacy_policy.address(*address));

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
