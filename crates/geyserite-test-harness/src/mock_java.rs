//! Mock Java server for testing
//!
//! Provides a mock TCP server that responds to Geyserite's Java Edition
//! protocol requests with pre-recorded responses from packet captures.

use crate::capture::{Capture, CaptureEntry};
use crate::error::{HarnessError, HarnessResult};
// bytes used for packet building
use geyserite_debug::{Direction, Protocol};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
// mpsc used for internal communication
use tokio::time::timeout;

/// Configuration for the mock Java server
#[derive(Debug, Clone)]
pub struct MockJavaConfig {
    /// Port to listen on (0 for auto-assign)
    pub port: u16,
    /// Read timeout for packets
    pub read_timeout: Duration,
    /// Whether to auto-respond with captured packets
    pub auto_respond: bool,
}

impl Default for MockJavaConfig {
    fn default() -> Self {
        Self {
            port: 0, // Auto-assign
            read_timeout: Duration::from_secs(5),
            auto_respond: true,
        }
    }
}

/// Mock Java server that responds to Geyserite's Java requests
pub struct MockJavaServer {
    /// Configuration
    config: MockJavaConfig,
    /// TCP listener
    listener: TcpListener,
    /// Bound address
    bound_addr: SocketAddr,
    /// Expected responses: packet_id → response data
    responses: Arc<Mutex<HashMap<i32, Vec<ResponseEntry>>>>,
    /// All received packets (for assertions)
    received_packets: Arc<Mutex<Vec<CaptureEntry>>>,
    /// Packet counter for timestamps
    packet_counter: Arc<Mutex<u64>>,
    /// Active sessions
    sessions: Arc<Mutex<Vec<MockJavaSession>>>,
}

/// A pre-configured response for a packet
#[derive(Debug, Clone)]
struct ResponseEntry {
    /// Response packet data
    data: Vec<u8>,
    /// Packet name for logging
    name: String,
    /// Whether this response has been used
    used: bool,
}

impl MockJavaServer {
    /// Create and start a new mock Java server
    pub async fn start(config: MockJavaConfig) -> HarnessResult<Self> {
        let addr = format!("127.0.0.1:{}", config.port);
        let listener = TcpListener::bind(&addr).await.map_err(|e| {
            HarnessError::MockServerError(format!("Failed to bind TCP listener: {}", e))
        })?;

        let bound_addr = listener.local_addr().map_err(|e| {
            HarnessError::MockServerError(format!("Failed to get local address: {}", e))
        })?;

        tracing::info!("Mock Java server listening on {}", bound_addr);

        Ok(Self {
            config,
            listener,
            bound_addr,
            responses: Arc::new(Mutex::new(HashMap::new())),
            received_packets: Arc::new(Mutex::new(Vec::new())),
            packet_counter: Arc::new(Mutex::new(0)),
            sessions: Arc::new(Mutex::new(Vec::new())),
        })
    }

    /// Get the address the server is bound to
    pub fn address(&self) -> SocketAddr {
        self.bound_addr
    }

    /// Get the port the server is bound to
    pub fn port(&self) -> u16 {
        self.bound_addr.port()
    }

    /// Configure expected responses from a capture file
    ///
    /// Extracts S→P (server to proxy) packets from the capture
    /// and uses them as responses to matching P→S (proxy to server) requests.
    pub fn load_responses_from_capture(&mut self, capture: &Capture) {
        let server_packets = capture.server_to_proxy();
        let mut responses = self.responses.lock();

        for entry in server_packets {
            if let Some(data) = entry.data.as_raw_bytes() {
                let response = ResponseEntry {
                    data: data.to_vec(),
                    name: entry.packet_name.clone(),
                    used: false,
                };

                responses
                    .entry(entry.packet_id as i32)
                    .or_insert_with(Vec::new)
                    .push(response);
            }
        }

        tracing::debug!(
            "Loaded {} unique packet types as responses",
            responses.len()
        );
    }

    /// Add a specific response for a packet ID
    pub fn expect_packet(&mut self, packet_id: i32, name: &str, response: Vec<u8>) {
        let mut responses = self.responses.lock();
        responses
            .entry(packet_id)
            .or_insert_with(Vec::new)
            .push(ResponseEntry {
                data: response,
                name: name.to_string(),
                used: false,
            });
    }

