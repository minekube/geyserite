//! Mock Bedrock client for testing
//!
//! Provides a mock RakNet client that can send/receive Bedrock packets
//! to Geyserite during integration tests.

use crate::capture::CaptureEntry;
use crate::error::{HarnessError, HarnessResult};
use bytes::{BufMut, BytesMut};
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use geyserite_debug::{Direction, Protocol};
use parking_lot::Mutex;
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio::time::timeout;

/// Configuration for the mock Bedrock client
#[derive(Debug, Clone)]
pub struct MockBedrockConfig {
    /// Timeout for connection attempts
    pub connect_timeout: Duration,
    /// Timeout for packet receive operations
    pub receive_timeout: Duration,
    /// Whether to enable compression
    pub compression_enabled: bool,
    /// Compression threshold (bytes)
    pub compression_threshold: u16,
}

impl Default for MockBedrockConfig {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(10),
            receive_timeout: Duration::from_secs(5),
            compression_enabled: true,
            compression_threshold: 256,
        }
    }
}

/// Mock Bedrock client for sending/receiving packets to Geyserite
pub struct MockBedrockClient {
    /// Configuration
    config: MockBedrockConfig,
    /// Connected server address
    server_addr: SocketAddr,
    /// Internal connection state
    state: Arc<Mutex<ClientState>>,
    /// Channel to receive packets from the RakNet layer
    packet_rx: mpsc::Receiver<ReceivedPacket>,
    /// Channel to send packets through the RakNet layer
    packet_tx: mpsc::Sender<OutgoingPacket>,
    /// Packets received during the session
    received_packets: Vec<CaptureEntry>,
    /// Monotonic timestamp counter for capture entries
    timestamp_counter: u64,
}

/// Internal client state
#[derive(Debug, Default)]
struct ClientState {
    /// Whether connected
    connected: bool,
    /// Compression enabled after NetworkSettings
    compression_enabled: bool,
    /// Compression algorithm
    compression_algorithm: CompressionAlgorithm,
}

/// Compression algorithm
#[derive(Debug, Clone, Copy, Default)]
enum CompressionAlgorithm {
    #[default]
    Deflate,
    Snappy,
}

/// A received packet from the server
#[derive(Debug, Clone)]
struct ReceivedPacket {
    /// Raw packet bytes (decompressed)
    data: Vec<u8>,
    /// Timestamp when received (microseconds)
    timestamp_us: u64,
}

/// An outgoing packet to send
#[derive(Debug, Clone)]
struct OutgoingPacket {
    /// Raw packet bytes (will be compressed)
    data: Vec<u8>,
}

impl MockBedrockClient {
    /// Create a new mock Bedrock client
    ///
    /// Note: This is a simplified mock that simulates RakNet behavior.
    /// For full RakNet support, consider using the rak-rs library directly.
    pub async fn new(server_addr: SocketAddr, config: MockBedrockConfig) -> HarnessResult<Self> {
        let (packet_tx, _packet_rx_internal) = mpsc::channel(100);
        let (packet_rx_tx, packet_rx) = mpsc::channel(100);

        // For now, we create a basic UDP socket connection
        // Full RakNet implementation would handle reliability, ordering, etc.
        let _socket = UdpSocket::bind("0.0.0.0:0").await.map_err(|e| {
            HarnessError::ConnectionFailed(format!("Failed to bind UDP socket: {}", e))
        })?;

        // Start a background task to handle packet I/O
        // This is a placeholder - full implementation would use rak-rs
        tokio::spawn(async move {
            // Packet handling loop would go here
            let _ = packet_rx_tx;
        });

        Ok(Self {
            config,
            server_addr,
            state: Arc::new(Mutex::new(ClientState::default())),
            packet_rx,
            packet_tx,
            received_packets: Vec::new(),
            timestamp_counter: 0,
        })
    }

    /// Connect to the server
    pub async fn connect(&mut self) -> HarnessResult<()> {
        // In a full implementation, this would:
        // 1. Send RakNet connection request
        // 2. Handle handshake
        // 3. Establish session

        let mut state = self.state.lock();
        state.connected = true;
        Ok(())
    }

