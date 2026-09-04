//! Java protocol client for connecting to Java Edition servers
//!
//! Ported from:
//! - org/geysermc/mcprotocollib/network/ClientSession.java
//! - org/geysermc/mcprotocollib/network/session/ClientNetworkSession.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/network/ClientSession.java
//!
//! This module handles:
//! - TCP connection to Java servers
//! - Packet encoding/decoding
//! - Protocol state management
//! - Login flow

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bytes::BytesMut;
use tokio::io::{AsyncReadExt, AsyncWriteExt, ReadHalf, WriteHalf};
use tokio::net::TcpStream;
use tokio::sync::{Mutex, mpsc};

use crate::codec::PacketCodec;
use crate::error::{JavaProtocolError, Result};
use crate::packet::RawPacket;
use crate::state::ProtocolState;

/// Java Edition protocol version (26.2 = protocol 776)
pub const PROTOCOL_VERSION: i32 = 776;

/// Default Java Edition version string
pub const VERSION_STRING: &str = "26.2";

/// Cloneable handle for sending packets to the Java server.
///
/// This can be used independently of the recv loop, avoiding lock contention.
/// Packets are sent through a channel and written by a dedicated task.
#[derive(Clone)]
pub struct JavaClientSender {
    /// Channel to send packets to the write task
    tx: mpsc::UnboundedSender<RawPacket>,
    /// Whether the connection is still alive
    connected: Arc<AtomicBool>,
}

impl JavaClientSender {
    /// Send a raw packet to the server.
    ///
    /// This is non-blocking - the packet is queued and sent asynchronously.
    pub fn send(&self, packet: RawPacket) -> Result<()> {
        if !self.connected.load(Ordering::Acquire) {
            return Err(JavaProtocolError::ConnectionClosed);
        }
        self.tx.send(packet).map_err(|_| JavaProtocolError::ConnectionClosed)
    }

    /// Check if still connected
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Acquire)
    }
}

use std::sync::atomic::AtomicI32;

/// Java protocol client
///
/// Handles TCP connection to a Java server and packet I/O.
/// Based on MCProtocolLib's ClientSession.
///
/// Uses split TCP streams and a channel-based send path for concurrent
/// send/receive operations without lock contention.
pub struct JavaClient {
    /// TCP read half - used exclusively by recv_raw()
    read_half: Option<ReadHalf<TcpStream>>,
    /// TCP write half - moved to the send task
    write_half: Option<Arc<Mutex<WriteHalf<TcpStream>>>>,
    /// Receiver for packets to send
    send_rx: Option<mpsc::UnboundedReceiver<RawPacket>>,
    /// Sender handle for external use
    sender: Option<JavaClientSender>,
    /// Server address
    address: SocketAddr,
    /// Current protocol state
    state: ProtocolState,
    /// Packet codec for encoding (used by send task)
    send_codec: PacketCodec,
    /// Packet codec for decoding (used by recv_raw)
    recv_codec: PacketCodec,
    /// Read buffer for incoming data
    read_buffer: BytesMut,
    /// Whether the client is connected
    connected: Arc<AtomicBool>,
    /// Shared compression threshold for recv loop (-1 = disabled)
    compression_threshold: Arc<AtomicI32>,
}

impl JavaClient {
    /// Create a new Java client for the given server address
    pub fn new(address: SocketAddr) -> Self {
        // Create the send channel
        let (tx, rx) = mpsc::unbounded_channel();
        let connected = Arc::new(AtomicBool::new(false));
        let compression_threshold = Arc::new(AtomicI32::new(-1));

        let sender = JavaClientSender {
            tx,
            connected: connected.clone(),
        };

        Self {
            read_half: None,
            write_half: None,
            send_rx: Some(rx),
            sender: Some(sender),
            address,
            state: ProtocolState::Handshake,
            send_codec: PacketCodec::new(),
            recv_codec: PacketCodec::new(),
            read_buffer: BytesMut::with_capacity(4096),
            connected,
            compression_threshold,
        }
    }

