//! Server listener for accepting Bedrock client connections

use std::net::SocketAddr;
use std::sync::Arc;

use rak_rs::mcpe::motd::{Gamemode, Motd};
use rak_rs::Listener as RakListener;
use tracing::{debug, info};

use super::connection::Connection;
use super::error::ConnectionError;
use super::nethernet::ServerStatus;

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

    /// Creates a listener for Minecraft. `status` is asked for every ping with the address it came
    /// from. `broadcast_port` is the port clients are told to join, which port forwarding can change.
    pub async fn new_raknet(
        address: SocketAddr,
        max_mtu: u16,
        broadcast_port: u16,
        status: impl Fn(SocketAddr) -> ServerStatus + Send + Sync + 'static,
    ) -> Result<Self, ConnectionError> {
        let mut inner = RakListener::bind(address).await?;
        let server_guid = inner.id;
        inner.max_mtu_size = max_mtu;
        inner.motd_source = Some(Arc::new(move |client| {
            let status = status(client);
            Motd {
                edition: "MCPE".to_owned(),
                name: status.motd,
                sub_name: status.sub_motd,
                protocol: status.protocol as u16,
                version: status.version,
                player_count: status.players,
                player_max: status.max_players,
                // Can only be Survival or Creative as of 1.16.210.59
                gamemode: Gamemode::Survival,
                server_guid,
                port: Some(broadcast_port.to_string()),
                ipv6_port: Some(broadcast_port.to_string()),
                nintendo_limited: Some(false),
            }
        }));
        Ok(Self {
            inner,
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn answers_every_ping_with_the_current_status() {
        let mut listener = Listener::new_raknet("127.0.0.1:0".parse().unwrap(), 1200, 19133, |client| ServerStatus {
            motd: format!("for {}", client.port()),
            sub_motd: "Geyser".to_owned(),
            protocol: 975,
            version: "1.26.30".to_owned(),
            players: 1,
            max_players: 2,
            self_signed_auth: false,
        })
        .await
        .unwrap();
        listener.start().await.unwrap();
        let server = listener.inner.local_addr().unwrap();
        let guid = listener.inner.id;

        let mut ping = vec![0x01];
        ping.extend(1234u64.to_be_bytes());
        ping.extend([0, 255, 255, 0, 254, 254, 254, 254, 253, 253, 253, 253, 18, 52, 86, 120]);
        ping.extend(7u64.to_be_bytes());
        for _ in 0..2 {
            let client = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
            client.send_to(&ping, server).await.unwrap();
            let mut pong = [0; 512];
            let length = client.recv(&mut pong).await.unwrap();
            assert_eq!(pong[0], 0x1c);
            assert_eq!(pong[1..9], 1234u64.to_be_bytes());
            let motd = std::str::from_utf8(&pong[35..length]).unwrap();
            let port = client.local_addr().unwrap().port();
            assert_eq!(motd, format!("MCPE;for {port};975;1.26.30;1;2;{guid};Geyser;Survival;1;19133;19133;"));
        }
    }
}