    /// Send a raw Bedrock packet
    ///
    /// The packet should be the uncompressed game packet (with packet ID varint header).
    pub async fn send_packet(&mut self, data: &[u8]) -> HarnessResult<()> {
        if !self.state.lock().connected {
            return Err(HarnessError::ConnectionFailed(
                "Not connected".to_string(),
            ));
        }

        // Compress if needed
        let packet_data = if self.state.lock().compression_enabled && data.len() > self.config.compression_threshold as usize {
            self.compress_packet(data)?
        } else {
            data.to_vec()
        };

        // Send through channel
        self.packet_tx
            .send(OutgoingPacket { data: packet_data })
            .await
            .map_err(|e| HarnessError::ConnectionFailed(format!("Failed to send packet: {}", e)))?;

        Ok(())
    }

    /// Send a capture entry's packet
    pub async fn send_capture_entry(&mut self, entry: &CaptureEntry) -> HarnessResult<()> {
        if let Some(bytes) = entry.data.as_raw_bytes() {
            self.send_packet(bytes).await
        } else {
            Err(HarnessError::MissingPackets(format!(
                "Capture entry {} has no raw bytes",
                entry.packet_name
            )))
        }
    }

    /// Receive a packet with timeout
    pub async fn receive_packet(&mut self) -> HarnessResult<CaptureEntry> {
        let result = timeout(self.config.receive_timeout, self.packet_rx.recv())
            .await
            .map_err(|_| HarnessError::Timeout {
                operation: "receive_packet".to_string(),
            })?
            .ok_or_else(|| HarnessError::ConnectionFailed("Channel closed".to_string()))?;

        // Decompress if needed
        let data = if self.state.lock().compression_enabled {
            self.decompress_packet(&result.data)?
        } else {
            result.data.clone()
        };

        // Extract packet ID from the data
        let (packet_id, _) = read_varint(&data);

        // Create capture entry
        self.timestamp_counter += 1000; // Increment by 1ms for each packet
        let entry = CaptureEntry {
            timestamp_us: result.timestamp_us,
            direction: Direction::ProxyToClient,
            protocol: Protocol::Bedrock,
            packet_id,
            packet_name: format!("Unknown_{}", packet_id), // Would need packet registry to resolve
            session_state: "InGame".to_string(),
            size_bytes: data.len(),
            data: crate::capture::CaptureData::Raw(data),
        };

        self.received_packets.push(entry.clone());
        Ok(entry)
    }

    /// Try to receive a packet without blocking
    pub fn try_receive_packet(&mut self) -> Option<CaptureEntry> {
        match self.packet_rx.try_recv() {
            Ok(result) => {
                let data = if self.state.lock().compression_enabled {
                    self.decompress_packet(&result.data).ok()?
                } else {
                    result.data.clone()
                };

                let (packet_id, _) = read_varint(&data);
                self.timestamp_counter += 1000;

                let entry = CaptureEntry {
                    timestamp_us: result.timestamp_us,
                    direction: Direction::ProxyToClient,
                    protocol: Protocol::Bedrock,
                    packet_id,
                    packet_name: format!("Unknown_{}", packet_id),
                    session_state: "InGame".to_string(),
                    size_bytes: data.len(),
                    data: crate::capture::CaptureData::Raw(data),
                };

                self.received_packets.push(entry.clone());
                Some(entry)
            }
            Err(_) => None,
        }
    }

    /// Drain all received packets
    pub fn drain_received(&mut self) -> Vec<CaptureEntry> {
        std::mem::take(&mut self.received_packets)
    }

    /// Get reference to received packets
    pub fn received_packets(&self) -> &[CaptureEntry] {
        &self.received_packets
    }

    /// Check if connected
    pub fn is_connected(&self) -> bool {
        self.state.lock().connected
    }

    /// Disconnect from the server
    pub async fn disconnect(&mut self) {
        let mut state = self.state.lock();
        state.connected = false;
    }

    /// Enable compression (called after NetworkSettings exchange)
    pub fn enable_compression(&mut self, algorithm: u16) {
        let mut state = self.state.lock();
        state.compression_enabled = true;
        state.compression_algorithm = match algorithm {
            0 => CompressionAlgorithm::Deflate,
            1 => CompressionAlgorithm::Snappy,
            _ => CompressionAlgorithm::Deflate,
        };
    }

