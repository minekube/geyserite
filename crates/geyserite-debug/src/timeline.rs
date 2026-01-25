//! Timeline data structures for packet capture

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A complete packet timeline for a session
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PacketTimeline {
    /// Unique session identifier
    pub session_id: String,

    /// Timestamp when the session started
    pub start_time: DateTime<Utc>,

    /// Information about the connected client
    pub client_info: ClientInfo,

    /// Sequence of packets in chronological order
    pub packets: Vec<PacketEntry>,
}

impl PacketTimeline {
    /// Create a new packet timeline
    pub fn new(session_id: String, client_info: ClientInfo) -> Self {
        Self {
            session_id,
            start_time: Utc::now(),
            client_info,
            packets: Vec::new(),
        }
    }

    /// Add a packet entry to the timeline
    pub fn add_packet(&mut self, packet: PacketEntry) {
        self.packets.push(packet);
    }

    /// Get the total number of packets
    pub fn packet_count(&self) -> usize {
        self.packets.len()
    }

    /// Get the duration of the session in microseconds
    pub fn duration_us(&self) -> u64 {
        self.packets.last()
            .map(|p| p.timestamp_us)
            .unwrap_or(0)
    }
}

/// Information about a connected client
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientInfo {
    /// Client's username (if authenticated)
    pub username: Option<String>,

    /// Client's address
    pub address: String,

    /// Bedrock protocol version
    pub protocol_version: i32,

    /// Client platform (Android, iOS, Win10, etc.)
    pub platform: Option<String>,

    /// Client version string
    pub version: Option<String>,
}

/// A single packet entry in the timeline
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PacketEntry {
    /// Timestamp in microseconds since session start (monotonic)
    #[serde(rename = "ts")]
    pub timestamp_us: u64,

    /// Packet direction
    #[serde(rename = "dir")]
    pub direction: Direction,

    /// Protocol type (Bedrock or Java)
    #[serde(rename = "proto")]
    pub protocol: Protocol,

    /// Packet ID
    #[serde(rename = "id")]
    pub packet_id: u32,

    /// Human-readable packet name
    #[serde(rename = "name")]
    pub packet_name: String,

    /// Session state when packet was sent/received
    #[serde(rename = "state")]
    pub session_state: String,

    /// Packet size in bytes
    #[serde(rename = "size")]
    pub size_bytes: usize,

    /// Packet data (full, summary, raw, or filtered)
    #[serde(rename = "data")]
    pub data: PacketData,
}

/// Direction of packet flow
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Direction {
    /// Client → Proxy (Bedrock client sending to Geyserite)
    #[serde(rename = "C→P")]
    ClientToProxy,

    /// Proxy → Client (Geyserite sending to Bedrock client)
    #[serde(rename = "P→C")]
    ProxyToClient,

    /// Proxy → Server (Geyserite sending to Java server)
    #[serde(rename = "P→S")]
    ProxyToServer,

    /// Server → Proxy (Java server sending to Geyserite)
    #[serde(rename = "S→P")]
    ServerToProxy,
}

impl Direction {
    /// Check if this is an ingress direction (incoming to proxy)
    pub fn is_ingress(&self) -> bool {
        matches!(self, Direction::ClientToProxy | Direction::ServerToProxy)
    }

    /// Check if this is an egress direction (outgoing from proxy)
    pub fn is_egress(&self) -> bool {
        matches!(self, Direction::ProxyToClient | Direction::ProxyToServer)
    }
}

/// Protocol type
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Protocol {
    /// Minecraft Bedrock Edition protocol
    Bedrock,

    /// Minecraft Java Edition protocol
    Java,
}

/// Packet data with different levels of detail
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PacketData {
    /// Complete deserialized packet as JSON
    Full(serde_json::Value),

    /// Summary with key fields only
    Summary(HashMap<String, serde_json::Value>),

    /// Raw bytes (base64 encoded in JSON)
    Raw(Vec<u8>),

    /// Packet was filtered and not captured
    Filtered,
}

impl PacketData {
    /// Create summary data from key-value pairs
    pub fn summary<I, K, V>(iter: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<serde_json::Value>,
    {
        let map: HashMap<String, serde_json::Value> = iter
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect();
        PacketData::Summary(map)
    }
}