    /// Accept a connection from Geyserite
    pub async fn accept_connection(&self) -> HarnessResult<MockJavaSession> {
        let (stream, addr) = self.listener.accept().await.map_err(|e| {
            HarnessError::MockServerError(format!("Failed to accept connection: {}", e))
        })?;

        tracing::info!("Mock Java server accepted connection from {}", addr);

        let session = MockJavaSession::new(
            stream,
            addr,
            self.responses.clone(),
            self.received_packets.clone(),
            self.packet_counter.clone(),
            self.config.read_timeout,
        );

        self.sessions.lock().push(session.clone());
        Ok(session)
    }

    /// Accept a connection with timeout
    pub async fn accept_connection_timeout(&self, timeout_duration: Duration) -> HarnessResult<MockJavaSession> {
        timeout(timeout_duration, self.accept_connection())
            .await
            .map_err(|_| HarnessError::Timeout {
                operation: "accept_connection".to_string(),
            })?
    }

    /// Get all received packets across all sessions
    pub fn received_packets(&self) -> Vec<CaptureEntry> {
        self.received_packets.lock().clone()
    }

    /// Clear received packets
    pub fn clear_received(&self) {
        self.received_packets.lock().clear();
    }

    /// Get count of unused responses
    pub fn unused_response_count(&self) -> usize {
        self.responses
            .lock()
            .values()
            .flat_map(|v| v.iter())
            .filter(|r| !r.used)
            .count()
    }
}

/// A single Java client session (connection from Geyserite)
#[derive(Clone)]
pub struct MockJavaSession {
    /// Remote address
    pub remote_addr: SocketAddr,
    /// Shared stream wrapped for async operations
    stream: Arc<tokio::sync::Mutex<TcpStream>>,
    /// Expected responses
    responses: Arc<Mutex<HashMap<i32, Vec<ResponseEntry>>>>,
    /// Received packets
    received_packets: Arc<Mutex<Vec<CaptureEntry>>>,
    /// Packet counter
    packet_counter: Arc<Mutex<u64>>,
    /// Read timeout
    read_timeout: Duration,
    /// Session state
    state: Arc<Mutex<SessionState>>,
}

/// Java protocol session state
#[derive(Debug, Clone, Default)]
struct SessionState {
    /// Current protocol state (handshake, status, login, configuration, play)
    protocol_state: JavaProtocolState,
    /// Compression threshold (-1 = disabled)
    compression_threshold: i32,
    /// Whether encryption is enabled
    encryption_enabled: bool,
}

/// Java protocol states
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum JavaProtocolState {
    #[default]
    Handshake,
    Status,
    Login,
    Configuration,
    Play,
}

impl MockJavaSession {
    fn new(
        stream: TcpStream,
        remote_addr: SocketAddr,
        responses: Arc<Mutex<HashMap<i32, Vec<ResponseEntry>>>>,
        received_packets: Arc<Mutex<Vec<CaptureEntry>>>,
        packet_counter: Arc<Mutex<u64>>,
        read_timeout: Duration,
    ) -> Self {
        Self {
            remote_addr,
            stream: Arc::new(tokio::sync::Mutex::new(stream)),
            responses,
            received_packets,
            packet_counter,
            read_timeout,
            state: Arc::new(Mutex::new(SessionState::default())),
        }
    }

    /// Read a packet from Geyserite
    pub async fn read_packet(&self) -> HarnessResult<CaptureEntry> {
        let mut stream = self.stream.lock().await;

        // Read packet length (varint)
        let packet_len = self.read_varint(&mut *stream).await?;
        if packet_len == 0 {
            return Err(HarnessError::ConnectionFailed("Empty packet".to_string()));
        }

        // Read packet data
        let mut data = vec![0u8; packet_len as usize];
        timeout(self.read_timeout, stream.read_exact(&mut data))
            .await
            .map_err(|_| HarnessError::Timeout {
                operation: "read_packet".to_string(),
            })?
            .map_err(|e| HarnessError::Io(e))?;

        // Extract packet ID (varint at start of data)
        let (packet_id, _consumed) = read_varint(&data);

        // Create capture entry
        let mut counter = self.packet_counter.lock();
        *counter += 1000;
        let timestamp = *counter;

        let entry = CaptureEntry {
            timestamp_us: timestamp,
            direction: Direction::ProxyToServer,
            protocol: Protocol::Java,
            packet_id,
            packet_name: self.packet_name(packet_id),
            session_state: format!("{:?}", self.state.lock().protocol_state),
            size_bytes: data.len(),
            data: crate::capture::CaptureData::Raw(data),
        };

        self.received_packets.lock().push(entry.clone());
        Ok(entry)
    }