    /// Connect to the Java server
    ///
    /// Based on MCProtocolLib's connect() method.
    /// Splits the TCP stream into separate read/write halves to allow
    /// concurrent send and receive operations without lock contention.
    pub async fn connect(&mut self, preamble: Option<&[u8]>) -> Result<()> {
        if self.connected.load(Ordering::Acquire) {
            return Err(JavaProtocolError::Protocol("Already connected".to_string()));
        }

        let mut stream = TcpStream::connect(self.address).await.map_err(|_| {
            JavaProtocolError::ConnectionFailed("Java backend connection failed".to_owned())
        })?;

        // Disable Nagle's algorithm for lower latency
        stream.set_nodelay(true).ok();
        if let Some(preamble) = preamble {
            use tokio::io::AsyncWriteExt;
            stream.write_all(preamble).await.map_err(|_| {
                JavaProtocolError::ConnectionFailed("Java backend connection failed".to_owned())
            })?;
        }

        tracing::debug!("Connected to configured Java server");

        // Split the stream into separate read and write halves
        // This allows concurrent send and receive without lock contention
        let (read_half, write_half) = tokio::io::split(stream);
        self.read_half = Some(read_half);
        self.write_half = Some(Arc::new(Mutex::new(write_half)));
        self.connected.store(true, Ordering::Release);
        self.state = ProtocolState::Handshake;

        Ok(())
    }

    /// Get a cloneable sender handle for sending packets.
    ///
    /// This can be used from multiple tasks without lock contention.
    pub fn sender(&self) -> Option<JavaClientSender> {
        self.sender.clone()
    }

    /// Take the send channel receiver (for use by the send task)
    pub fn take_send_rx(&mut self) -> Option<mpsc::UnboundedReceiver<RawPacket>> {
        self.send_rx.take()
    }

    /// Take the write half (for use by the send task)
    pub fn take_write_half(&mut self) -> Option<Arc<Mutex<WriteHalf<TcpStream>>>> {
        self.write_half.take()
    }

    /// Take the send codec (for use by the send task)
    pub fn take_send_codec(&mut self) -> PacketCodec {
        std::mem::replace(&mut self.send_codec, PacketCodec::new())
    }

    /// Take the recv components for direct ownership by the recv loop.
    ///
    /// Returns (read_half, recv_codec, read_buffer, compression_threshold) which can be used
    /// to receive packets without needing to lock the JavaClient.
    /// The compression_threshold is shared so enable_compression() updates it.
    pub fn take_recv_components(&mut self) -> Option<(ReadHalf<TcpStream>, PacketCodec, BytesMut, Arc<AtomicI32>)> {
        let read_half = self.read_half.take()?;
        let recv_codec = std::mem::replace(&mut self.recv_codec, PacketCodec::new());
        let read_buffer = std::mem::replace(&mut self.read_buffer, BytesMut::new());
        Some((read_half, recv_codec, read_buffer, self.compression_threshold.clone()))
    }

    /// Get a reference to the connected flag
    pub fn connected_flag(&self) -> Arc<AtomicBool> {
        self.connected.clone()
    }

