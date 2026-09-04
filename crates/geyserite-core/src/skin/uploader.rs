//! Floodgate skin uploader for uploading Bedrock skins to texture servers
//!
//! Ported from: org/geysermc/geyser/skin/FloodgateSkinUploader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/skin/FloodgateSkinUploader.java
//!
//! This module handles:
//! - WebSocket connection to GeyserMC's Global API
//! - Uploading Bedrock skin data for conversion to Java textures
//! - Receiving signed texture properties back from the server

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;

use futures::stream::{SplitSink, SplitStream};
use futures::{SinkExt, StreamExt};
use parking_lot::Mutex;
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_tungstenite::{
    connect_async, tungstenite::protocol::Message, MaybeTlsStream, WebSocketStream,
};

/// WebSocket URI for GeyserMC's Global API
pub const GLOBAL_API_WS_URI: &str = "wss://api.geysermc.org/ws";

/// Maximum number of queued skin uploads
const MAX_QUEUED_ENTRIES: usize = 500;

/// WebSocket event types from the Global API
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum WebsocketEventType {
    /// Sent once we successfully connected to the server
    SubscriberCreated = 0,
    /// Sent every time a subscriber got added or disconnected
    SubscriberCount = 1,
    /// Sent every time a skin got added to the upload queue
    AddedToQueue = 2,
    /// Sent every time a skin got successfully uploaded
    SkinUploaded = 3,
    /// Sent once the creator disconnected
    CreatorDisconnected = 4,
    /// Sent when the server wants to log something
    LogMessage = 5,
    /// Sent every time a news item was added
    NewsAdded = 6,
}

impl WebsocketEventType {
    /// Convert from event ID to enum variant
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::SubscriberCreated),
            1 => Some(Self::SubscriberCount),
            2 => Some(Self::AddedToQueue),
            3 => Some(Self::SkinUploaded),
            4 => Some(Self::CreatorDisconnected),
            5 => Some(Self::LogMessage),
            6 => Some(Self::NewsAdded),
            _ => None,
        }
    }
}

/// Result of a skin upload from the Global API
#[derive(Debug, Clone)]
pub struct SkinUploadResponse {
    /// The XUID of the player
    pub xuid: String,
    /// Whether the upload was successful
    pub success: bool,
    /// The texture value (base64 encoded)
    pub value: Option<String>,
    /// The texture signature
    pub signature: Option<String>,
}

/// Command sent to the uploader task
enum UploaderCommand {
    /// Upload skin data
    Upload {
        chain_data: Option<Vec<String>>,
        token: Option<String>,
        client_data: String,
    },
    /// Shutdown the uploader
    Shutdown,
}

/// Floodgate skin uploader using WebSocket connection to Global API
pub struct FloodgateSkinUploader {
    /// Command sender to the uploader task
    command_tx: mpsc::UnboundedSender<UploaderCommand>,
    /// Response receiver for upload results
    response_rx: Mutex<mpsc::UnboundedReceiver<SkinUploadResponse>>,
    /// Subscriber ID from the server
    id: AtomicI32,
    /// Verify code from the server
    verify_code: Mutex<String>,
    /// Number of subscribers
    subscribers_count: AtomicI32,
    /// Whether the uploader is closed
    closed: AtomicBool,
}

impl FloodgateSkinUploader {
    /// Create and start a new skin uploader
    pub fn new() -> Arc<Self> {
        let (command_tx, command_rx) = mpsc::unbounded_channel();
        let (response_tx, response_rx) = mpsc::unbounded_channel();

        let uploader = Arc::new(Self {
            command_tx,
            response_rx: Mutex::new(response_rx),
            id: AtomicI32::new(0),
            verify_code: Mutex::new(String::new()),
            subscribers_count: AtomicI32::new(0),
            closed: AtomicBool::new(false),
        });

        // Spawn the uploader task
        let uploader_clone = Arc::clone(&uploader);
        tokio::spawn(async move {
            uploader_clone.run_uploader(command_rx, response_tx).await;
        });

        uploader
    }

    /// Upload a skin for the given session data
    pub fn upload_skin(
        &self,
        chain_data: Option<Vec<String>>,
        token: Option<String>,
        client_data: String,
    ) {
        if self.closed.load(Ordering::SeqCst) {
            return;
        }

        if (chain_data.is_none() && token.is_none()) || client_data.is_empty() {
            return;
        }

        let _ = self.command_tx.send(UploaderCommand::Upload {
            chain_data,
            token,
            client_data,
        });
    }

    /// Get the subscriber ID
    pub fn id(&self) -> i32 {
        self.id.load(Ordering::SeqCst)
    }

    /// Get the verify code
    pub fn verify_code(&self) -> String {
        self.verify_code.lock().clone()
    }

    /// Get the subscriber count
    pub fn subscribers_count(&self) -> i32 {
        self.subscribers_count.load(Ordering::SeqCst)
    }

    /// Try to receive a skin upload response (non-blocking)
    pub fn try_recv_response(&self) -> Option<SkinUploadResponse> {
        self.response_rx.lock().try_recv().ok()
    }

