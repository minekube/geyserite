//! Downstream session - wrapper around the Java server connection
//!
//! Ported from: org/geysermc/geyser/session/DownstreamSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/DownstreamSession.java
//!
//! This module wraps the Java protocol client connection and provides
//! a high-level interface for sending packets to the Java server.

use std::net::SocketAddr;
use std::sync::Arc;

use geyserite_protocol_java::{JavaClient, JavaProtocolError, ProtocolState};
use geyserite_protocol_java::packet::RawPacket;
use tokio::sync::Mutex;
use tracing::{debug, error, info};

/// Wrapper around the Java server connection (downstream = proxy → server direction)
///
/// Based on Java's DownstreamSession which wraps MCProtocolLib's ClientSession.
/// Handles:
/// - Sending packets to the Java server
/// - Connection state management
/// - Protocol state transitions
pub struct DownstreamSession {
    /// The underlying Java protocol client
    client: Arc<Mutex<JavaClient>>,
    /// Server address
    address: SocketAddr,
}

impl DownstreamSession {
    /// Create a new DownstreamSession by connecting to a Java server
    ///
    /// Based on Java's DownstreamSession constructor and connectDownstream() logic.
    pub async fn connect(address: SocketAddr) -> Result<Self, JavaProtocolError> {
        info!("Connecting to Java server at {}", address);

        let mut client = JavaClient::new(address);
        client.connect().await?;

        debug!("Connected to Java server at {}", address);

        Ok(Self {
            client: Arc::new(Mutex::new(client)),
            address,
        })
    }

    /// Send a raw packet to the Java server
    ///
    /// Based on DownstreamSession.sendPacket() in Java
    pub async fn send_packet(&self, packet: &RawPacket) -> Result<(), JavaProtocolError> {
        let client = self.client.lock().await;
        if !client.is_connected() {
            return Err(JavaProtocolError::ConnectionClosed);
        }
        client.send_raw(packet).await
    }

    /// Receive a raw packet from the Java server
    ///
    /// Returns None if no complete packet is available yet.
    pub async fn recv_packet(&self) -> Result<Option<RawPacket>, JavaProtocolError> {
        let mut client = self.client.lock().await;
        if !client.is_connected() {
            return Err(JavaProtocolError::ConnectionClosed);
        }
        client.recv_raw().await
    }

    /// Disconnect from the Java server
    ///
    /// Based on DownstreamSession.disconnect() in Java
    pub async fn disconnect(&self) {
        debug!("Disconnecting from Java server at {}", self.address);
        let mut client = self.client.lock().await;
        client.disconnect().await;
    }

    /// Check if the connection is closed
    ///
    /// Based on DownstreamSession.isClosed() in Java
    pub async fn is_closed(&self) -> bool {
        let client = self.client.lock().await;
        !client.is_connected()
    }

    /// Get the current protocol state
    pub async fn state(&self) -> ProtocolState {
        let client = self.client.lock().await;
        client.state()
    }

    /// Set the protocol state
    pub async fn set_state(&self, state: ProtocolState) {
        let mut client = self.client.lock().await;
        client.set_state(state);
    }

    /// Enable compression with the given threshold
    pub async fn enable_compression(&self, threshold: i32) {
        let mut client = self.client.lock().await;
        client.enable_compression(threshold);
    }

    /// Enable encryption with the given shared secret
    pub async fn enable_encryption(&self, shared_secret: &[u8]) {
        let mut client = self.client.lock().await;
        client.enable_encryption(shared_secret);
    }

    /// Get the server address
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Get a clone of the client Arc for sharing
    pub fn client(&self) -> Arc<Mutex<JavaClient>> {
        Arc::clone(&self.client)
    }
}