    /// Check if connected to the server
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Acquire)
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
    ///
    /// Updates both send and receive codecs to use the same compression settings.
    pub fn enable_compression(&mut self, threshold: i32) {
        // Update the shared threshold so the recv loop (which may have taken the codec) sees it
        self.compression_threshold.store(threshold, Ordering::Release);
        // Also update the codecs directly for any remaining direct usage
        self.send_codec.enable_compression(threshold);
        self.recv_codec.enable_compression(threshold);
    }

    /// Get the shared compression threshold Arc
    ///
    /// Used when the recv loop needs to share the threshold after taking components.
    pub fn compression_threshold(&self) -> Arc<AtomicI32> {
        self.compression_threshold.clone()
    }

    /// Enable encryption with the given shared secret
    ///
    /// Updates both send and receive codecs to use the same encryption settings.
    pub fn enable_encryption(&mut self, shared_secret: &[u8]) {
        self.send_codec.enable_encryption(shared_secret);
        self.recv_codec.enable_encryption(shared_secret);
    }

    /// Send a raw packet to the server using the sender handle.
    ///
    /// This queues the packet for sending via the channel-based send path.
    /// For direct send access, use the `sender()` handle.
    pub fn send_raw(&self, packet: &RawPacket) -> Result<()> {
        if let Some(sender) = &self.sender {
            sender.send(packet.clone())
        } else {
            Err(JavaProtocolError::ConnectionClosed)
        }
    }

    /// Receive a raw packet from the server
    ///
    /// Uses the read half of the TCP stream. The send path uses a separate
    /// channel-based approach, so there's no lock contention.
    /// Returns None if no complete packet is available yet.
    pub async fn recv_raw(&mut self) -> Result<Option<RawPacket>> {
        let reader = self.read_half.as_mut().ok_or_else(|| {
            tracing::warn!("[JAVA RECV] No read half available");
            JavaProtocolError::ConnectionClosed
        })?;

        // Try to decode from existing buffer first
        match self.recv_codec.decode(&mut self.read_buffer) {
            Ok(Some(packet)) => {
                tracing::info!("[JAVA CLIENT RECV] Decoded packet from buffer: id={} len={}", packet.id, packet.data.len());
                return Ok(Some(packet));
            }
            Ok(None) => {
                // Only log when there's actual data in the buffer
                if self.read_buffer.len() > 0 {
                    tracing::info!("[JAVA CLIENT RECV] Buffer has {} bytes, need more data", self.read_buffer.len());
                }
            }
            Err(e) => {
                eprintln!(
                    "[JAVA CLIENT RECV] Decode error from buffer, buffer_len={}, payload=redacted",
                    self.read_buffer.len()
                );
                return Err(e);
            }
        }

        // Read more data from socket with timeout
        let mut temp_buf = [0u8; 4096];

        // Use a short timeout for the TCP read to allow the recv loop to check for closure
        let read_result = tokio::time::timeout(
            std::time::Duration::from_millis(50),
            reader.read(&mut temp_buf)
        ).await;

        match read_result {
            Err(_timeout) => {
                // Timeout - return None to allow recv loop to continue
                tracing::trace!("[JAVA CLIENT RECV] TCP read timeout (50ms), buffer={} bytes", self.read_buffer.len());
                return Ok(None);
            }
            Ok(Ok(0)) => {
                // Connection closed
                tracing::info!("[JAVA CLIENT RECV] TCP read returned 0 - connection closed");
                self.mark_disconnected();
                return Err(JavaProtocolError::ConnectionClosed);
            }
            Ok(Ok(n)) => {
                static TOTAL_BYTES_READ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
                let total = TOTAL_BYTES_READ.fetch_add(n, std::sync::atomic::Ordering::Relaxed) + n;
                self.read_buffer.extend_from_slice(&temp_buf[..n]);
                if total % 10000 < n || total < 1000 {
                    tracing::debug!("[JAVA CLIENT RECV] Read {} bytes from TCP, buffer now {} bytes (total read: {} bytes)", n, self.read_buffer.len(), total);
                } else {
                    tracing::trace!("[JAVA CLIENT RECV] Read {} bytes from TCP, buffer now {} bytes", n, self.read_buffer.len());
                }
            }
            Ok(Err(e)) => {
                tracing::error!("[JAVA CLIENT RECV] TCP read error: {:?}", e);
                return Err(JavaProtocolError::Io(e));
            }
        }

        // Try to decode again
        tracing::trace!("[JAVA CLIENT RECV] After read, trying to decode buffer of {} bytes", self.read_buffer.len());
        match self.recv_codec.decode(&mut self.read_buffer) {
            Ok(Some(packet)) => {
                tracing::debug!("[JAVA CLIENT RECV] Decode success: packet id={}, len={}", packet.id, packet.data.len());
                Ok(Some(packet))
            }
            Ok(None) => {
                tracing::trace!("[JAVA CLIENT RECV] Decode returned None (need more data), buffer={} bytes", self.read_buffer.len());
                Ok(None)
            }
            Err(e) => {
                tracing::error!("[JAVA RECV] Decode error after read, buffer_len={}, payload=redacted", self.read_buffer.len());
                Err(e)
            }
        }
    }

    /// Mark the connection as disconnected (sync version)
    fn mark_disconnected(&self) {
        self.connected.store(false, Ordering::Release);
    }

    /// Disconnect from the server
    ///
    /// Marks the connection as closed. The write half should be shut down
    /// separately by the send task.
    pub async fn disconnect(&mut self) {
        self.connected.store(false, Ordering::Release);
        // Shutdown write half if we still have it
        if let Some(write_half) = self.write_half.take() {
            let mut writer = write_half.lock().await;
            let _ = writer.shutdown().await;
        }
        // Clear read half
        self.read_half.take();
    }

    /// Get the server address
    pub fn address(&self) -> SocketAddr {
        self.address
    }
}

