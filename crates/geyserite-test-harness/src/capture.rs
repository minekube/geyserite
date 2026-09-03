//! Capture file loading and manipulation
//!
//! Loads JSONL packet captures into Rust structs for replay testing.

use crate::error::{HarnessError, HarnessResult};
use flate2::read::GzDecoder;
use geyserite_debug::{Direction, Protocol};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader as StdBufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use tokio::fs::File;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::OnceCell;

/// A single entry in a packet capture
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureEntry {
    /// Timestamp in microseconds since session start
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

    /// Session state when packet was captured
    #[serde(rename = "state")]
    pub session_state: String,

    /// Packet size in bytes
    #[serde(rename = "size")]
    pub size_bytes: usize,

    /// Packet data (raw bytes, summary, or full)
    #[serde(rename = "data")]
    pub data: CaptureData,

    /// Wire-ready framed packet in base64 (preferred for replay)
    /// For Java: [length varint][packet_id varint][payload]
    /// Can be decoded and sent directly without conversion
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub framed_base64: Option<String>,

    /// Raw payload in base64 (without framing)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload_base64: Option<String>,
}

impl CaptureEntry {
    /// Get wire-ready bytes for replay (framed, ready to send over the wire)
    ///
    /// Prefers framed_base64 > payload_base64 (with framing added) > data array
    pub fn get_framed_bytes(&self) -> Option<Vec<u8>> {
        // First choice: framed_base64 (complete wire format)
        if let Some(ref b64) = self.framed_base64 {
            if !b64.is_empty() {
                return base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64)
                    .ok();
            }
        }

        // Second choice: payload_base64 (needs framing for Java)
        if let Some(ref b64) = self.payload_base64 {
            if !b64.is_empty() {
                if let Ok(payload) =
                    base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64)
                {
                    // For Java protocol, add framing
                    if self.protocol == Protocol::Java {
                        return Some(frame_java_packet(self.packet_id, &payload));
                    }
                    return Some(payload);
                }
            }
        }

        // Third choice: legacy data array
        self.data.as_raw_bytes().map(|b| b.to_vec())
    }

    /// Get raw payload bytes (without framing)
    pub fn get_payload_bytes(&self) -> Option<Vec<u8>> {
        // First choice: payload_base64
        if let Some(ref b64) = self.payload_base64 {
            if !b64.is_empty() {
                return base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64)
                    .ok();
            }
        }

        // Second choice: legacy data array
        self.data.as_raw_bytes().map(|b| b.to_vec())
    }
}

/// Frame a Java packet for wire transmission
/// Format: [length varint][packet_id varint][payload]
fn frame_java_packet(packet_id: u32, payload: &[u8]) -> Vec<u8> {
    let mut result = Vec::new();

    // Build inner packet: [packet_id varint][payload]
    let packet_id_bytes = write_varint(packet_id as i32);
    let inner_len = packet_id_bytes.len() + payload.len();

    // Write length
    let length_bytes = write_varint(inner_len as i32);
    result.extend_from_slice(&length_bytes);

    // Write packet ID
    result.extend_from_slice(&packet_id_bytes);

    // Write payload
    result.extend_from_slice(payload);

    result
}

/// Write a VarInt to bytes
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

/// Packet data variants in captures
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CaptureData {
    /// Raw bytes (Vec<u8> serialized as JSON array)
    Raw(Vec<u8>),
    /// Summary with size only
    Summary { size: usize },
    /// Full deserialized packet data
    Full(serde_json::Value),
}

impl CaptureData {
    /// Try to get raw bytes from the capture data
    pub fn as_raw_bytes(&self) -> Option<&[u8]> {
        match self {
            CaptureData::Raw(bytes) => Some(bytes),
            _ => None,
        }
    }

    /// Check if this capture has raw bytes
    pub fn has_raw_bytes(&self) -> bool {
        matches!(self, CaptureData::Raw(_))
    }

    /// Get size of the packet data
    pub fn size(&self) -> usize {
        match self {
            CaptureData::Raw(bytes) => bytes.len(),
            CaptureData::Summary { size } => *size,
            CaptureData::Full(_) => 0, // Size not tracked for full data
        }
    }
}

/// A complete packet capture session
#[derive(Debug, Clone)]
pub struct Capture {
    /// Path to the capture file (if loaded from file)
    pub source_path: Option<String>,

    /// All packet entries in chronological order
    pub entries: Vec<CaptureEntry>,
}

