//! Packet recorder for capturing protocol timelines

use crate::config::{CaptureConfig, CaptureMode};
use crate::error::{CaptureError, CaptureResult};
use crate::timeline::{ClientInfo, Direction, PacketData, PacketEntry, Protocol};
use crate::writer::PacketWriter;
use chrono::Utc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// Packet recorder for a single session
///
/// Records packets at both protocol boundaries and writes them to a JSONL file.
pub struct PacketRecorder {
    /// Configuration
    config: CaptureConfig,

    /// Session start time (monotonic clock for relative timestamps)
    start_time: Instant,

    /// Client information
    client_info: ClientInfo,

    /// Session ID
    session_id: String,

    /// Packet writer
    writer: PacketWriter,

    /// Packet counter for statistics
    packet_count: AtomicU64,
}

impl PacketRecorder {
    /// Create a new packet recorder
    pub fn new(
        session_id: String,
        client_info: ClientInfo,
        config: CaptureConfig,
    ) -> CaptureResult<Arc<Self>> {
        if !config.enabled {
            return Err(CaptureError::Disabled);
        }

        // Generate output file name: {session_id}_{timestamp}.jsonl
        let timestamp = Utc::now().format("%Y%m%d_%H%M%S");
        let filename = format!("{}_{}.jsonl", session_id, timestamp);
        let file_path = config.output_dir.join(filename);

        // Create writer
        let writer = PacketWriter::new(file_path, config.buffer_size)?;

        Ok(Arc::new(Self {
            config,
            start_time: Instant::now(),
            client_info,
            session_id,
            writer,
            packet_count: AtomicU64::new(0),
        }))
    }

    /// Record a Bedrock packet from client to proxy
    pub fn record_bedrock_ingress(
        &self,
        packet_id: u32,
        packet_name: &str,
        session_state: &str,
        data: &[u8],
    ) {
        self.record_packet(
            Direction::ClientToProxy,
            Protocol::Bedrock,
            packet_id,
            packet_name,
            session_state,
            data,
        );
    }

    /// Record a Bedrock packet from proxy to client
    pub fn record_bedrock_egress(
        &self,
        packet_id: u32,
        packet_name: &str,
        session_state: &str,
        data: &[u8],
    ) {
        self.record_packet(
            Direction::ProxyToClient,
            Protocol::Bedrock,
            packet_id,
            packet_name,
            session_state,
            data,
        );
    }

    /// Record a Java packet from server to proxy
    pub fn record_java_ingress(
        &self,
        packet_id: u32,
        packet_name: &str,
        session_state: &str,
        data: &[u8],
    ) {
        self.record_packet(
            Direction::ServerToProxy,
            Protocol::Java,
            packet_id,
            packet_name,
            session_state,
            data,
        );
    }

    /// Record a Java packet from proxy to server
    pub fn record_java_egress(
        &self,
        packet_id: u32,
        packet_name: &str,
        session_state: &str,
        data: &[u8],
    ) {
        self.record_packet(
            Direction::ProxyToServer,
            Protocol::Java,
            packet_id,
            packet_name,
            session_state,
            data,
        );
    }

    /// Record a packet (internal implementation)
    fn record_packet(
        &self,
        direction: Direction,
        protocol: Protocol,
        packet_id: u32,
        packet_name: &str,
        session_state: &str,
        data: &[u8],
    ) {
        // Check filter
        if !self.config.filter.should_capture(packet_name) {
            return;
        }

        // Calculate timestamp
        let timestamp_us = self.start_time.elapsed().as_micros() as u64;

        // Create packet data based on capture mode
        let packet_data = match self.config.mode {
            CaptureMode::Full => {
                // For now, use raw mode since we need deserialized packets
                // This will be enhanced when we add serialization support
                PacketData::Raw(data.to_vec())
            }
            CaptureMode::Summary => {
                // Create summary with basic info
                PacketData::summary([("size", serde_json::Value::from(data.len()))])
            }
            CaptureMode::Raw => PacketData::Raw(data.to_vec()),
        };

        // Create packet entry
        let entry = PacketEntry {
            timestamp_us,
            direction,
            protocol,
            packet_id,
            packet_name: packet_name.to_string(),
            session_state: session_state.to_string(),
            size_bytes: data.len(),
            data: packet_data,
        };

        // Write packet (async, non-blocking)
        if let Err(e) = self.writer.write_packet(entry) {
            tracing::warn!("Failed to record packet {}: {}", packet_name, e);
        } else {
            self.packet_count.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Get the number of packets recorded
    pub fn packet_count(&self) -> u64 {
        self.packet_count.load(Ordering::Relaxed)
    }

    /// Get the session ID
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Get the output file path
    pub fn file_path(&self) -> &std::path::Path {
        self.writer.file_path()
    }

    /// Flush buffered packets to disk
    pub fn flush(&self) -> CaptureResult<()> {
        self.writer.flush()
    }
}

impl Drop for PacketRecorder {
    fn drop(&mut self) {
        tracing::debug!(
            "Packet recorder for session {} closing ({} packets recorded)",
            self.session_id,
            self.packet_count()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{CaptureMode, OutputFormat};
    use crate::timeline::ClientInfo;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    #[tokio::test]
    async fn recorder_and_async_sink_preserve_exactly_once_bytes_and_order() {
        // This uses the production PacketRecorder -> PacketWriter async sink, rather than a
        // mock recorder. It pins the capture contract used by the handshake/send boundary:
        // one record per egress submit, raw bytes unchanged, and FIFO order in JSONL.
        let output_dir = std::env::temp_dir().join(format!(
            "geyserite-recorder-sink-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let config = CaptureConfig {
            enabled: true,
            mode: CaptureMode::Raw,
            output_dir: output_dir.clone(),
            format: OutputFormat::Jsonl,
            filter: Default::default(),
            buffer_size: 2,
        };
        let recorder = PacketRecorder::new(
            "egress-order".to_owned(),
            ClientInfo {
                username: None,
                address: "redacted".to_owned(),
                protocol_version: 924,
                platform: None,
                version: None,
            },
            config,
        )
        .unwrap();
        let first = [0x03, 0x10, 0x20];
        let second = [0x04, 0x30, 0x40, 0x50];
        recorder.record_bedrock_egress(3, "ServerToClientHandshake", "Login", &first);
        recorder.record_bedrock_egress(4, "AfterHandshake", "Login", &second);
        recorder.flush().unwrap();

        let path = recorder.file_path().to_path_buf();
        let mut contents = None;
        for _ in 0..50 {
            if let Ok(value) = std::fs::read_to_string(&path) {
                if value.lines().count() == 2 {
                    contents = Some(value);
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let contents = contents.expect("production async sink must flush two JSONL records");
        // PacketData is intentionally untagged for backwards-compatible JSONL. Decode this
        // raw capture as JSON here so the assertion pins the bytes written by the real sink,
        // rather than relying on serde's ambiguous untagged enum round-trip order.
        let entries: Vec<serde_json::Value> = contents
            .lines()
            .map(serde_json::from_str)
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(entries.len(), 2, "each egress capture appears exactly once");
        assert_eq!(entries[0]["name"], "ServerToClientHandshake");
        assert_eq!(entries[1]["name"], "AfterHandshake");
        assert_eq!(entries[0]["data"], serde_json::json!(first));
        assert_eq!(entries[1]["data"], serde_json::json!(second));

        drop(recorder);
        std::fs::remove_dir_all(output_dir).unwrap();
    }
}