    /// Compress a packet using the configured algorithm
    fn compress_packet(&self, data: &[u8]) -> HarnessResult<Vec<u8>> {
        let state = self.state.lock();
        match state.compression_algorithm {
            CompressionAlgorithm::Deflate => {
                let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
                encoder.write_all(data).map_err(|e| {
                    HarnessError::MockServerError(format!("Compression failed: {}", e))
                })?;
                encoder.finish().map_err(|e| {
                    HarnessError::MockServerError(format!("Compression finish failed: {}", e))
                })
            }
            CompressionAlgorithm::Snappy => {
                // Snappy compression would go here
                // For now, return uncompressed as fallback
                Ok(data.to_vec())
            }
        }
    }

    /// Decompress a packet using the configured algorithm
    fn decompress_packet(&self, data: &[u8]) -> HarnessResult<Vec<u8>> {
        let state = self.state.lock();
        match state.compression_algorithm {
            CompressionAlgorithm::Deflate => {
                let mut decoder = DeflateDecoder::new(data);
                let mut decompressed = Vec::new();
                decoder.read_to_end(&mut decompressed).map_err(|e| {
                    HarnessError::MockServerError(format!("Decompression failed: {}", e))
                })?;
                Ok(decompressed)
            }
            CompressionAlgorithm::Snappy => {
                // Snappy decompression would go here
                Ok(data.to_vec())
            }
        }
    }
}

/// Read a varint from bytes, returns (value, bytes_consumed)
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
fn write_varint(value: u32) -> Vec<u8> {
    let mut result = Vec::new();
    let mut v = value;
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

/// Builder for constructing Bedrock packets
pub struct PacketBuilder {
    buffer: BytesMut,
}

impl PacketBuilder {
    /// Create a new packet builder with the given packet ID
    pub fn new(packet_id: u32) -> Self {
        let mut builder = Self {
            buffer: BytesMut::with_capacity(256),
        };
        builder.write_varint(packet_id);
        builder
    }

    /// Write a varint
    pub fn write_varint(&mut self, value: u32) -> &mut Self {
        let bytes = write_varint(value);
        self.buffer.extend_from_slice(&bytes);
        self
    }

    /// Write bytes
    pub fn write_bytes(&mut self, bytes: &[u8]) -> &mut Self {
        self.buffer.extend_from_slice(bytes);
        self
    }

    /// Write a u8
    pub fn write_u8(&mut self, value: u8) -> &mut Self {
        self.buffer.put_u8(value);
        self
    }

    /// Write a u16 (little-endian)
    pub fn write_u16_le(&mut self, value: u16) -> &mut Self {
        self.buffer.put_u16_le(value);
        self
    }

    /// Write a u32 (little-endian)
    pub fn write_u32_le(&mut self, value: u32) -> &mut Self {
        self.buffer.put_u32_le(value);
        self
    }

    /// Write a u64 (little-endian)
    pub fn write_u64_le(&mut self, value: u64) -> &mut Self {
        self.buffer.put_u64_le(value);
        self
    }

    /// Write a string (length-prefixed with varint)
    pub fn write_string(&mut self, s: &str) -> &mut Self {
        self.write_varint(s.len() as u32);
        self.buffer.extend_from_slice(s.as_bytes());
        self
    }

    /// Build the packet bytes
    pub fn build(self) -> Vec<u8> {
        self.buffer.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_varint_roundtrip() {
        for value in [0, 1, 127, 128, 255, 256, 16383, 16384, 2097151, 2097152] {
            let encoded = write_varint(value);
            let (decoded, _) = read_varint(&encoded);
            assert_eq!(value, decoded, "Varint roundtrip failed for {}", value);
        }
    }

    #[test]
    fn test_packet_builder() {
        let mut builder = PacketBuilder::new(193); // RequestNetworkSettings
        builder.write_u32_le(662); // Protocol version
        let packet = builder.build();

        assert!(!packet.is_empty());
        let (packet_id, consumed) = read_varint(&packet);
        assert_eq!(packet_id, 193);
        assert!(consumed > 0);
    }
}
