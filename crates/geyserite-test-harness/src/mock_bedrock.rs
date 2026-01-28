//! Mock Bedrock client for testing
//!
//! Uses rak-rs Client to handle RakNet connection and pump raw captured bytes.
//! This is a thin wrapper that handles the RakNet layer so we can replay
//! captured packet bytes directly.
//!
//! ## Known Issue
//!
//! Currently, rak-rs client cannot connect to rak-rs server due to MTU discovery
//! failing during the handshake phase. Ping works, but connection doesn't.
//! Real Bedrock clients (iOS, Android, Windows) work fine.
//!
//! Until this is resolved, automated E2E tests require manual client connection
//! or a lower-level UDP capture/replay approach.

use crate::capture::CaptureEntry;
use crate::error::{HarnessError, HarnessResult};
use bedrock_protocol_rs::packet::{
    BedrockPacket, RequestNetworkSettingsPacket, VersionedPacket,
};
use bytes::BytesMut;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::io::Write;
use geyserite_debug::{Direction, Protocol};
use rak_rs::client::Client;
use std::io::Read;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::time::timeout;

/// Configuration for the mock Bedrock client
#[derive(Debug, Clone)]
pub struct MockBedrockConfig {
    /// Timeout for connection attempts
    pub connect_timeout: Duration,
    /// Timeout for packet receive operations
    pub receive_timeout: Duration,
    /// RakNet protocol version (11 for MCPE)
    pub raknet_version: u8,
    /// Maximum Transmission Unit
    pub mtu: u16,
}

impl Default for MockBedrockConfig {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(30),
            receive_timeout: Duration::from_secs(5),
            raknet_version: 11, // Standard MCPE RakNet version
            mtu: 1492, // Use larger MTU to reduce fragmentation
        }
    }
}

/// Mock Bedrock client that uses rak-rs for RakNet and pumps raw bytes
pub struct MockBedrockClient {
    /// Configuration
    config: MockBedrockConfig,
    /// The rak-rs client
    client: Client,
    /// Connected server address
    server_addr: SocketAddr,
    /// Whether we're connected
    connected: bool,
    /// Packets received during the session
    received_packets: Vec<CaptureEntry>,
    /// Monotonic timestamp counter for capture entries
    timestamp_counter: u64,
    /// Whether compression is enabled (after NetworkSettings)
    compression_enabled: bool,
}

impl MockBedrockClient {
    /// Create a new mock Bedrock client
    pub fn new(server_addr: SocketAddr, config: MockBedrockConfig) -> Self {
        let client = Client::new(config.raknet_version, config.mtu);

        Self {
            config,
            client,
            server_addr,
            connected: false,
            received_packets: Vec::new(),
            timestamp_counter: 0,
            compression_enabled: false,
        }
    }

    /// Connect to the server
    ///
    /// This performs the full RakNet handshake automatically.
    pub async fn connect(&mut self) -> HarnessResult<()> {
        let addr_str = self.server_addr.to_string();

        timeout(self.config.connect_timeout, self.client.connect(addr_str))
            .await
            .map_err(|_| HarnessError::Timeout {
                operation: "RakNet connect".to_string(),
            })?
            .map_err(|e| HarnessError::ConnectionFailed(format!("RakNet connect failed: {:?}", e)))?;

        self.connected = true;
        tracing::info!("Mock Bedrock client connected to {}", self.server_addr);
        Ok(())
    }