    /// Read a varint from the stream
    async fn read_varint(&self, stream: &mut TcpStream) -> HarnessResult<i32> {
        let mut value = 0i32;
        let mut shift = 0;

        loop {
            let mut byte = [0u8; 1];
            timeout(self.read_timeout, stream.read_exact(&mut byte))
                .await
                .map_err(|_| HarnessError::Timeout {
                    operation: "read_varint".to_string(),
                })?
                .map_err(|e| HarnessError::Io(e))?;

            value |= ((byte[0] & 0x7F) as i32) << shift;
            if byte[0] & 0x80 == 0 {
                break;
            }
            shift += 7;
            if shift >= 35 {
                return Err(HarnessError::MockServerError(
                    "Varint too large".to_string(),
                ));
            }
        }

        Ok(value)
    }

    /// Send a packet to Geyserite
    pub async fn send_packet(&self, packet_id: i32, data: &[u8]) -> HarnessResult<()> {
        let mut stream = self.stream.lock().await;

        // Build packet: [packet_id varint][data]
        let mut packet_data = write_varint(packet_id);
        packet_data.extend_from_slice(data);

        // Build frame: [length varint][packet_data]
        let mut frame = write_varint(packet_data.len() as i32);
        frame.extend_from_slice(&packet_data);

        stream.write_all(&frame).await.map_err(|e| {
            HarnessError::MockServerError(format!("Failed to write packet: {}", e))
        })?;

        stream.flush().await.map_err(|e| {
            HarnessError::MockServerError(format!("Failed to flush: {}", e))
        })?;

        Ok(())
    }

    /// Send a raw packet (already framed)
    pub async fn send_raw(&self, data: &[u8]) -> HarnessResult<()> {
        let mut stream = self.stream.lock().await;
        stream.write_all(data).await.map_err(|e| {
            HarnessError::MockServerError(format!("Failed to write raw packet: {}", e))
        })?;
        stream.flush().await.map_err(|e| {
            HarnessError::MockServerError(format!("Failed to flush: {}", e))
        })?;
        Ok(())
    }

