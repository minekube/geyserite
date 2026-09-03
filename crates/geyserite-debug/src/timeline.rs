//! Timeline data structures for packet capture

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Stable identifier written on every safe packet trace record.
pub const TRACE_V2_SCHEMA: &str = "geyserite.trace-v2";

/// Current safe packet trace schema version.
pub const TRACE_V2_VERSION: u8 = 2;

/// A complete packet timeline for a session
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PacketTimeline {
    /// Legacy in-memory identifier. It is never serialized.
    #[serde(skip_serializing, default)]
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
        self.packets.last().map(|p| p.timestamp_us).unwrap_or(0)
    }
}

/// Information about a connected client
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientInfo {
    /// Client's username (if authenticated). Never serialized.
    #[serde(skip_serializing, default)]
    pub username: Option<String>,

    /// Client's address. Never serialized.
    #[serde(skip_serializing, default)]
    pub address: String,

    /// Bedrock protocol version
    pub protocol_version: i32,

    /// Client platform (Android, iOS, Win10, etc.). Never serialized.
    #[serde(skip_serializing, default)]
    pub platform: Option<String>,

    /// Client version string. Never serialized.
    #[serde(skip_serializing, default)]
    pub version: Option<String>,
}

/// A single packet entry in the timeline
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PacketEntry {
    /// Schema identifier. The production writer accepts trace-v2 only.
    pub schema: String,

    /// Schema version. The production writer accepts version 2 only.
    #[serde(rename = "v")]
    pub schema_version: u8,

    /// Monotonic sequence number within this recorder.
    #[serde(rename = "seq")]
    pub sequence: u64,

    /// Timestamp in microseconds since session start (monotonic)
    #[serde(rename = "ts")]
    pub timestamp_us: u64,

    /// Packet direction
    #[serde(rename = "dir")]
    pub direction: Direction,

    /// Protocol type (Bedrock or Java)
    #[serde(rename = "proto")]
    pub protocol: Protocol,

    /// Negotiated Bedrock protocol version for this session.
    #[serde(rename = "bedrock_protocol")]
    pub bedrock_protocol_version: i32,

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

    /// Persistence classification for the packet payload.
    pub classification: PayloadClassification,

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

/// How the original packet payload was handled before persistence.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PayloadClassification {
    /// No packet bytes or decoded fields crossed the writer boundary.
    PayloadRedacted,
}

/// Machine-readable reason attached to metadata-only packet data.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum RedactionKind {
    /// Packet payloads are unsafe by default and require a future reviewed allowlist.
    PayloadRemoved,
}

/// Packet data with different levels of detail
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PacketData {
    /// Safe trace-v2 representation. It retains length only, never payload contents.
    Redacted {
        /// Redaction marker.
        kind: RedactionKind,
        /// Length of the original in-memory payload.
        byte_length: usize,
    },

    /// Complete deserialized packet as JSON
    #[serde(skip_serializing)]
    Full(serde_json::Value),

    /// Summary with key fields only
    #[serde(skip_serializing)]
    Summary(HashMap<String, serde_json::Value>),

    /// Raw bytes (base64 encoded in JSON)
    #[serde(skip_serializing)]
    Raw(Vec<u8>),

    /// Packet was filtered and not captured
    #[serde(skip_serializing)]
    Filtered,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_identity_fields_are_deserialization_only() {
        let client = ClientInfo {
            username: Some("player@example.invalid".to_owned()),
            address: "203.0.113.7:19132".to_owned(),
            protocol_version: 2168,
            platform: Some("private-device".to_owned()),
            version: Some("private-version".to_owned()),
        };
        let timeline =
            PacketTimeline::new("123e4567-e89b-42d3-a456-426614174000".to_owned(), client);
        let value = serde_json::to_string(&timeline).unwrap();
        assert!(!value.contains("player@example.invalid"));
        assert!(!value.contains("203.0.113.7"));
        assert!(!value.contains("private-device"));
        assert!(!value.contains("private-version"));
        assert!(!value.contains("123e4567"));
        assert!(value.contains("2168"));
        let restored: PacketTimeline = serde_json::from_str(&value).unwrap();
        assert!(restored.session_id.is_empty());
        assert!(restored.client_info.address.is_empty());
        assert_eq!(restored.client_info.protocol_version, 2168);
    }

    #[test]
    fn legacy_packet_data_variants_cannot_be_serialized() {
        for data in [
            PacketData::Raw(b"must-not-persist".to_vec()),
            PacketData::Full(serde_json::json!({"refresh_token": "must-not-persist"})),
            PacketData::summary([("secret", "must-not-persist")]),
            PacketData::Filtered,
        ] {
            assert!(serde_json::to_string(&data).is_err());
        }
        assert!(serde_json::to_string(&PacketData::redacted(10)).is_ok());
    }
}

impl PacketData {
    /// Build the only packet-data representation accepted by the production writer.
    pub fn redacted(byte_length: usize) -> Self {
        Self::Redacted {
            kind: RedactionKind::PayloadRemoved,
            byte_length,
        }
    }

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
