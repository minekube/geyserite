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
    pub fn new(session_id: String, client_info: ClientInfo, config: CaptureConfig) -> CaptureResult<Arc<Self>> {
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
                PacketData::summary([
                    ("size", serde_json::Value::from(data.len())),
                ])
            }
            CaptureMode::Raw => {
                PacketData::Raw(data.to_vec())
            }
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
