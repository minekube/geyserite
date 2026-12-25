//! Server listener for accepting Bedrock client connections

use std::net::SocketAddr;

use rak_rs::mcpe::motd::{Gamemode, Motd};
use rak_rs::Listener as RakListener;
use tracing::{debug, info};

use super::connection::Connection;
use super::error::ConnectionError;

/// Server listener that accepts incoming Bedrock connections
///
/// Wraps rak-rs Listener with Bedrock-specific configuration.
pub struct Listener {
    /// The underlying RakNet listener
    inner: RakListener,
    /// Server address
    address: SocketAddr,
    /// Whether the listener has started
    started: bool,
}

impl Listener {
    /// Bind a new listener to the specified address
    ///
    /// This creates the listener but does not start accepting connections yet.
    /// Call `start()` to begin accepting connections.
    pub async fn bind(address: &str) -> Result<Self, ConnectionError> {
        let addr: SocketAddr = address
            .parse()
            .map_err(|e| ConnectionError::InvalidAddress(format!("{address}: {e}")))?;

        Self::bind_addr(addr).await
    }

    /// Bind a new listener to the specified socket address
    pub async fn bind_addr(address: SocketAddr) -> Result<Self, ConnectionError> {
        info!("Binding Bedrock listener to {}", address);

        let listener = RakListener::bind(address).await?;

        Ok(Self {
            inner: listener,
            address,
            started: false,
        })
    }

    /// Create a new listener with Minecraft-specific MOTD settings
    ///
    /// This is the preferred method for creating a Bedrock server listener.
    pub async fn new_raknet(
        motd1: String,
        motd2: String,
        version_name: String,
        protocol_version: i32,
        max_players: u32,
        player_count: u32,
        address: SocketAddr,
        nintendo_limited: bool,
        max_mtu: u16,
    ) -> Result<Self, ConnectionError> {
        info!("Creating Bedrock listener on {} with MOTD: {}", address, motd1);

        let mut listener = RakListener::bind(address).await?;

        // Configure MOTD for Minecraft using rak-rs Motd struct
        // All fields match the standard Bedrock MOTD format
        let motd = Motd {
            edition: "MCPE".to_string(),
            name: motd1,
            sub_name: motd2,
            protocol: protocol_version as u16,
            version: version_name,
            player_count,
            player_max: max_players,
            gamemode: Gamemode::Survival,
            server_guid: rand::random::<u64>(),
            port: Some(address.port().to_string()),
            ipv6_port: Some(address.port().to_string()),
            nintendo_limited: Some(nintendo_limited),
        };

        listener.motd = motd;
        listener.max_mtu = max_mtu;

        Ok(Self {
            inner: listener,
            address,
            started: false,
        })
    }

    /// Start the listener to begin accepting connections
    pub async fn start(&mut self) -> Result<(), ConnectionError> {
        if self.started {
            return Ok(());
        }

        info!("Starting Bedrock listener on {}", self.address);
        self.inner.start().await?;
        self.started = true;

        Ok(())
    }

    /// Accept a new connection
    ///
    /// This blocks until a new connection is available.
    pub async fn accept(&mut self) -> Result<Connection, ConnectionError> {
        if !self.started {
            return Err(ConnectionError::RakNet("Listener not started".to_string()));
        }

        debug!("Waiting for connection on {}", self.address);
        let rak_conn = self.inner.accept().await?;
        // Player-address diagnostics are owned by the embedding server, which has the
        // configured privacy policy. This lower-level crate must not log a peer address.
        Ok(Connection::from_rak(rak_conn))
    }

    /// Stop the listener
    pub async fn stop(&mut self) -> Result<(), ConnectionError> {
        if !self.started {
            return Ok(());
        }

        info!("Stopping Bedrock listener on {}", self.address);
        self.inner.stop().await?;
        self.started = false;

        Ok(())
    }

    /// Get the address this listener is bound to
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Check if the listener has started
    pub fn is_started(&self) -> bool {
        self.started
    }

    /// Update the MOTD player count
    pub fn set_player_count(&mut self, count: u32) {
        self.inner.motd.player_count = count;
    }

    /// Update the MOTD
    pub fn set_motd(&mut self, motd1: &str, motd2: &str) {
        self.inner.motd.name = motd1.to_string();
        self.inner.motd.sub_name = motd2.to_string();
    }
}