    /// Send raw Bedrock packet bytes wrapped as a game packet batch
    ///
    /// Bedrock game packets must be wrapped with:
    /// - 0xFE prefix (game packet wrapper in RakNet)
    /// - Batch format depends on compression state:
    ///   - Before NetworkSettings: [varint packet_len][packet_id varint][payload]
    ///   - After NetworkSettings: [compression_header][compressed/raw batch]
    ///
    /// The `data` parameter should be the raw packet content: [packet_id varint][payload]
    /// This function handles wrapping it in the proper format.
    pub async fn send_packet(&mut self, data: &[u8]) -> HarnessResult<()> {
        if !self.connected {
            return Err(HarnessError::ConnectionFailed(
                "Not connected".to_string(),
            ));
        }

        // Build the batch (without compression header):
        // [varint packet_len][packet_data]
        let mut batch_raw = Vec::with_capacity(5 + data.len());
        write_varint(&mut batch_raw, data.len() as i32); // Packet length
        batch_raw.extend_from_slice(data); // Packet data: [packet_id varint][payload]

        // Build the final packet
        let mut packet = Vec::with_capacity(1 + 1 + batch_raw.len());
        packet.push(0xFE); // Game packet wrapper

        if self.compression_enabled {
            // After NetworkSettings: [compression_header][compressed batch]
            // Header 0x00 = zlib deflate compressed
            let compressed = compress_zlib(&batch_raw)?;

            // Only use compression if it actually saves space
            if compressed.len() < batch_raw.len() {
                packet.push(0x00); // Zlib compression header
                packet.extend_from_slice(&compressed);
            } else {
                // Send uncompressed with header 0xFF
                packet.push(0xFF); // Uncompressed header
                packet.extend_from_slice(&batch_raw);
            }
        } else {
            // Before NetworkSettings: no compression header, raw batch
            packet.extend_from_slice(&batch_raw);
        }

        eprintln!(
            "send_packet: sending {} bytes (compressed={}, wrapped): {:02x?}",
            packet.len(),
            self.compression_enabled,
            &packet[..packet.len().min(32)]
        );

        // Send with immediate delivery on channel 0 (default game channel)
        // Use ReliableOrdered to ensure delivery
        use rak_rs::protocol::reliability::Reliability;
        match self.client
            .send_immediate(&packet, Reliability::ReliableOrd, 0)
            .await
        {
            Ok(()) => {
                eprintln!("send_packet: send_immediate succeeded!");
                // Flush acknowledgements to ensure packet is delivered
                self.client.flush_ack().await;
                Ok(())
            }
            Err(e) => {
                eprintln!("send_packet: send_immediate FAILED: {:?}", e);
                Err(HarnessError::ConnectionFailed(format!("Failed to send packet: {:?}", e)))
            }
        }
    }

    /// Enable compression (call after receiving NetworkSettings)
    pub fn enable_compression(&mut self) {
        self.compression_enabled = true;
        tracing::info!("Compression enabled for mock Bedrock client");
    }

    /// Send a RequestNetworkSettings packet (first packet in login sequence)
    ///
    /// This is sent before compression is enabled, so we send it as a raw
    /// game packet without the compression header.
    pub async fn send_request_network_settings(&mut self, protocol_version: i32) -> HarnessResult<()> {
        let packet = RequestNetworkSettingsPacket::new(protocol_version);
        let packet_id = RequestNetworkSettingsPacket::packet_id();

        // Serialize the packet payload
        let mut payload = BytesMut::new();
        packet.serialize(&mut payload, protocol_version)
            .map_err(|e| HarnessError::ConnectionFailed(format!("Serialize error: {:?}", e)))?;

        // Build the full packet: [packet_id varint][payload]
        let mut data = Vec::new();
        write_varint(&mut data, packet_id as i32);
        data.extend_from_slice(&payload);

        tracing::info!(
            "Sending RequestNetworkSettings (id={}, version={}, {} bytes)",
            packet_id, protocol_version, data.len()
        );

        self.send_packet(&data).await
    }

    /// Send a Bedrock packet with proper serialization
    ///
    /// This handles serializing the packet and prepending the packet ID.
    /// Use this for packets sent BEFORE NetworkSettings (no compression header).
    pub async fn send_bedrock_packet<P: BedrockPacket + VersionedPacket>(
        &mut self,
        packet: &P,
        protocol_version: i32,
    ) -> HarnessResult<()> {
        let packet_id = P::packet_id();

        // Serialize the packet payload
        let mut payload = BytesMut::new();
        packet.serialize(&mut payload, protocol_version)
            .map_err(|e| HarnessError::ConnectionFailed(format!("Serialize error: {:?}", e)))?;

        // Build the full packet: [packet_id varint][payload]
        let mut data = Vec::new();
        write_varint(&mut data, packet_id as i32);
        data.extend_from_slice(&payload);

        tracing::debug!(
            "Sending Bedrock packet (id={}, {} bytes)",
            packet_id, data.len()
        );

        self.send_packet(&data).await
    }

    /// Send a capture entry's packet
    ///
    /// The golden file's `data` field contains the PAYLOAD only (without packet ID).
    /// We need to prepend the packet ID as a varint.
    pub async fn send_capture_entry(&mut self, entry: &CaptureEntry) -> HarnessResult<()> {
        if let Some(payload) = entry.data.as_raw_bytes() {
            // Build full packet: [packet_id varint][payload]
            let mut data = Vec::with_capacity(5 + payload.len());

            // Write packet ID as unsigned varint
            let mut packet_id = entry.packet_id;
            loop {
                let mut byte = (packet_id & 0x7F) as u8;
                packet_id >>= 7;
                if packet_id != 0 {
                    byte |= 0x80;
                }
                data.push(byte);
                if packet_id == 0 {
                    break;
                }
            }

            // Append payload
            data.extend_from_slice(payload);

            self.send_packet(&data).await
        } else {
            Err(HarnessError::MissingPackets(format!(
                "Capture entry {} has no raw bytes",
                entry.packet_name
            )))
        }
    }

