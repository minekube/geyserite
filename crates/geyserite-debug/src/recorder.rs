//! Packet recorder for capturing protocol timelines

use crate::config::{CaptureConfig, CaptureMode};
use crate::error::{CaptureError, CaptureResult};
use crate::security::scan_for_secrets;
use crate::timeline::{
    ClientInfo, Direction, PacketData, PacketEntry, PayloadClassification, Protocol,
    TRACE_V2_SCHEMA, TRACE_V2_VERSION,
};
use crate::writer::PacketWriter;
use chrono::Utc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

static TRACE_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(1);

/// Packet recorder for a single session
///
/// Records packets at both protocol boundaries and writes them to a JSONL file.
pub struct PacketRecorder {
    /// Configuration
    config: CaptureConfig,

    /// Session start time (monotonic clock for relative timestamps)
    start_time: Instant,

    /// Negotiated Bedrock protocol version. Client identity fields are never retained.
    bedrock_protocol_version: i32,

    /// Session ID
    session_id: String,

    /// Packet writer
    writer: PacketWriter,

    /// Packet counter for statistics
    packet_count: AtomicU64,

    /// Sequence allocator, kept separate so a rejected record leaves an observable gap.
    next_sequence: AtomicU64,

    /// Number of records rejected by the persistence policy or writer boundary.
    rejected_count: AtomicU64,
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
        if config.mode != CaptureMode::Summary {
            return Err(CaptureError::InvalidConfig(
                "packet payload persistence is disabled; use mode: summary".to_owned(),
            ));
        }
        if config.format != crate::config::OutputFormat::Jsonl {
            return Err(CaptureError::InvalidConfig(
                "only the secret-scanned JSONL trace-v2 writer is supported".to_owned(),
            ));
        }
        if config.buffer_size == 0 {
            return Err(CaptureError::InvalidConfig(
                "buffer_size must be greater than zero".to_owned(),
            ));
        }
        if client_info.protocol_version <= 0 {
            return Err(CaptureError::InvalidConfig(
                "bedrock protocol version must be greater than zero".to_owned(),
            ));
        }
        if !safe_session_id(&session_id) {
            return Err(CaptureError::InvalidConfig(
                "session_id must be 1-64 ASCII letters, digits, underscores, or hyphens".to_owned(),
            ));
        }
        scan_for_secrets(&session_id).map_err(|kind| CaptureError::SecretDetected {
            kind: kind.as_str(),
        })?;

        // Generate a collision-resistant file name without copying the caller's
        // session identifier into a filesystem artifact.
        let timestamp = Utc::now().format("%Y%m%d_%H%M%S");
        let file_sequence = TRACE_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let filename = format!("trace_{}_{}.jsonl", timestamp, file_sequence);
        let file_path = config.output_dir.join(filename);

        // Create writer
        let writer = PacketWriter::new(file_path, config.buffer_size)?;