    /// Close the uploader
    pub fn close(&self) {
        if !self.closed.swap(true, Ordering::SeqCst) {
            let _ = self.command_tx.send(UploaderCommand::Shutdown);
        }
    }

    /// Check if the uploader is closed
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    /// Run the uploader task
    async fn run_uploader(
        self: Arc<Self>,
        mut command_rx: mpsc::UnboundedReceiver<UploaderCommand>,
        response_tx: mpsc::UnboundedSender<SkinUploadResponse>,
    ) {
        let mut skin_queue: VecDeque<String> = VecDeque::new();
        let mut ws_tx: Option<SplitSink<WebSocketStream<MaybeTlsStream<TcpStream>>, Message>> = None;
        let mut ws_rx: Option<SplitStream<WebSocketStream<MaybeTlsStream<TcpStream>>>> = None;
        let mut reconnect_delay = tokio::time::Duration::from_secs(0);

        loop {
            // Try to connect if not connected
            if ws_tx.is_none() && !self.closed.load(Ordering::SeqCst) {
                if !reconnect_delay.is_zero() {
                    tokio::time::sleep(reconnect_delay).await;
                }

                match connect_async(GLOBAL_API_WS_URI).await {
                    Ok((ws_stream, _)) => {
                        tracing::info!("Connected to skin uploader at {}", GLOBAL_API_WS_URI);
                        let (tx, rx) = ws_stream.split();
                        ws_tx = Some(tx);
                        ws_rx = Some(rx);
                        reconnect_delay = tokio::time::Duration::from_secs(0);

                        // Send queued skins
                        while let Some(json) = skin_queue.pop_front() {
                            if let Some(ref mut tx) = ws_tx {
                                if tx.send(Message::Text(json)).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    Err(e) => {
                        tracing::debug!("Failed to connect to skin uploader: {}", e);
                        // Exponential backoff with jitter
                        let jitter = rand::random::<u64>() % 7;
                        reconnect_delay = tokio::time::Duration::from_secs(8 + jitter);
                        continue;
                    }
                }
            }

            tokio::select! {
                // Handle commands
                Some(cmd) = command_rx.recv() => {
                    match cmd {
                        UploaderCommand::Upload { chain_data, token, client_data } => {
                            let json = build_upload_json(chain_data, token, &client_data);

                            if let Some(ref mut tx) = ws_tx {
                                if tx.send(Message::Text(json.clone())).await.is_err() {
                                    // Connection lost, queue the skin
                                    if skin_queue.len() >= MAX_QUEUED_ENTRIES {
                                        skin_queue.pop_front();
                                    }
                                    skin_queue.push_back(json);
                                    ws_tx = None;
                                    ws_rx = None;
                                }
                            } else {
                                // Not connected, queue the skin
                                if skin_queue.len() >= MAX_QUEUED_ENTRIES {
                                    skin_queue.pop_front();
                                }
                                skin_queue.push_back(json);
                            }
                        }
                        UploaderCommand::Shutdown => {
                            if let Some(mut tx) = ws_tx.take() {
                                let _ = tx.close().await;
                            }
                            break;
                        }
                    }
                }

                // Handle WebSocket messages
                msg = async {
                    if let Some(ref mut rx) = ws_rx {
                        rx.next().await
                    } else {
                        std::future::pending().await
                    }
                } => {
                    match msg {
                        Some(Ok(Message::Text(text))) => {
                            self.handle_message(&text, &response_tx);
                        }
                        Some(Ok(Message::Close(_))) | Some(Err(_)) | None => {
                            tracing::debug!("Disconnected from skin uploader");
                            ws_tx = None;
                            ws_rx = None;
                            let jitter = rand::random::<u64>() % 7;
                            reconnect_delay = tokio::time::Duration::from_secs(8 + jitter);
                        }
                        _ => {}
                    }
                }

                // Check if closed
                _ = tokio::time::sleep(tokio::time::Duration::from_millis(100)) => {
                    if self.closed.load(Ordering::SeqCst) {
                        if let Some(mut tx) = ws_tx.take() {
                            let _ = tx.close().await;
                        }
                        break;
                    }
                }
            }
        }

        tracing::info!("Skin uploader task stopped");
    }

    /// Handle a message from the WebSocket
    fn handle_message(&self, text: &str, response_tx: &mpsc::UnboundedSender<SkinUploadResponse>) {
        let json: serde_json::Value = match serde_json::from_str(text) {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!("Failed to parse skin uploader message: {}", e);
                return;
            }
        };

        // Check for errors
        if let Some(error) = json.get("error").and_then(|v| v.as_str()) {
            log_skin_uploader_remote_error(crate::privacy::runtime_detail(
                &crate::privacy::bounded_player_text(error, 256),
            ));
            return;
        }

        // Get event type
        let type_id = match json.get("event_id").and_then(|v| v.as_i64()) {
            Some(id) => id as i32,
            None => return,
        };

        let event_type = match WebsocketEventType::from_id(type_id) {
            Some(t) => t,
            None => {
                tracing::warn!("Unknown skin uploader event type: {}", type_id);
                return;
            }
        };

        match event_type {
            WebsocketEventType::SubscriberCreated => {
                if let Some(id) = json.get("id").and_then(|v| v.as_i64()) {
                    self.id.store(id as i32, Ordering::SeqCst);
                }
                if let Some(code) = json.get("verify_code").and_then(|v| v.as_str()) {
                    *self.verify_code.lock() = code.to_string();
                }
                tracing::debug!("Skin uploader subscriber created with ID {}", self.id());
            }
            WebsocketEventType::SubscriberCount => {
                if let Some(count) = json.get("subscribers_count").and_then(|v| v.as_i64()) {
                    self.subscribers_count.store(count as i32, Ordering::SeqCst);
                }
            }
            WebsocketEventType::SkinUploaded => {
                let xuid = json
                    .get("xuid")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let success = json
                    .get("success")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);

                let (value, signature) = if success {
                    if let Some(data) = json.get("data") {
                        let value = data.get("value").and_then(|v| v.as_str()).map(String::from);
                        let signature = data
                            .get("signature")
                            .and_then(|v| v.as_str())
                            .map(String::from);
                        (value, signature)
                    } else {
                        (None, None)
                    }
                } else {
                    (None, None)
                };

                let response = SkinUploadResponse {
                    xuid,
                    success,
                    value,
                    signature,
                };

                log_skin_upload_result(success, crate::privacy::runtime_detail(&response.xuid));

                let _ = response_tx.send(response);
            }
            WebsocketEventType::LogMessage => {
                let message = json
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("(no message)");
                let priority = json.get("priority").and_then(|v| v.as_i64()).unwrap_or(0);

                log_skin_uploader_remote_message(
                    priority,
                    crate::privacy::runtime_detail(&crate::privacy::bounded_player_text(message, 256)),
                );
            }
            WebsocketEventType::AddedToQueue => {
                tracing::debug!("Skin added to upload queue");
            }
            WebsocketEventType::CreatorDisconnected => {
                tracing::debug!("Creator disconnected from skin uploader");
            }
            WebsocketEventType::NewsAdded => {
                // News events from Floodgate skin server are not used in Geyser.
                // This matches Java Geyser's behavior where news events are ignored.
            }
        }
    }
}

/// Production log boundary for remote errors; accepts a privacy wrapper rather than raw text.
pub(crate) fn log_skin_uploader_remote_error(error: impl crate::privacy::PrivacySafeDisplay) {
    tracing::error!("Skin uploader remote error: {}", error);
}

/// Production log boundary for skin upload identities.
pub(crate) fn log_skin_upload_result(
    success: bool,
    xuid: impl crate::privacy::PrivacySafeDisplay,
) {
    if success {
        tracing::debug!("Skin uploaded for XUID {}", xuid);
    } else {
        tracing::info!("Failed to upload skin for XUID {}", xuid);
    }
}

/// Production log boundary for arbitrary text sent by the remote skin service.
pub(crate) fn log_skin_uploader_remote_message(
    priority: i64,
    message: impl crate::privacy::PrivacySafeDisplay,
) {
    match priority {
        -1 => tracing::debug!("Skin uploader: {}", message),
        0 => tracing::info!("Skin uploader: {}", message),
        1 => tracing::error!("Skin uploader: {}", message),
        _ => tracing::info!("Skin uploader: {}", message),
    }
}

// Note: FloodgateSkinUploader does not implement Default because it requires
// async initialization via new(). Use FloodgateSkinUploader::new() instead.

impl Drop for FloodgateSkinUploader {
    fn drop(&mut self) {
        self.close();
    }
}

/// Build the JSON payload for skin upload
fn build_upload_json(
    chain_data: Option<Vec<String>>,
    token: Option<String>,
    client_data: &str,
) -> String {
    let mut json = serde_json::Map::new();

    if let Some(chain) = chain_data {
        let chain_array: Vec<serde_json::Value> =
            chain.into_iter().map(serde_json::Value::String).collect();
        json.insert(
            "chain_data".to_string(),
            serde_json::Value::Array(chain_array),
        );
    } else if let Some(tok) = token {
        json.insert("token".to_string(), serde_json::Value::String(tok));
    }

    json.insert(
        "client_data".to_string(),
        serde_json::Value::String(client_data.to_string()),
    );

    serde_json::Value::Object(json).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_websocket_event_type_from_id() {
        assert_eq!(
            WebsocketEventType::from_id(0),
            Some(WebsocketEventType::SubscriberCreated)
        );
        assert_eq!(
            WebsocketEventType::from_id(3),
            Some(WebsocketEventType::SkinUploaded)
        );
        assert_eq!(WebsocketEventType::from_id(99), None);
    }

    #[test]
    fn test_build_upload_json_with_chain() {
        let json = build_upload_json(
            Some(vec!["chain1".to_string(), "chain2".to_string()]),
            None,
            "client_data_here",
        );
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(parsed.get("chain_data").is_some());
        assert!(parsed.get("client_data").is_some());
    }

    #[test]
    fn test_build_upload_json_with_token() {
        let json = build_upload_json(None, Some("my_token".to_string()), "client_data_here");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(parsed.get("token").is_some());
        assert!(parsed.get("client_data").is_some());
    }
}