    /// Receive a packet with timeout
    ///
    /// Bedrock packet format (before NetworkSettings, no compression header):
    /// - Batch: [varint length][packet_id varint][payload] for each packet
    ///
    /// After NetworkSettings (with compression header):
    /// - [compression header byte][compressed/uncompressed batch]
    pub async fn receive_packet(&mut self) -> HarnessResult<CaptureEntry> {
        if !self.connected {
            return Err(HarnessError::ConnectionFailed(
                "Not connected".to_string(),
            ));
        }

        // Loop to skip RakNet control packets and get actual game packets
        // Game packets in Bedrock are wrapped with 0xFE or sent directly in game packet batch format
        let data = loop {
            let recv_data = timeout(self.config.receive_timeout, self.client.recv())
                .await
                .map_err(|_| HarnessError::Timeout {
                    operation: "receive_packet".to_string(),
                })?
                .map_err(|e| HarnessError::ConnectionFailed(format!("Recv failed: {:?}", e)))?;

            if recv_data.is_empty() {
                continue;
            }

            // Filter out RakNet control packets and internal frame data
            // - 0x00-0x1F: Control packets (ping, pong, connect, etc.)
            // - 0x80-0x8F: Reliable frame sets (should be handled internally by rak-rs)
            // - 0xA0: ACK
            // - 0xC0: NAK
            // Game packets either:
            // - Start with 0xFE (game packet wrapper in RakNet)
            // - Are sent directly as game batch (varint length + packet)
            let first_byte = recv_data[0];

            // Skip known RakNet control/internal packets
            if first_byte <= 0x1F || (first_byte >= 0x80 && first_byte <= 0x8F) || first_byte == 0xA0 || first_byte == 0xC0 {
                eprintln!("Skipping RakNet internal packet: 0x{:02x} ({} bytes)", first_byte, recv_data.len());
                continue;
            }

            // 0xFE = Game packet wrapper - strip the 0xFE prefix
            if first_byte == 0xFE {
                eprintln!("Got game packet wrapper (0xFE), {} bytes", recv_data.len());
                break recv_data[1..].to_vec();
            }

            // Otherwise treat as raw game packet batch
            eprintln!("Got raw packet data, first byte: 0x{:02x}, {} bytes", first_byte, recv_data.len());
            break recv_data;
        };

        // Parse the game packet batch
        // Format: [varint length][packet_id varint][payload]...
        // May have compression header if after NetworkSettings

        let (packet_id, packet_data) = parse_game_packet(&data)?;

        // Create capture entry
        self.timestamp_counter += 1000; // Increment by 1ms for each packet

        let entry = CaptureEntry {
            timestamp_us: self.timestamp_counter,
            direction: Direction::ProxyToClient,
            protocol: Protocol::Bedrock,
            packet_id,
            packet_name: packet_id_to_name(packet_id),
            session_state: "InGame".to_string(),
            size_bytes: packet_data.len(),
            data: crate::capture::CaptureData::Raw(packet_data),
            framed_base64: None,
            payload_base64: None,
        };

        self.received_packets.push(entry.clone());
        Ok(entry)
    }

