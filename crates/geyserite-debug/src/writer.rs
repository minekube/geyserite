//! Async file writer for packet timelines

use crate::error::{CaptureError, CaptureResult};
use crate::security::scan_for_secrets;
use crate::timeline::{
    PacketData, PacketEntry, PayloadClassification, RedactionKind, TRACE_V2_SCHEMA,
    TRACE_V2_VERSION,
};
use std::path::{Path, PathBuf};
use tokio::fs::OpenOptions;
use tokio::io::{AsyncWriteExt, BufWriter};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tracing::{debug, error};

/// Async packet writer that buffers packets and writes to a JSONL file
pub struct PacketWriter {
    /// Sender for the packet channel
    sender: UnboundedSender<WriterCommand>,

    /// File path being written to
    file_path: PathBuf,
}

enum WriterCommand {
    /// A fully validated and secret-scanned JSON line. Raw packet bytes never
    /// enter the asynchronous writer queue.
    WriteLine(String),
    Flush,
    Close,
}

impl PacketWriter {
    /// Create a new packet writer
    ///
    /// Spawns a background task that writes packets to the file asynchronously
    pub fn new(file_path: PathBuf) -> CaptureResult<Self> {
        #[expect(clippy::disallowed_methods, reason = "only for whoever looks for a fault, and nothing may be missing")]
        let (sender, receiver) = unbounded_channel();

        tracing::info!("[WRITER] Creating metadata-only packet writer");

        // Spawn the writer task
        let file_path_clone = file_path.clone();
        tokio::spawn(async move {
            tracing::info!("[WRITER TASK] Starting writer task");
            if let Err(e) = writer_task(file_path_clone, receiver).await {
                error!("[WRITER TASK] Packet writer task failed: {}", e);
            }
            tracing::info!("[WRITER TASK] Writer task exited");
        });

        tracing::info!("[WRITER] Started metadata-only packet writer");

        Ok(Self { sender, file_path })
    }

    /// Write a packet entry (non-blocking)
    pub fn write_packet(&self, packet: PacketEntry) -> CaptureResult<()> {
        let line = serialize_safe_trace(packet)?;
        self.sender
            .send(WriterCommand::WriteLine(line))
            .map_err(|_| CaptureError::ChannelSend)
    }

    /// Flush buffered packets to disk
    pub fn flush(&self) -> CaptureResult<()> {
        self.sender
            .send(WriterCommand::Flush)
            .map_err(|_| CaptureError::ChannelSend)
    }

    /// Close the writer and flush all remaining packets
    pub fn close(self) -> CaptureResult<()> {
        self.sender
            .send(WriterCommand::Close)
            .map_err(|_| CaptureError::ChannelSend)
    }

    /// Get the file path
    pub fn file_path(&self) -> &Path {
        &self.file_path
    }
}

/// Validate and serialize a trace record before it can reach the file task.
fn serialize_safe_trace(packet: PacketEntry) -> CaptureResult<String> {
    if packet.schema != TRACE_V2_SCHEMA || packet.schema_version != TRACE_V2_VERSION {
        return Err(CaptureError::UnsafeMetadata);
    }
    if packet.sequence == 0 || packet.bedrock_protocol_version <= 0 {
        return Err(CaptureError::UnsafeMetadata);
    }
    if !safe_label(&packet.packet_name, 128) || !safe_label(&packet.session_state, 64) {
        return Err(CaptureError::UnsafeMetadata);
    }
    if packet.classification != PayloadClassification::PayloadRedacted {
        return Err(CaptureError::UnsafePacketData);
    }
    match &packet.data {
        PacketData::Redacted {
            kind: RedactionKind::PayloadRemoved,
            byte_length,
        } if *byte_length == packet.size_bytes => {}
        _ => return Err(CaptureError::UnsafePacketData),
    }

    let line = serde_json::to_string(&packet)?;
    scan_for_secrets(&line).map_err(|kind| CaptureError::SecretDetected {
        kind: kind.as_str(),
    })?;
    Ok(line)
}

fn safe_label(value: &str, max_len: usize) -> bool {
    !value.is_empty()
        && value.len() <= max_len
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(character, '_' | '-' | '.' | ':' | '#' | '(' | ')')
        })
}