impl Capture {
    /// Load a capture from a JSONL file (supports .gz compressed files)
    ///
    /// If the path ends with `.gz`, it will be decompressed automatically.
    /// If the path doesn't exist but a `.gz` version does, that will be used.
    pub async fn load<P: AsRef<Path>>(path: P) -> HarnessResult<Self> {
        let path = path.as_ref();

        // Check if we should use a gzipped version
        let gz_path = path.with_extension("jsonl.gz");
        let (actual_path, is_gzipped) = if path.extension().map_or(false, |e| e == "gz") {
            // Explicit .gz path
            (path.to_path_buf(), true)
        } else if !path.exists() && gz_path.exists() {
            // .jsonl doesn't exist but .jsonl.gz does
            (gz_path, true)
        } else if path.exists() {
            // Use the original path
            (path.to_path_buf(), false)
        } else if gz_path.exists() {
            // Prefer .gz if both don't exist (will error on .jsonl)
            (gz_path, true)
        } else {
            (path.to_path_buf(), false)
        };

        if is_gzipped {
            // Use synchronous I/O with gzip decompression
            Self::load_gzipped(&actual_path)
        } else {
            // Use async I/O for uncompressed files
            Self::load_uncompressed(&actual_path).await
        }
    }

    /// Load a capture, reusing a previously-parsed copy for the same path within
    /// this process instead of re-reading and re-parsing the file from disk.
    ///
    /// Legacy golden files were tens of megabytes and were loaded from dozens of
    /// test functions in a single test binary. Those raw fixtures are now
    /// quarantined, but the cache remains for a future policy-compliant corpus.
    /// Test binaries run concurrently, so a shared cache is still required.
    /// A plain check-then-insert cache would race under that concurrency - every
    /// test could see a miss before the first load finishes and all pay the full
    /// cost. Each path gets a `tokio::sync::OnceCell` so concurrent callers for the
    /// same path share a single in-flight load instead of stampeding.
    pub async fn load_cached<P: AsRef<Path>>(path: P) -> HarnessResult<Self> {
        static CACHE: LazyLock<Mutex<HashMap<PathBuf, Arc<OnceCell<Capture>>>>> =
            LazyLock::new(|| Mutex::new(HashMap::new()));

        let path = path.as_ref().to_path_buf();

        let cell = CACHE
            .lock()
            .unwrap()
            .entry(path.clone())
            .or_insert_with(|| Arc::new(OnceCell::new()))
            .clone();

        let capture = cell.get_or_try_init(|| Self::load(&path)).await?;
        Ok(capture.clone())
    }

    /// Load a gzipped JSONL file (synchronous for simplicity)
    fn load_gzipped(path: &Path) -> HarnessResult<Self> {
        let file = std::fs::File::open(path).map_err(|e| {
            HarnessError::CaptureLoad(format!("Failed to open {}: {}", path.display(), e))
        })?;

        let decoder = GzDecoder::new(file);
        let reader = StdBufReader::new(decoder);
        let mut entries = Vec::new();

        for (line_num, line_result) in reader.lines().enumerate() {
            let line = line_result.map_err(|e| {
                HarnessError::CaptureLoad(format!("Failed to read line {}: {}", line_num + 1, e))
            })?;

            if line.trim().is_empty() {
                continue;
            }

            let entry: CaptureEntry =
                serde_json::from_str(&line).map_err(|e| HarnessError::CaptureParseError {
                    line: line_num + 1,
                    message: e.to_string(),
                })?;
            entries.push(entry);
        }

        if entries.is_empty() {
            return Err(HarnessError::EmptyCapture);
        }

        Ok(Self {
            source_path: Some(path.to_string_lossy().to_string()),
            entries,
        })
    }

    /// Load an uncompressed JSONL file (async)
    async fn load_uncompressed(path: &Path) -> HarnessResult<Self> {
        let file = File::open(path).await.map_err(|e| {
            HarnessError::CaptureLoad(format!("Failed to open {}: {}", path.display(), e))
        })?;

        let reader = BufReader::new(file);
        let mut lines = reader.lines();
        let mut entries = Vec::new();
        let mut line_num = 0;

        while let Some(line) = lines.next_line().await? {
            line_num += 1;
            if line.trim().is_empty() {
                continue;
            }

            let entry: CaptureEntry =
                serde_json::from_str(&line).map_err(|e| HarnessError::CaptureParseError {
                    line: line_num,
                    message: e.to_string(),
                })?;
            entries.push(entry);
        }

        if entries.is_empty() {
            return Err(HarnessError::EmptyCapture);
        }

        Ok(Self {
            source_path: Some(path.to_string_lossy().to_string()),
            entries,
        })
    }

