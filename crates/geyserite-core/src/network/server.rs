//! Bedrock server implementation - handles incoming Bedrock client connections
//!
//! Starts and stops the listeners, as GeyserImpl does in Java.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use bedrock_protocol_rs::network::nethernet::NetherNetListener;
use bedrock_protocol_rs::network::{Connection, ConnectionError, Listener};
use parking_lot::RwLock;
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

use super::{connection_requests, nethernet_server, raknet_server};
use crate::config::GeyserConfig;
use crate::geyser::Geyser;
use crate::privacy::PrivacyPolicy;

/// Server name used in ping responses
pub const SERVER_NAME: &str = "Geyserite";

/// Bedrock server that listens for and handles incoming connections
///
/// NetherNet always runs once bound, RakNet only with the "both" transport.
pub struct GeyserServer {
    /// The RakNet listener
    listener: Option<Listener>,

    /// The NetherNet listener, which also answers signaling
    nethernet: Option<NetherNetListener>,

    /// Where the config lives, and the identity of this server next to it
    config_folder: PathBuf,

    /// Socket address the server is bound to
    address: SocketAddr,

    /// Server configuration
    config: Arc<GeyserConfig>,

    /// Connection attempt counter (for debugging/stats)
    connection_attempts: Arc<AtomicU32>,

    /// Whether the server is running
    running: RwLock<bool>,

    /// Channel to send new connections to the session manager
    connection_tx: Option<mpsc::Sender<Connection>>,

    /// Shared runtime policy for player diagnostics.
    privacy_policy: Arc<PrivacyPolicy>,
}

impl GeyserServer {
    /// Create a new GeyserServer
    ///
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

        Self {
            listener: None,
            nethernet: None,
            config_folder: PathBuf::new(),
            address,
            config,
            connection_attempts: Arc::default(),
            running: RwLock::new(false),
            connection_tx: None,
            privacy_policy,
        }
    }

    /// Keeps the state that outlives a restart in this folder instead of the working directory.
    pub fn with_config_folder(mut self, config_folder: PathBuf) -> Self {
        self.config_folder = config_folder;
        self
    }

    /// Bind the server to its configured address
    ///
    /// Based on GeyserImpl.startInstance() in Java: RakNet takes the UDP side of the Bedrock port,
    /// NetherNet signaling its TCP side, and WebRTC the UDP side too if RakNet is not running.
    pub async fn bind(&mut self) -> anyhow::Result<()> {
        info!("Starting Bedrock server on {}", self.address);

        let nethernet =
            nethernet_server::bind(self.config.clone(), &self.config_folder, self.privacy_policy.clone()).await?;
        self.nethernet = Some(nethernet);
        if !self.config.bedrock.transport.raknet() {
            return Ok(());
        }

        let attempts = self.connection_attempts.clone();
        let listener = raknet_server::bind(Geyser::instance(), &self.config, self.address, attempts).await?;

        self.listener = Some(listener);

        Ok(())
    }

    /// Start accepting connections
    ///
    /// This spawns a task that accepts connections and creates sessions.
    /// Based on the accept loop in GeyserServerInitializer.initSession()
    pub async fn start(&mut self, connection_tx: mpsc::Sender<Connection>) -> anyhow::Result<()> {
        if self.nethernet.is_none() {
            anyhow::bail!("Server not bound");
        }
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

            // Both only wait on a channel, so nothing is lost when the other one is first
            let accepted = tokio::select! {
                accepted = accept_raknet(&mut self.listener) => accepted,
                accepted = accept_nethernet(&mut self.nethernet) => match accepted {
                    // RakNet asked before the handshake already
                    Ok(connection) if !self.on_connection_request(&connection) => {
                        connection.close().await;
                        continue;
                    }
                    accepted => accepted,
                },
            };

            match accepted {
                Ok(connection) => {
                    debug!("Accepted connection from {}", privacy_policy.address(connection.address()));
                    if let Err(e) = tx.send(connection).await {
                        error!("Failed to send connection to session manager: {}", e);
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

    /// Whether a NetherNet client may connect.
    ///
    /// Ported from: org/geysermc/geyser/network/bedrock/nethernet/NetherNetChannelInitialiser.java
    fn on_connection_request(&self, connection: &Connection) -> bool {
        self.connection_attempts.fetch_add(1, Ordering::Relaxed);
        let Some((signaled, reported)) = connection.nethernet_addresses() else {
            return false; // Not a NetherNet connection
        };
        if signaled.address != reported.address {
            let address = self.privacy_policy.address(signaled.address);
            let via = signaled.via.map(|via| format!(" via {}", self.privacy_policy.address(via))).unwrap_or_default();
            debug!("NetherNet signaling met {address} ({}{via})", signaled.source);
        }
        let source = reported.source.to_string();
        connection_requests::accept(Geyser::instance(), reported.address, reported.via, Some(&source))
    }

    /// Shutdown the server
    ///
    /// Based on GeyserServer.shutdown() in Java
    pub async fn shutdown(&mut self) {
        info!("Shutting down Bedrock server");
        *self.running.write() = false;

        if let Some(nethernet) = self.nethernet.as_mut() {
            nethernet.stop();
        }
        if let Some(listener) = self.listener.take() {
            listener.close().await;
        }

        info!("Bedrock server stopped");
    }

    /// Get the number of connection attempts
    pub fn connection_attempts(&self) -> u32 {
        self.connection_attempts.load(Ordering::Relaxed)
    }

    /// Check if the server is running
    pub fn is_running(&self) -> bool {
        *self.running.read()
    }
}

/// The next RakNet client. Never returns if RakNet is off.
async fn accept_raknet(listener: &mut Option<Listener>) -> Result<Connection, ConnectionError> {
    match listener {
        Some(listener) => listener.accept().await,
        None => std::future::pending().await,
    }
}

/// The next NetherNet client. Reports once that the listener is gone, and never returns after that.
async fn accept_nethernet(listener: &mut Option<NetherNetListener>) -> Result<Connection, ConnectionError> {
    match listener {
        Some(running) => {
            let accepted = running.accept().await;
            if accepted.is_err() {
                *listener = None;
            }
            accepted
        }
        None => std::future::pending().await,
    }
}