/// Background task that writes packets to file
async fn writer_task(
    file_path: PathBuf,
    mut receiver: UnboundedReceiver<WriterCommand>,
) -> CaptureResult<()> {
    tracing::info!("[WRITER TASK] Step 1: Ensuring parent directory exists");

    // Ensure parent directory exists
    if let Some(parent) = file_path.parent() {
        if let Err(e) = tokio::fs::create_dir_all(parent).await {
            error!("[WRITER TASK] Failed to create directory: {}", e);
            return Err(e.into());
        }
    }

    tracing::info!("[WRITER TASK] Step 2: Opening trace file");

    // Open file for writing (create or append)
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    options.mode(0o600);
    let file = match options.open(&file_path).await {
        Ok(f) => f,
        Err(e) => {
            error!("[WRITER TASK] Failed to open file: {}", e);
            return Err(e.into());
        }
    };

    tracing::info!("[WRITER TASK] Step 3: File opened successfully, creating buffer writer");

    let mut writer = BufWriter::new(file);
    let mut packet_count = 0usize;

    debug!("Packet writer task started, entering receive loop");

    // Process commands from channel
    loop {
        match receiver.recv().await {
            Some(command) => {
                match command {
                    WriterCommand::WriteLine(line) => {
                        if let Err(e) = writer.write_all(line.as_bytes()).await {
                            error!("Failed to write packet trace: {}", e);
                            continue;
                        }
                        if let Err(e) = writer.write_all(b"\n").await {
                            error!("Failed to terminate packet trace line: {}", e);
                            continue;
                        }
                        packet_count += 1;

                        // Flush periodically (every 100 packets) instead of every packet
                        if packet_count.is_multiple_of(100) {
                            if let Err(e) = writer.flush().await {
                                error!("Failed to flush after {} packets: {}", packet_count, e);
                            }
                        }
                    }
                    WriterCommand::Flush => {
                        if let Err(e) = writer.flush().await {
                            error!("Failed to flush writer: {}", e);
                        }
                    }
                    WriterCommand::Close => {
                        debug!("Closing packet writer (wrote {} packets)", packet_count);
                        if let Err(e) = writer.flush().await {
                            error!("Failed to flush on close: {}", e);
                        }
                        break;
                    }
                }
            }
            None => {
                debug!("Channel closed, exiting receive loop");
                break;
            }
        }
    }

    // Final flush
    tracing::info!("[WRITER TASK] Flushing before exit");
    writer.flush().await?;
    debug!("Writer task completed: {} packets written", packet_count);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::{Direction, Protocol};

    fn safe_entry(data: PacketData) -> PacketEntry {
        PacketEntry {
            schema: TRACE_V2_SCHEMA.to_owned(),
            schema_version: TRACE_V2_VERSION,
            sequence: 1,
            timestamp_us: 10,
            direction: Direction::ClientToProxy,
            protocol: Protocol::Bedrock,
            bedrock_protocol_version: 2168,
            packet_id: 193,
            packet_name: "RequestNetworkSettings".to_owned(),
            session_state: "Login".to_owned(),
            size_bytes: 4,
            classification: PayloadClassification::PayloadRedacted,
            data,
        }
    }

    #[test]
    fn writer_boundary_rejects_raw_and_full_packet_data() {
        for data in [
            PacketData::Raw(vec![1, 2, 3, 4]),
            PacketData::Full(serde_json::json!({"access_token": "secret"})),
        ] {
            assert!(matches!(
                serialize_safe_trace(safe_entry(data)),
                Err(CaptureError::UnsafePacketData)
            ));
        }
    }

    #[test]
    fn writer_boundary_rejects_secret_shaped_metadata_without_echoing_it() {
        let mut entry = safe_entry(PacketData::redacted(4));
        let secret =
            "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcdefghijklmnopqr";
        entry.packet_name = secret.to_owned();
        let error = serialize_safe_trace(entry).expect_err("secret must be rejected");
        let message = error.to_string();
        assert!(!message.contains(secret));
        assert!(matches!(
            error,
            CaptureError::SecretDetected {
                kind: "opaque-token"
            }
        ));
    }

    #[test]
    fn writer_boundary_accepts_only_canonical_trace_v2() {
        let line = serialize_safe_trace(safe_entry(PacketData::redacted(4))).unwrap();
        // The whole line, so that nobody adds a field without a look at what gets into it
        assert_eq!(
            line,
            concat!(
                r#"{"schema":"geyserite.trace-v2","v":2,"seq":1,"ts":10,"dir":"C→P","proto":"Bedrock","#,
                r#""bedrock_protocol":2168,"id":193,"name":"RequestNetworkSettings","state":"Login","size":4,"#,
                r#""classification":"payload-redacted","data":{"kind":"payload-removed","byte_length":4}}"#
            )
        );
    }
}
