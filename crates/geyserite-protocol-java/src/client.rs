//! Java protocol client for connecting to Java Edition servers
//!
//! Based on MCProtocolLib's ClientSession.
//!
//! This module handles:
//! - TCP connection to Java servers
//! - Packet encoding/decoding
//! - Protocol state management
//! - Login flow

use std::net::SocketAddr;
use std::sync::Arc;

use bytes::BytesMut;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::Mutex;

use crate::codec::PacketCodec;
use crate::error::{JavaProtocolError, Result};
use crate::packet::RawPacket;
use crate::state::ProtocolState;

/// Java Edition protocol version (1.21.11 = protocol 774)
pub const PROTOCOL_VERSION: i32 = 774;

/// Default Java Edition version string
pub const VERSION_STRING: &str = "1.21.11";

/// Java protocol client
///
/// Handles TCP connection to a Java server and packet I/O.
/// Based on MCProtocolLib's ClientSession.
pub struct JavaClient {
    /// TCP connection to the server
    stream: Option<Arc<Mutex<TcpStream>>>,
    /// Server address
    address: SocketAddr,
    /// Current protocol state
    state: ProtocolState,
    /// Packet codec (handles framing, compression, encryption)
    codec: PacketCodec,
    /// Read buffer for incoming data
    read_buffer: BytesMut,
    /// Whether the client is connected
    connected: bool,
}

impl JavaClient {
    /// Create a new Java client for the given server address
    pub fn new(address: SocketAddr) -> Self {
        Self {
            stream: None,
            address,
            state: ProtocolState::Handshake,
            codec: PacketCodec::new(),
            read_buffer: BytesMut::with_capacity(4096),
            connected: false,
        }
    }

    /// Connect to the Java server
    ///
    /// Based on MCProtocolLib's connect() method.
    pub async fn connect(&mut self) -> Result<()> {
        if self.connected {
            return Err(JavaProtocolError::Protocol("Already connected".to_string()));
        }

        let stream = TcpStream::connect(self.address).await.map_err(|e| {
            JavaProtocolError::ConnectionFailed(format!("Failed to connect to {}: {}", self.address, e))
        })?;

        // Disable Nagle's algorithm for lower latency
        stream.set_nodelay(true).ok();

        self.stream = Some(Arc::new(Mutex::new(stream)));
        self.connected = true;
        self.state = ProtocolState::Handshake;

        Ok(())
    }

    /// Check if connected to the server
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Get the current protocol state
    pub fn state(&self) -> ProtocolState {
        self.state
    }

    /// Set the protocol state
    pub fn set_state(&mut self, state: ProtocolState) {
        self.state = state;
    }

    /// Enable compression with the given threshold
    pub fn enable_compression(&mut self, threshold: i32) {
        self.codec.enable_compression(threshold);
    }

    /// Enable encryption with the given shared secret
    pub fn enable_encryption(&mut self, shared_secret: &[u8]) {
        self.codec.enable_encryption(shared_secret);
    }

    /// Send a raw packet to the server
    pub async fn send_raw(&mut self, packet: &RawPacket) -> Result<()> {
        let stream = self.stream.as_ref().ok_or({
            JavaProtocolError::ConnectionClosed
        })?;

        let encoded = self.codec.encode(packet)?;

        // Log first few bytes of encoded packet
        let preview: Vec<u8> = encoded.iter().take(16).cloned().collect();
        tracing::info!(
            "[JAVA SEND] State={:?} PacketID={} (0x{:02X}) DataLen={} EncodedLen={} Bytes={:02X?}",
            self.state,
            packet.id,
            packet.id,
            packet.data.len(),
            encoded.len(),
            preview
        );

        let mut stream = stream.lock().await;
        stream.write_all(&encoded).await.map_err(|e| {
            JavaProtocolError::Io(e)
        })?;

        Ok(())
    }

    /// Receive a raw packet from the server
    ///
    /// Returns None if no complete packet is available yet.
    pub async fn recv_raw(&mut self) -> Result<Option<RawPacket>> {
        let stream = self.stream.as_ref().ok_or({
            JavaProtocolError::ConnectionClosed
        })?;

        // Try to decode from existing buffer first
        if let Some(packet) = self.codec.decode(&mut self.read_buffer)? {
            return Ok(Some(packet));
        }

        // Read more data from socket
        let mut stream = stream.lock().await;
        let mut temp_buf = [0u8; 4096];

        match stream.read(&mut temp_buf).await {
            Ok(0) => {
                // Connection closed
                drop(stream);
                self.disconnect().await;
                return Err(JavaProtocolError::ConnectionClosed);
            }
            Ok(n) => {
                self.read_buffer.extend_from_slice(&temp_buf[..n]);
            }
            Err(e) => {
                return Err(JavaProtocolError::Io(e));
            }
        }

        drop(stream);

        // Try to decode again
        self.codec.decode(&mut self.read_buffer)
    }

    /// Disconnect from the server
    pub async fn disconnect(&mut self) {
        if let Some(stream) = self.stream.take() {
            let mut stream = stream.lock().await;
            let _ = stream.shutdown().await;
        }
        self.connected = false;
    }

    /// Get the server address
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Get a clone of the stream Arc for sharing
    pub fn stream(&self) -> Option<Arc<Mutex<TcpStream>>> {
        self.stream.clone()
    }
}

impl Drop for JavaClient {
    fn drop(&mut self) {
        // Note: Can't do async drop, so just mark as disconnected
        // The stream will be dropped when the Arc count reaches 0
        self.connected = false;
    }
}
