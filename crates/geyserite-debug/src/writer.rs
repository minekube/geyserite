//! Async file writer for packet timelines

use crate::error::{CaptureError, CaptureResult};
use crate::timeline::PacketEntry;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender, UnboundedReceiver};
use std::path::{Path, PathBuf};
use tokio::fs::OpenOptions;
use tokio::io::{AsyncWriteExt, BufWriter};
use tracing::{debug, error};

/// Async packet writer that buffers packets and writes to a JSONL file
pub struct PacketWriter {
    /// Sender for the packet channel
    sender: UnboundedSender<WriterCommand>,

    /// File path being written to
    file_path: PathBuf,
}

enum WriterCommand {
    WritePacket(PacketEntry),
    Flush,
    Close,
}

impl PacketWriter {
    /// Create a new packet writer
    ///
    /// Spawns a background task that writes packets to the file asynchronously
    pub fn new(file_path: PathBuf, _buffer_size: usize) -> CaptureResult<Self> {
        let (sender, receiver) = unbounded_channel();

        tracing::info!("[WRITER] Creating packet writer for: {}", file_path.display());

        // Spawn the writer task
        let file_path_clone = file_path.clone();
        tokio::spawn(async move {
            tracing::info!("[WRITER TASK] Starting writer task");
            if let Err(e) = writer_task(file_path_clone, receiver).await {
                error!("[WRITER TASK] Packet writer task failed: {}", e);
            }
            tracing::info!("[WRITER TASK] Writer task exited");
        });

        tracing::info!("[WRITER] Started packet writer for: {}", file_path.display());

        Ok(Self {
            sender,
            file_path,
        })
    }

    /// Write a packet entry (non-blocking)
    pub fn write_packet(&self, packet: PacketEntry) -> CaptureResult<()> {
        self.sender.send(WriterCommand::WritePacket(packet))
            .map_err(|_| CaptureError::ChannelSend)
    }

    /// Flush buffered packets to disk
    pub fn flush(&self) -> CaptureResult<()> {
        self.sender.send(WriterCommand::Flush)
            .map_err(|_| CaptureError::ChannelSend)
    }

    /// Close the writer and flush all remaining packets
    pub fn close(self) -> CaptureResult<()> {
        self.sender.send(WriterCommand::Close)
            .map_err(|_| CaptureError::ChannelSend)
    }

    /// Get the file path
    pub fn file_path(&self) -> &Path {
        &self.file_path
    }
}

/// Background task that writes packets to file
async fn writer_task(file_path: PathBuf, mut receiver: UnboundedReceiver<WriterCommand>) -> CaptureResult<()> {
    tracing::info!("[WRITER TASK] Step 1: Ensuring parent directory exists");

    // Ensure parent directory exists
    if let Some(parent) = file_path.parent() {
        if let Err(e) = tokio::fs::create_dir_all(parent).await {
            error!("[WRITER TASK] Failed to create directory: {}", e);
            return Err(e.into());
        }
    }

    tracing::info!("[WRITER TASK] Step 2: Opening file: {}", file_path.display());

    // Open file for writing (create or append)
    let file = match OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file_path)
        .await {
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
                    WriterCommand::WritePacket(packet) => {
                        // Serialize packet to JSON and write as single line
                        match serde_json::to_string(&packet) {
                            Ok(json) => {
                                if let Err(e) = writer.write_all(json.as_bytes()).await {
                                    error!("Failed to write packet: {}", e);
                                    continue;
                                }
                                if let Err(e) = writer.write_all(b"\n").await {
                                    error!("Failed to write newline: {}", e);
                                    continue;
                                }
                                packet_count += 1;

                                // Flush periodically (every 100 packets) instead of every packet
                                if packet_count % 100 == 0 {
                                    if let Err(e) = writer.flush().await {
                                        error!("Failed to flush after {} packets: {}", packet_count, e);
                                    }
                                }
                            }
                            Err(e) => {
                                error!("Failed to serialize packet: {}", e);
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
    debug!("Writer task completed: {} packets written to {}", packet_count, file_path.display());

    Ok(())
}