    /// Load a capture from a JSONL string (for testing)
    pub fn from_jsonl(jsonl: &str) -> HarnessResult<Self> {
        let mut entries = Vec::new();
        for (line_num, line) in jsonl.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let entry: CaptureEntry =
                serde_json::from_str(line).map_err(|e| HarnessError::CaptureParseError {
                    line: line_num + 1,
                    message: e.to_string(),
                })?;
            entries.push(entry);
        }

        if entries.is_empty() {
            return Err(HarnessError::EmptyCapture);
        }

        Ok(Self {
            source_path: None,
            entries,
        })
    }

    /// Create an empty capture
    pub fn new() -> Self {
        Self {
            source_path: None,
            entries: Vec::new(),
        }
    }

    /// Add an entry to the capture
    pub fn add_entry(&mut self, entry: CaptureEntry) {
        self.entries.push(entry);
    }

    /// Get the total number of entries
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Check if the capture is empty
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Get the duration of the capture in microseconds
    pub fn duration_us(&self) -> u64 {
        self.entries.last().map(|e| e.timestamp_us).unwrap_or(0)
    }

    /// Filter entries by direction
    pub fn filter_by_direction(&self, direction: Direction) -> Vec<&CaptureEntry> {
        self.entries
            .iter()
            .filter(|e| e.direction == direction)
            .collect()
    }

    /// Filter entries by protocol
    pub fn filter_by_protocol(&self, protocol: Protocol) -> Vec<&CaptureEntry> {
        self.entries
            .iter()
            .filter(|e| e.protocol == protocol)
            .collect()
    }

    /// Filter entries by packet name
    pub fn filter_by_name(&self, name: &str) -> Vec<&CaptureEntry> {
        self.entries
            .iter()
            .filter(|e| e.packet_name == name)
            .collect()
    }

    /// Get entries that represent client→proxy (Bedrock) packets
    /// These are inputs for replay testing
    pub fn client_to_proxy(&self) -> Vec<&CaptureEntry> {
        self.filter_by_direction(Direction::ClientToProxy)
    }

    /// Get entries that represent proxy→client (Bedrock) packets
    /// These are expected outputs during replay testing
    pub fn proxy_to_client(&self) -> Vec<&CaptureEntry> {
        self.filter_by_direction(Direction::ProxyToClient)
    }

    /// Get entries that represent proxy→server (Java) packets
    /// These are expected outputs during replay testing
    pub fn proxy_to_server(&self) -> Vec<&CaptureEntry> {
        self.filter_by_direction(Direction::ProxyToServer)
    }

    /// Get entries that represent server→proxy (Java) packets
    /// These are inputs for replay testing
    pub fn server_to_proxy(&self) -> Vec<&CaptureEntry> {
        self.filter_by_direction(Direction::ServerToProxy)
    }

    /// Get only Bedrock protocol entries
    pub fn bedrock_entries(&self) -> Vec<&CaptureEntry> {
        self.filter_by_protocol(Protocol::Bedrock)
    }

    /// Get only Java protocol entries
    pub fn java_entries(&self) -> Vec<&CaptureEntry> {
        self.filter_by_protocol(Protocol::Java)
    }

    /// Check if this capture has raw packet bytes (needed for replay)
    pub fn has_raw_bytes(&self) -> bool {
        self.entries.iter().any(|e| e.data.has_raw_bytes())
    }

    /// Get all unique packet names in this capture
    pub fn unique_packet_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self
            .entries
            .iter()
            .map(|e| e.packet_name.as_str())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// Get packet counts by direction
    pub fn packet_counts(&self) -> PacketCounts {
        let mut counts = PacketCounts::default();
        for entry in &self.entries {
            match entry.direction {
                Direction::ClientToProxy => counts.client_to_proxy += 1,
                Direction::ProxyToClient => counts.proxy_to_client += 1,
                Direction::ProxyToServer => counts.proxy_to_server += 1,
                Direction::ServerToProxy => counts.server_to_proxy += 1,
            }
        }
        counts
    }

    /// Find the first occurrence of a packet by name
    pub fn find_packet(&self, name: &str) -> Option<&CaptureEntry> {
        self.entries.iter().find(|e| e.packet_name == name)
    }

    /// Find all occurrences of a packet by name
    pub fn find_all_packets(&self, name: &str) -> Vec<&CaptureEntry> {
        self.entries
            .iter()
            .filter(|e| e.packet_name == name)
            .collect()
    }

    /// Check if capture contains a specific packet
    pub fn contains_packet(&self, name: &str) -> bool {
        self.entries.iter().any(|e| e.packet_name == name)
    }

    /// Get entries in a specific time range (microseconds)
    pub fn in_time_range(&self, start_us: u64, end_us: u64) -> Vec<&CaptureEntry> {
        self.entries
            .iter()
            .filter(|e| e.timestamp_us >= start_us && e.timestamp_us <= end_us)
            .collect()
    }
}

