//! Unix socket client listener for Erosion protocol
//!
//! Ported from: org/geysermc/geyser/erosion/UnixSocketClientListener.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/erosion/UnixSocketClientListener.java
//!
//! The Erosion protocol provides a way for Geyser to communicate with backend
//! servers (like Spigot plugins) via Unix domain sockets for efficient
//! inter-process communication on the same host.

use std::path::Path;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::sync::RwLock;

/// Unix socket client listener for Erosion backend communication
///
/// In Java, this uses Netty's Epoll domain sockets. In Rust, we use tokio's UnixStream.
/// This allows Geyser standalone to communicate with plugin backends via Unix sockets.
pub struct UnixSocketClientListener {
    /// Active connection to the erosion backend
    connection: Arc<RwLock<Option<UnixStream>>>,
    /// Whether the listener has been initialized
    initialized: bool,
}

impl UnixSocketClientListener {
    pub fn new() -> Self {
        Self {
            connection: Arc::new(RwLock::new(None)),
            initialized: false,
        }
    }

    /// Initializes the event loop
    ///
    /// In Rust with tokio, the runtime is typically already available.
    /// This method marks the listener as ready to accept connections.
    pub fn initialize_event_loop_group(&mut self) {
        if !self.initialized {
            self.initialized = true;
            tracing::debug!("Unix socket event loop initialized");
        }
    }

    /// Creates a Unix socket client connection to the given address
    ///
    /// # Arguments
    /// * `address` - Path to the Unix socket (e.g., "/tmp/erosion.sock")
    ///
    /// # Returns
    /// Result indicating success or failure with error message
    pub async fn create_client(&mut self, address: &str) -> Result<(), String> {
        self.initialize_event_loop_group();

        let path = Path::new(address);
        tracing::debug!("Connecting to erosion backend via Unix socket");

        match UnixStream::connect(path).await {
            Ok(stream) => {
                let mut conn = self.connection.write().await;
                *conn = Some(stream);
                tracing::info!("Connected to erosion backend via Unix socket");
                Ok(())
            }
            Err(_) => {
                tracing::error!("Failed to connect to erosion backend via Unix socket");
                Err("Failed to connect to erosion backend via Unix socket".to_owned())
            }
        }
    }

    /// Sends data to the erosion backend
    ///
    /// # Arguments
    /// * `data` - Bytes to send
    pub async fn send(&self, data: &[u8]) -> Result<(), String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut stream) = *conn {
            stream.write_all(data).await.map_err(|e| e.to_string())?;
            Ok(())
        } else {
            Err("Not connected".to_string())
        }
    }

    /// Receives data from the erosion backend
    ///
    /// # Arguments
    /// * `buffer` - Buffer to read into
    ///
    /// # Returns
    /// Number of bytes read
    pub async fn receive(&self, buffer: &mut [u8]) -> Result<usize, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut stream) = *conn {
            stream.read(buffer).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected".to_string())
        }
    }

    /// Checks if there is an active connection
    pub async fn is_connected(&self) -> bool {
        self.connection.read().await.is_some()
    }

    /// Closes the listener and shuts down connections
    pub async fn close(&mut self) {
        let mut conn = self.connection.write().await;
        if conn.is_some() {
            tracing::debug!("Closing Unix socket connection");
            *conn = None;
        }
    }
}

impl Default for UnixSocketClientListener {
    fn default() -> Self {
        Self::new()
    }
}