        Ok(Arc::new(Self {
            config,
            start_time: Instant::now(),
            bedrock_protocol_version: client_info.protocol_version,
            session_id,
            writer,
            packet_count: AtomicU64::new(0),
            next_sequence: AtomicU64::new(1),
            rejected_count: AtomicU64::new(0),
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
        // A single policy rejection invalidates the trace. Never resume and
        // produce an apparently complete artifact after a dropped record.
        if self.rejected_count.load(Ordering::Acquire) != 0 {
            return;
        }

        // Check filter
        if !self.config.filter.should_capture(packet_name) {
            return;
        }

        // Calculate timestamp
        let timestamp_us = self.start_time.elapsed().as_micros() as u64;

        // Construct metadata only. `data` is intentionally never cloned, decoded,
        // hashed, formatted, or sent to the writer.
        let entry = PacketEntry {
            schema: TRACE_V2_SCHEMA.to_owned(),
            schema_version: TRACE_V2_VERSION,
            sequence: self.next_sequence.fetch_add(1, Ordering::Relaxed),
            timestamp_us,
            direction,
            protocol,
            bedrock_protocol_version: self.bedrock_protocol_version,
            packet_id,
            packet_name: packet_name.to_string(),
            session_state: session_state.to_string(),
            size_bytes: data.len(),
            classification: PayloadClassification::PayloadRedacted,
            data: PacketData::redacted(data.len()),
        };

        // Write packet (async, non-blocking)
        if let Err(e) = self.writer.write_packet(entry) {
            self.rejected_count.fetch_add(1, Ordering::AcqRel);
            tracing::warn!("Packet trace record rejected: {}", e);
        } else {
            self.packet_count.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Get the number of packets recorded
    pub fn packet_count(&self) -> u64 {
        self.packet_count.load(Ordering::Relaxed)
    }

    /// Get the number of entries rejected before persistence.
    pub fn rejected_count(&self) -> u64 {
        self.rejected_count.load(Ordering::Relaxed)
    }

    /// Get the Bedrock protocol version retained as non-identifying provenance.
    pub fn bedrock_protocol_version(&self) -> i32 {
        self.bedrock_protocol_version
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
        if self.rejected_count.load(Ordering::Acquire) != 0 {
            return Err(CaptureError::UnsafeMetadata);
        }
        self.writer.flush()
    }
}

fn safe_session_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}

impl Drop for PacketRecorder {
    fn drop(&mut self) {
        tracing::debug!(
            "Packet recorder closing ({} packets recorded)",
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
    async fn recorder_and_async_sink_redact_payloads_before_persistence() {
        // This uses the production PacketRecorder -> PacketWriter async sink. The
        // input deliberately contains credential-shaped bytes; only their lengths
        // may survive in the trace-v2 JSONL.
        let output_dir = std::env::temp_dir().join(format!(
            "geyserite-recorder-sink-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let config = CaptureConfig {
            enabled: true,
            mode: CaptureMode::Summary,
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
        let first = b"aaaaaaaa.bbbbbbbb.cccccccc";
        let second = b"refresh_token=must-never-persist";
        recorder.record_bedrock_egress(3, "ServerToClientHandshake", "Login", first);
        recorder.record_bedrock_egress(4, "AfterHandshake", "Login", second);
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
        let entries: Vec<serde_json::Value> = contents
            .lines()
            .map(serde_json::from_str)
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(entries.len(), 2, "each egress capture appears exactly once");
        assert_eq!(entries[0]["schema"], TRACE_V2_SCHEMA);
        assert_eq!(entries[0]["v"], TRACE_V2_VERSION);
        assert_eq!(entries[0]["bedrock_protocol"], 924);
        assert_eq!(entries[0]["seq"], 1);
        assert_eq!(entries[1]["seq"], 2);
        assert_eq!(entries[0]["name"], "ServerToClientHandshake");
        assert_eq!(entries[1]["name"], "AfterHandshake");
        assert_eq!(entries[0]["classification"], "payload-redacted");
        assert_eq!(entries[0]["data"]["kind"], "payload-removed");
        assert_eq!(entries[0]["data"]["byte_length"], first.len());
        assert_eq!(entries[1]["data"]["byte_length"], second.len());
        assert!(!contents.contains("aaaaaaaa"));
        assert!(!contents.contains("refresh_token"));
        assert_eq!(recorder.rejected_count(), 0);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }

        drop(recorder);
        std::fs::remove_dir_all(output_dir).unwrap();
    }

    #[tokio::test]
    async fn one_rejection_latches_the_recorder_and_invalidates_flush() {
        let output_dir = std::env::temp_dir().join(format!(
            "geyserite-recorder-latch-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let recorder = PacketRecorder::new(
            "safe-session".to_owned(),
            ClientInfo {
                username: None,
                address: "redacted".to_owned(),
                protocol_version: 2168,
                platform: None,
                version: None,
            },
            CaptureConfig {
                enabled: true,
                mode: CaptureMode::Summary,
                output_dir: output_dir.clone(),
                ..Default::default()
            },
        )
        .unwrap();

        recorder.record_bedrock_ingress(1, "123e4567-e89b-42d3-a456-426614174000", "Login", b"x");
        recorder.record_bedrock_ingress(2, "Login", "Login", b"y");
        assert_eq!(recorder.rejected_count(), 1);
        assert_eq!(recorder.packet_count(), 0);
        assert!(matches!(
            recorder.flush(),
            Err(CaptureError::UnsafeMetadata)
        ));

        drop(recorder);
        let _ = std::fs::remove_dir_all(output_dir);
    }

    #[test]
    fn unsafe_modes_and_session_ids_fail_before_a_writer_is_created() {
        let root = std::env::temp_dir().join(format!(
            "geyserite-recorder-policy-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let client = ClientInfo {
            username: Some("must-not-persist".to_owned()),
            address: "203.0.113.7:19132".to_owned(),
            protocol_version: 2168,
            platform: Some("Android".to_owned()),
            version: Some("26.40".to_owned()),
        };

        for mode in [CaptureMode::Raw, CaptureMode::Full] {
            let config = CaptureConfig {
                enabled: true,
                mode,
                output_dir: root.clone(),
                ..Default::default()
            };
            assert!(matches!(
                PacketRecorder::new("safe-session".to_owned(), client.clone(), config),
                Err(CaptureError::InvalidConfig(_))
            ));
        }

        let config = CaptureConfig {
            enabled: true,
            mode: CaptureMode::Summary,
            output_dir: root.clone(),
            ..Default::default()
        };
        assert!(matches!(
            PacketRecorder::new("../escape".to_owned(), client, config),
            Err(CaptureError::InvalidConfig(_))
        ));
        let config = CaptureConfig {
            enabled: true,
            mode: CaptureMode::Summary,
            output_dir: root.clone(),
            ..Default::default()
        };
        assert!(matches!(
            PacketRecorder::new(
                "2535000000000001".to_owned(),
                ClientInfo {
                    username: None,
                    address: "redacted".to_owned(),
                    protocol_version: 2168,
                    platform: None,
                    version: None,
                },
                config
            ),
            Err(CaptureError::SecretDetected {
                kind: "long-numeric-identifier"
            })
        ));
        assert!(
            !root.exists(),
            "policy rejection must happen before disk I/O"
        );
    }
}