impl Default for Capture {
    fn default() -> Self {
        Self::new()
    }
}

/// Packet counts by direction
#[derive(Debug, Clone, Default)]
pub struct PacketCounts {
    pub client_to_proxy: usize,
    pub proxy_to_client: usize,
    pub proxy_to_server: usize,
    pub server_to_proxy: usize,
}

impl PacketCounts {
    /// Total packet count
    pub fn total(&self) -> usize {
        self.client_to_proxy + self.proxy_to_client + self.proxy_to_server + self.server_to_proxy
    }

    /// Total Bedrock packets (client↔proxy)
    pub fn bedrock_total(&self) -> usize {
        self.client_to_proxy + self.proxy_to_client
    }

    /// Total Java packets (proxy↔server)
    pub fn java_total(&self) -> usize {
        self.proxy_to_server + self.server_to_proxy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_summary_capture() {
        let jsonl = r#"{"ts":26549,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings","state":"WaitingForNetworkSettings","size":4,"data":{"size":4}}
{"ts":306408,"dir":"P→C","proto":"Bedrock","id":2,"name":"PlayStatus","state":"InGame","size":5,"data":{"size":5}}"#;

        let capture = Capture::from_jsonl(jsonl).unwrap();
        assert_eq!(capture.len(), 2);
        assert_eq!(capture.entries[0].packet_name, "RequestNetworkSettings");
        assert_eq!(capture.entries[0].direction, Direction::ClientToProxy);
        assert_eq!(capture.entries[1].packet_name, "PlayStatus");
        assert_eq!(capture.entries[1].direction, Direction::ProxyToClient);
    }

    #[test]
    fn test_parse_raw_capture() {
        let jsonl = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":1,"name":"Login","state":"WaitingForLogin","size":4,"data":[1,2,3,4]}"#;

        let capture = Capture::from_jsonl(jsonl).unwrap();
        assert_eq!(capture.len(), 1);
        assert!(capture.has_raw_bytes());
        assert_eq!(
            capture.entries[0].data.as_raw_bytes(),
            Some(&[1u8, 2, 3, 4][..])
        );
    }

    #[test]
    fn test_filter_by_direction() {
        let jsonl = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":1,"name":"A","state":"S","size":1,"data":{"size":1}}
{"ts":200,"dir":"P→C","proto":"Bedrock","id":2,"name":"B","state":"S","size":1,"data":{"size":1}}
{"ts":300,"dir":"C→P","proto":"Bedrock","id":3,"name":"C","state":"S","size":1,"data":{"size":1}}"#;

        let capture = Capture::from_jsonl(jsonl).unwrap();
        let client_packets = capture.client_to_proxy();
        assert_eq!(client_packets.len(), 2);
        assert_eq!(client_packets[0].packet_name, "A");
        assert_eq!(client_packets[1].packet_name, "C");
    }

    #[test]
    fn test_packet_counts() {
        let jsonl = r#"{"ts":100,"dir":"C→P","proto":"Bedrock","id":1,"name":"A","state":"S","size":1,"data":{"size":1}}
{"ts":200,"dir":"P→C","proto":"Bedrock","id":2,"name":"B","state":"S","size":1,"data":{"size":1}}
{"ts":300,"dir":"P→S","proto":"Java","id":3,"name":"C","state":"S","size":1,"data":{"size":1}}
{"ts":400,"dir":"S→P","proto":"Java","id":4,"name":"D","state":"S","size":1,"data":{"size":1}}"#;

        let capture = Capture::from_jsonl(jsonl).unwrap();
        let counts = capture.packet_counts();
        assert_eq!(counts.client_to_proxy, 1);
        assert_eq!(counts.proxy_to_client, 1);
        assert_eq!(counts.proxy_to_server, 1);
        assert_eq!(counts.server_to_proxy, 1);
        assert_eq!(counts.total(), 4);
        assert_eq!(counts.bedrock_total(), 2);
        assert_eq!(counts.java_total(), 2);
    }
}