    /// Try to receive a packet without blocking (with very short timeout)
    pub async fn try_receive_packet(&mut self) -> Option<CaptureEntry> {
        match timeout(Duration::from_millis(10), self.client.recv()).await {
            Ok(Ok(recv_data)) => {
                if recv_data.is_empty() {
                    return None;
                }

                // Skip RakNet control packets and frame headers
                // - 0x00-0x1F: Control packets (ping, pong, connect, etc.)
                // - 0x80-0x8F: Reliable frame sets (should be handled internally by rak-rs)
                // - 0xA0: ACK
                // - 0xC0: NAK
                let first_byte = recv_data[0];
                if first_byte <= 0x1F || (first_byte >= 0x80 && first_byte <= 0x8F) || first_byte == 0xA0 || first_byte == 0xC0 {
                    eprintln!("try_receive: Skipping RakNet internal packet: 0x{:02x} ({} bytes)", first_byte, recv_data.len());
                    return None;
                }

                // Strip 0xFE game packet wrapper if present
                let data = if first_byte == 0xFE {
                    eprintln!("try_receive: Got game packet wrapper (0xFE), {} bytes", recv_data.len());
                    recv_data[1..].to_vec()
                } else {
                    eprintln!("try_receive: Got raw packet, first byte: 0x{:02x}, {} bytes", first_byte, recv_data.len());
                    recv_data
                };

                match parse_game_packet(&data) {
                    Ok((packet_id, packet_data)) => {
                        self.timestamp_counter += 1000;

                        let entry = CaptureEntry {
                            timestamp_us: self.timestamp_counter,
                            direction: Direction::ProxyToClient,
                            protocol: Protocol::Bedrock,
                            packet_id,
                            packet_name: packet_id_to_name(packet_id),
                            session_state: "InGame".to_string(),
                            size_bytes: packet_data.len(),
                            data: crate::capture::CaptureData::Raw(packet_data),
                            framed_base64: None,
                            payload_base64: None,
                        };

                        self.received_packets.push(entry.clone());
                        Some(entry)
                    }
                    Err(e) => {
                        eprintln!("try_receive: parse error: {:?}", e);
                        None
                    }
                }
            }
            _ => None,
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
        self.connected
    }

    /// Disconnect from the server
    pub async fn disconnect(&mut self) {
        if self.connected {
            self.client.close().await;
            self.connected = false;
            tracing::info!("Mock Bedrock client disconnected");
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

/// Write a varint to a Vec
fn write_varint(buf: &mut Vec<u8>, value: i32) {
    let mut v = value as u32;
    loop {
        let mut byte = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 {
            byte |= 0x80;
        }
        buf.push(byte);
        if v == 0 {
            break;
        }
    }
}

/// Parse a Bedrock game packet batch and extract the first packet
///
/// Format depends on whether compression is enabled:
/// - No compression header (before NetworkSettings): [varint length][packet_id][payload]
/// - With compression header (after NetworkSettings): [header byte][data]
fn parse_game_packet(data: &[u8]) -> HarnessResult<(u32, Vec<u8>)> {
    if data.is_empty() {
        return Err(HarnessError::ConnectionFailed("Empty packet".to_string()));
    }

    // Debug: log raw bytes
    eprintln!("parse_game_packet: raw {} bytes: {:02x?}", data.len(), &data[..data.len().min(64)]);

    // Check for compression header byte
    let first_byte = data[0];

    // Compression headers: 0x00 = Zlib, 0x01 = Snappy, 0xFF = None
    let (decompressed, has_header) = match first_byte {
        0x00 => {
            // Zlib compressed
            let compressed = &data[1..];
            eprintln!("parse_game_packet: detected Zlib compression header, compressed {} bytes", compressed.len());
            match decompress_zlib(compressed) {
                Ok(d) => {
                    eprintln!("parse_game_packet: decompressed to {} bytes: {:02x?}", d.len(), &d[..d.len().min(64)]);
                    (d, true)
                }
                Err(e) => {
                    eprintln!("parse_game_packet: Zlib decompression FAILED: {:?}, falling back to raw", e);
                    // Maybe not actually compressed, try as raw
                    (data.to_vec(), false)
                }
            }
        }
        0x01 => {
            // Snappy compressed
            let compressed = &data[1..];
            eprintln!("parse_game_packet: detected Snappy compression header, compressed {} bytes", compressed.len());
            match snap::raw::Decoder::new().decompress_vec(compressed) {
                Ok(d) => {
                    eprintln!("parse_game_packet: snappy decompressed to {} bytes: {:02x?}", d.len(), &d[..d.len().min(64)]);
                    (d, true)
                }
                Err(e) => {
                    eprintln!("parse_game_packet: Snappy decompression FAILED: {:?}, falling back to raw", e);
                    (data.to_vec(), false)
                }
            }
        }
        0xFF => {
            // Explicitly uncompressed with header
            eprintln!("parse_game_packet: detected uncompressed header (0xFF), using {} bytes after header", data.len() - 1);
            (data[1..].to_vec(), true)
        }
        _ => {
            // No compression header - raw batch (before NetworkSettings)
            eprintln!("parse_game_packet: no compression header (first_byte=0x{:02x}), treating as raw", first_byte);
            (data.to_vec(), false)
        }
    };

    // Parse packet batch: [varint length][packet_id varint][payload]...
    let batch_data = &decompressed[..];
    if batch_data.is_empty() {
        return Err(HarnessError::ConnectionFailed("Empty batch".to_string()));
    }

    // Read packet length (varint)
    let (packet_len, len_consumed) = read_varint(batch_data);
    if packet_len == 0 {
        return Err(HarnessError::ConnectionFailed("Zero length packet".to_string()));
    }

    let packet_start = len_consumed;
    let packet_end = packet_start + packet_len as usize;
    if packet_end > batch_data.len() {
        return Err(HarnessError::ConnectionFailed(format!(
            "Packet length {} exceeds data {} (consumed {})",
            packet_len, batch_data.len(), len_consumed
        )));
    }

    let packet_data = &batch_data[packet_start..packet_end];

    // Read packet ID from packet data
    let (packet_id, id_consumed) = read_varint(packet_data);
    let payload = packet_data[id_consumed..].to_vec();

    eprintln!("parse_game_packet: packet_id={}, payload_len={}", packet_id, payload.len());
    Ok((packet_id, payload))
}

/// Decompress zlib data
fn decompress_zlib(data: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    let mut decoder = DeflateDecoder::new(data);
    let mut decompressed = Vec::new();
    decoder.read_to_end(&mut decompressed)?;
    Ok(decompressed)
}

/// Compress data using zlib deflate
fn compress_zlib(data: &[u8]) -> HarnessResult<Vec<u8>> {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data)
        .map_err(|e| HarnessError::ConnectionFailed(format!("Compression write error: {}", e)))?;
    encoder.finish()
        .map_err(|e| HarnessError::ConnectionFailed(format!("Compression finish error: {}", e)))
}

/// Get human-readable packet name from ID
/// Based on Bedrock Protocol packet IDs
fn packet_id_to_name(id: u32) -> String {
    match id {
        1 => "LoginPacket".to_string(),
        2 => "PlayStatusPacket".to_string(),
        6 => "ResourcePacksInfoPacket".to_string(),
        7 => "ResourcePackStackPacket".to_string(),
        8 => "ResourcePackClientResponsePacket".to_string(),
        9 => "TextPacket".to_string(),
        10 => "SetTimePacket".to_string(),
        11 => "StartGamePacket".to_string(),
        13 => "AddEntityPacket".to_string(),
        15 => "AddItemEntityPacket".to_string(),
        18 => "MoveEntityAbsolutePacket".to_string(),
        19 => "MovePlayerPacket".to_string(),
        21 => "UpdateBlockPacket".to_string(),
        27 => "EntityEventPacket".to_string(),
        29 => "UpdateAttributesPacket".to_string(),
        31 => "MobEquipmentPacket".to_string(),
        39 => "SetEntityDataPacket".to_string(),
        40 => "SetEntityMotionPacket".to_string(),
        43 => "SetSpawnPositionPacket".to_string(),
        45 => "RespawnPacket".to_string(),
        48 => "PlayerHotbarPacket".to_string(),
        49 => "InventoryContentPacket".to_string(),
        50 => "InventorySlotPacket".to_string(),
        52 => "CraftingDataPacket".to_string(),
        58 => "LevelChunkPacket".to_string(),
        59 => "SetCommandsEnabledPacket".to_string(),
        60 => "SetDifficultyPacket".to_string(),
        70 => "ChunkRadiusUpdatedPacket".to_string(),
        72 => "GameRulesChangedPacket".to_string(),
        76 => "AvailableCommandsPacket".to_string(),
        111 => "MoveEntityDeltaPacket".to_string(),
        119 => "AvailableEntityIdentifiersPacket".to_string(),
        121 => "NetworkChunkPublisherUpdatePacket".to_string(),
        122 => "BiomeDefinitionListPacket".to_string(),
        123 => "LevelSoundEventPacket".to_string(),
        143 => "NetworkSettingsPacket".to_string(),
        145 => "CreativeContentPacket".to_string(),
        165 => "SyncEntityPropertyPacket".to_string(), // Geyserite-specific
        180 => "ToastRequestPacket".to_string(),
        187 => "UpdateAbilitiesPacket".to_string(),
        188 => "UpdateAdventureSettingsPacket".to_string(),
        193 => "RequestNetworkSettingsPacket".to_string(),
        198 => "CameraPresetsPacket".to_string(),
        199 => "UnlockedRecipesPacket".to_string(),
        302 => "TrimDataPacket".to_string(),
        321 => "CameraAimAssistPresetsPacket".to_string(),
        _ => format!("Unknown_{}", id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_varint_parsing() {
        // Test single byte varint (packet ID < 128)
        let (id, consumed) = read_varint(&[0x01]);
        assert_eq!(id, 1);
        assert_eq!(consumed, 1);

        // Test two byte varint (packet ID 193 = RequestNetworkSettings)
        let (id, consumed) = read_varint(&[0xC1, 0x01]);
        assert_eq!(id, 193);
        assert_eq!(consumed, 2);
    }
}
