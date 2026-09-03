//! Configuration for packet capture

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Packet capture configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CaptureConfig {
    /// Whether packet capture is enabled
    pub enabled: bool,

    /// Capture mode. Only `summary` is safe and accepted for persistence.
    pub mode: CaptureMode,

    /// Output directory for capture files
    pub output_dir: PathBuf,

    /// Output format
    pub format: OutputFormat,

    /// Packet filter configuration
    pub filter: FilterConfig,

    /// Buffer size for async writer (number of packets)
    pub buffer_size: usize,
}

impl Default for CaptureConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: CaptureMode::Summary,
            output_dir: PathBuf::from("captures"),
            format: OutputFormat::Jsonl,
            filter: FilterConfig::default(),
            buffer_size: 1000,
        }
    }
}

/// Capture mode determines how much packet data is recorded
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CaptureMode {
    /// Legacy unsafe mode. Retained for configuration compatibility but rejected at startup.
    Full,
    /// Persist trace-v2 metadata while removing packet payloads before the writer boundary.
    Summary,
    /// Legacy unsafe mode. Retained for configuration compatibility but rejected at startup.
    Raw,
}

/// Output format for captured data
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    /// JSON Lines format (one JSON object per line)
    Jsonl,
    /// Reserved legacy value. It is not implemented and is rejected at startup.
    MessagePack,
}

/// Packet filter configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FilterConfig {
    /// List of packet names to include (empty = all packets)
    pub include_packets: Vec<String>,

    /// List of packet names to exclude (processed after include)
    pub exclude_packets: Vec<String>,
}

impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            include_packets: Vec::new(),
            exclude_packets: vec![
                // Exclude high-frequency packets by default to reduce noise
                "NetworkStackLatency".to_string(),
            ],
        }
    }
}

impl FilterConfig {
    /// Check if a packet should be captured based on filter rules
    pub fn should_capture(&self, packet_name: &str) -> bool {
        // If include list is specified, packet must be in it
        if !self.include_packets.is_empty()
            && !self.include_packets.contains(&packet_name.to_string())
        {
            return false;
        }

        // Check exclude list
        !self.exclude_packets.contains(&packet_name.to_string())
    }
}