    /// Handle a packet by sending the configured response (if any)
    pub async fn auto_respond(&self, received: &CaptureEntry) -> HarnessResult<bool> {
        // Extract data while holding the lock, then drop the lock before awaiting
        let data_to_send = {
            let mut responses = self.responses.lock();
            if let Some(entries) = responses.get_mut(&(received.packet_id as i32)) {
                // Find first unused response
                if let Some(response) = entries.iter_mut().find(|r| !r.used) {
                    let data = response.data.clone();
                    response.used = true;
                    Some(data)
                } else {
                    None
                }
            } else {
                None
            }
        }; // Lock is dropped here

        if let Some(data) = data_to_send {
            self.send_raw(&data).await?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Read packet and auto-respond in a loop
    pub async fn handle_packets(&self) -> HarnessResult<()> {
        loop {
            match self.read_packet().await {
                Ok(entry) => {
                    tracing::debug!(
                        "Received Java packet: {} (id={})",
                        entry.packet_name,
                        entry.packet_id
                    );

                    // Update protocol state based on packet
                    self.update_state(&entry);

                    // Auto-respond if configured
                    if !self.auto_respond(&entry).await? {
                        tracing::warn!(
                            "No response configured for packet {} (id={})",
                            entry.packet_name,
                            entry.packet_id
                        );
                    }
                }
                Err(HarnessError::Timeout { .. }) => {
                    // Timeout is normal when waiting for packets
                    continue;
                }
                Err(e) => {
                    tracing::warn!("Error reading packet: {}", e);
                    return Err(e);
                }
            }
        }
    }

    /// Update protocol state based on received packet
    fn update_state(&self, entry: &CaptureEntry) {
        let mut state = self.state.lock();

        // Handle state transitions based on packet IDs
        // These are common Java protocol packets that trigger state changes
        match entry.packet_id {
            0x00 if state.protocol_state == JavaProtocolState::Handshake => {
                // Handshake packet - next state determined by intent field
                // For now, assume login intent
                state.protocol_state = JavaProtocolState::Login;
            }
            0x02 if state.protocol_state == JavaProtocolState::Login => {
                // Login Success - transition to configuration or play
                state.protocol_state = JavaProtocolState::Configuration;
            }
            0x03 if state.protocol_state == JavaProtocolState::Configuration => {
                // Finish Configuration - transition to play
                state.protocol_state = JavaProtocolState::Play;
            }
            _ => {}
        }
    }

    /// Get packet name from ID (simplified)
    fn packet_name(&self, packet_id: u32) -> String {
        let state = self.state.lock();
        match state.protocol_state {
            JavaProtocolState::Handshake => match packet_id {
                0x00 => "Handshake".to_string(),
                _ => format!("Unknown_Handshake_{}", packet_id),
            },
            JavaProtocolState::Login => match packet_id {
                0x00 => "LoginStart".to_string(),
                0x01 => "EncryptionResponse".to_string(),
                0x02 => "LoginPluginResponse".to_string(),
                0x03 => "LoginAcknowledged".to_string(),
                _ => format!("Unknown_Login_{}", packet_id),
            },
            JavaProtocolState::Configuration => match packet_id {
                0x00 => "ClientInformation".to_string(),
                0x01 => "CookieResponse".to_string(),
                0x02 => "PluginMessage".to_string(),
                0x03 => "AcknowledgeFinishConfiguration".to_string(),
                0x04 => "KeepAlive".to_string(),
                0x05 => "Pong".to_string(),
                0x06 => "ResourcePackResponse".to_string(),
                0x07 => "KnownPacks".to_string(),
                _ => format!("Unknown_Config_{}", packet_id),
            },
            JavaProtocolState::Play => match packet_id {
                0x00 => "TeleportConfirm".to_string(),
                0x01 => "QueryBlockNbt".to_string(),
                0x05 => "ChatCommand".to_string(),
                0x06 => "SignedChatCommand".to_string(),
                0x07 => "ChatMessage".to_string(),
                0x12 => "KeepAlive".to_string(),
                0x14 => "PlayerPosition".to_string(),
                0x15 => "PlayerPositionAndRotation".to_string(),
                0x16 => "PlayerRotation".to_string(),
                0x17 => "PlayerOnGround".to_string(),
                _ => format!("Unknown_Play_{}", packet_id),
            },
            _ => format!("Unknown_{}", packet_id),
        }
    }

    /// Get current protocol state
    pub fn protocol_state(&self) -> JavaProtocolState {
        self.state.lock().protocol_state
    }

    /// Set protocol state manually
    pub fn set_protocol_state(&self, state: JavaProtocolState) {
        self.state.lock().protocol_state = state;
    }
}

/// Read a varint from bytes
fn read_varint(data: &[u8]) -> (u32, usize) {
    let mut value = 0u32;
    let mut shift = 0;
    let mut consumed = 0;

    for &byte in data {
        consumed += 1;
        value |= ((byte & 0x7F) as u32) << shift;
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift >= 35 {
            break;
        }
    }

    (value, consumed)
}

/// Write a varint to bytes
fn write_varint(value: i32) -> Vec<u8> {
    let mut result = Vec::new();
    let mut v = value as u32;
    loop {
        let mut byte = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 {
            byte |= 0x80;
        }
        result.push(byte);
        if v == 0 {
            break;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_varint_roundtrip() {
        for value in [0, 1, 127, 128, 255, 256, 16383, 16384, 2097151] {
            let encoded = write_varint(value);
            let (decoded, _) = read_varint(&encoded);
            assert_eq!(value as u32, decoded);
        }
    }

    #[tokio::test]
    async fn test_server_start() {
        let config = MockJavaConfig {
            port: 0, // Auto-assign
            ..Default::default()
        };
        let server = MockJavaServer::start(config).await.unwrap();
        assert!(server.port() > 0);
    }
}