#[cfg(test)]
mod tests {
    use super::JavaClient;
    use tokio::io::AsyncReadExt;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn writes_proxy_preamble_before_any_java_packet() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let expected = b"PROXY TCP4 198.51.100.9 127.0.0.1 19132 25567\r\n";
        let accept = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut received = vec![0; expected.len()];
            stream.read_exact(&mut received).await.unwrap();
            received
        });

        let mut client = JavaClient::new(address);
        client.connect(Some(expected)).await.unwrap();
        assert_eq!(accept.await.unwrap(), expected);
        client.disconnect().await;
    }

    #[tokio::test]
    async fn connection_failures_do_not_include_the_configured_backend_address() {
        let mut client = JavaClient::new("127.0.0.1:0".parse().unwrap());
        let error = client.connect(None).await.unwrap_err().to_string();
        assert_eq!(error, "Failed to connect: Java backend connection failed");
        assert!(!error.contains("127.0.0.1"));
    }

    #[test]
    fn receive_decode_diagnostics_do_not_include_a_packet_preview() {
        let source = include_str!("client.rs");
        let preview_field = ["first", "_bytes"].concat();
        let byte_window = ["iter()", ".take(32)"].concat();
        assert!(!source.contains(&preview_field));
        assert!(!source.contains(&byte_window));
    }
}

impl Drop for JavaClient {
    fn drop(&mut self) {
        // Note: Can't do async drop, so just mark as disconnected
        // The stream will be dropped when the Arc count reaches 0
        self.connected.store(false, Ordering::Release);
    }
}

/// Standalone recv function that operates on taken recv components.
///
/// This allows the recv loop to own the recv components directly
/// without needing to lock the JavaClient.
///
/// The compression_threshold is shared so when enable_compression() is called,
/// this function sees the updated value.
///
/// Returns Ok(Some(packet)) if a packet was received,
/// Ok(None) if no complete packet is available yet,
/// Err if connection error.
pub async fn recv_raw_standalone(
    reader: &mut ReadHalf<TcpStream>,
    codec: &mut PacketCodec,
    buffer: &mut BytesMut,
    connected: &Arc<AtomicBool>,
    compression_threshold: &Arc<AtomicI32>,
) -> Result<Option<RawPacket>> {
    // Check if compression setting changed and update codec
    let threshold = compression_threshold.load(Ordering::Acquire);
    if threshold != codec.compression_threshold() {
        tracing::info!("[JAVA CLIENT RECV] Compression threshold changed to {}", threshold);
        codec.enable_compression(threshold);
    }

    // Try to decode from existing buffer first
    match codec.decode(buffer) {
        Ok(Some(packet)) => {
            tracing::info!("[JAVA CLIENT RECV] Decoded packet from buffer: id={} len={}", packet.id, packet.data.len());
            return Ok(Some(packet));
        }
        Ok(None) => {
            // Need more data
            if buffer.len() > 0 {
                tracing::trace!("[JAVA CLIENT RECV] Buffer has {} bytes, need more data", buffer.len());
            }
        }
        Err(e) => {
            tracing::error!("[JAVA CLIENT RECV] Decode error from buffer, buffer_len={}, payload=redacted", buffer.len());
            return Err(e);
        }
    }

    // Read more data from socket with timeout
    let mut temp_buf = [0u8; 4096];

    // Use a short timeout for the TCP read
    let read_result = tokio::time::timeout(
        std::time::Duration::from_millis(50),
        reader.read(&mut temp_buf)
    ).await;

    match read_result {
        Err(_timeout) => {
            // Timeout - return None to allow recv loop to continue
            tracing::trace!("[JAVA CLIENT RECV] TCP read timeout (50ms), buffer={} bytes", buffer.len());
            return Ok(None);
        }
        Ok(Ok(0)) => {
            // Connection closed
            tracing::info!("[JAVA CLIENT RECV] TCP read returned 0 - connection closed");
            connected.store(false, Ordering::Release);
            return Err(JavaProtocolError::ConnectionClosed);
        }
        Ok(Ok(n)) => {
            buffer.extend_from_slice(&temp_buf[..n]);
            tracing::trace!("[JAVA CLIENT RECV] Read {} bytes from TCP, buffer now {} bytes", n, buffer.len());
        }
        Ok(Err(e)) => {
            tracing::error!("[JAVA CLIENT RECV] TCP read error: {:?}", e);
            return Err(JavaProtocolError::Io(e));
        }
    }

    // Try to decode again
    match codec.decode(buffer) {
        Ok(Some(packet)) => {
            tracing::debug!("[JAVA CLIENT RECV] Decoded packet: id={} len={}", packet.id, packet.data.len());
            Ok(Some(packet))
        }
        Ok(None) => {
            tracing::trace!("[JAVA CLIENT RECV] Need more data, buffer={} bytes", buffer.len());
            Ok(None)
        }
        Err(e) => {
            tracing::error!("[JAVA RECV] Decode error after read, buffer_len={}, payload=redacted", buffer.len());
            Err(e)
        }
    }
}
