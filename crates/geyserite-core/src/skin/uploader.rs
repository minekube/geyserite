//! Lets the Global API turn the skins of Bedrock players into ones that Java players can see
//!
//! Ported from: org/geysermc/geyser/skin/FloodgateSkinUploader.java

use std::collections::VecDeque;
use std::future::Future;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::{SinkExt, StreamExt};
use parking_lot::Mutex;
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, Notify};
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

use crate::constants::GLOBAL_API_WS_URI;
use crate::geyser::Geyser;
use crate::privacy::{bounded_player_text, runtime_detail, PrivacySafeDisplay};
use crate::session::GeyserSession;
use crate::util::plugin_message_utils;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

const MAX_QUEUED_ENTRIES: usize = 500;
/// `PluginMessageChannels.SKIN`
const SKIN_CHANNEL: &str = "floodgate:skin";
const PING_EVERY: Duration = Duration::from_secs(11);
const LOST_AFTER: Duration = Duration::from_millis(16_500);

/// Skins that wait until the API can be reached again.
///
/// `None` until it was reached once. Some servers block access to it, and the queue would fill up
/// with skins that are never uploaded there.
type Queue = Option<VecDeque<String>>;

pub struct FloodgateSkinUploader {
    uploads: mpsc::UnboundedSender<String>,
    subscriber: Mutex<Option<(i64, String)>>,
    subscribers_count: AtomicI64,
    closed: Notify,
}

impl FloodgateSkinUploader {
    /// Connects to the API, and again whenever the connection is lost.
    pub fn start() -> Arc<Self> {
        Self::connect(GLOBAL_API_WS_URI.to_string())
    }

    fn connect(url: String) -> Arc<Self> {
        let (uploads, to_upload) = mpsc::unbounded_channel();
        let uploader = Arc::new(Self {
            uploads,
            subscriber: Mutex::new(None),
            subscribers_count: AtomicI64::new(0),
            closed: Notify::new(),
        });
        let running = uploader.clone();
        tokio::spawn(async move { running.run(&url, to_upload).await });
        uploader
    }

    /// The id and code with which Floodgate can subscribe to the uploaded skins too, unless the
    /// API has turned that off.
    pub fn subscriber(&self) -> Option<(i64, String)> {
        self.subscriber.lock().clone()
    }

    pub fn close(&self) {
        self.closed.notify_one();
    }

    /// Ported from: `FloodgateSkinUploader.uploadSkin`
    pub fn upload_skin(&self, session: &GeyserSession) {
        let Some(login) = session.auth_chain_data() else { return };
        let mut upload = json!({ "client_data": login.client_data_jwt });
        match login.token {
            Some(token) => upload["token"] = token.into(),
            None => upload["chain_data"] = login.chain.into(),
        }
        // Fails only once the uploader has been closed
        let _ = self.uploads.send(upload.to_string());
    }

    async fn run(&self, url: &str, mut uploads: mpsc::UnboundedReceiver<String>) {
        let mut queue = None;
        loop {
            let socket = tokio::select! {
                () = self.closed.notified() => return,
                socket = queue_during(connect_async(url), &mut uploads, &mut queue) => socket,
            };
            match socket {
                Ok((mut socket, _)) => {
                    let closed = self.serve(&mut socket, &mut uploads, &mut queue).await;
                    *self.subscriber.lock() = None;
                    if closed {
                        let _ = socket.close(None).await;
                        return;
                    }
                }
                Err(Error::Io(error)) => tracing::debug!("Can't reach the skin api: {error}"),
                Err(error) => tracing::error!("Can't connect to the skin api: {error}"),
            }
            let pause = Duration::from_secs(8 + rand::random::<u64>() % 7);
            tokio::select! {
                () = self.closed.notified() => return,
                () = queue_during(tokio::time::sleep(pause), &mut uploads, &mut queue) => {}
            }
        }
    }

    /// Returns whether the uploader was closed, and not only the connection.
    async fn serve(
        &self,
        socket: &mut Socket,
        uploads: &mut mpsc::UnboundedReceiver<String>,
        queue: &mut Queue,
    ) -> bool {
        let queue = queue.get_or_insert_with(VecDeque::new);
        while let Some(upload) = queue.front() {
            if socket.send(Message::Text(upload.clone())).await.is_err() {
                return false;
            }
            queue.pop_front();
        }

        let mut last_message = Instant::now();
        let mut ping = tokio::time::interval(PING_EVERY);
        loop {
            tokio::select! {
                () = self.closed.notified() => return true,
                Some(upload) = uploads.recv() => {
                    if socket.send(Message::Text(upload.clone())).await.is_err() {
                        queue.push_back(upload);
                        return false;
                    }
                }
                _ = ping.tick() => {
                    let lost = last_message.elapsed() > LOST_AFTER;
                    if lost || socket.send(Message::Ping(Vec::new())).await.is_err() {
                        return false;
                    }
                }
                message = socket.next() => {
                    last_message = Instant::now();
                    match message {
                        Some(Ok(Message::Text(message))) => {
                            if self.handle_message(&message).is_none() {
                                tracing::error!("Got a message from the skin api that makes no sense");
                            }
                        }
                        Some(Ok(Message::Close(frame))) => {
                            if let Some(frame) = frame {
                                log_close_reason(&frame.reason);
                            }
                            return false;
                        }
                        Some(Ok(_)) => {}
                        Some(Err(_)) | None => return false,
                    }
                }
            }
        }
    }

    /// `None` if something is missing in the message.
    fn handle_message(&self, message: &str) -> Option<()> {
        let message: Value = serde_json::from_str(message).ok()?;
        if let Some(error) = message.get("error") {
            log_skin_uploader_remote_error(runtime_detail(&bounded_player_text(error.as_str()?, 256)));
            return Some(());
        }
        // `WebsocketEventType`
        match message.get("event_id")?.as_i64()? {
            // SUBSCRIBER_CREATED
            0 => {
                let id = message.get("id")?.as_i64()?;
                let code = message.get("verify_code")?.as_str()?.to_string();
                let allowed = message.get("allow_subscribers").map_or(Some(true), Value::as_bool)?;
                *self.subscriber.lock() = allowed.then_some((id, code));
            }
            // SUBSCRIBER_COUNT
            1 => {
                let count = message.get("subscribers_count")?.as_i64()?;
                self.subscribers_count.store(count, Ordering::Relaxed);
            }
            // SKIN_UPLOADED. With more subscribers the Floodgate plugins take care of it.
            3 if self.subscribers_count.load(Ordering::Relaxed) == 1 => {
                let xuid = message.get("xuid")?.as_str()?;
                let session = Geyser::try_instance()
                    .and_then(|geyser| geyser.session_manager().session_by_xuid(xuid));
                let Some(session) = session else { return Some(()) };
                if message.get("success")?.as_bool()? {
                    tokio::spawn(send_skin_when_spawned(session, java_skin(&message)?));
                } else {
                    log_failed_skin_upload(runtime_detail(&session.bedrock_username()));
                }
            }
            // ADDED_TO_QUEUE, CREATOR_DISCONNECTED and NEWS_ADDED don't matter to us
            2..=4 | 6 => {}
            // LOG_MESSAGE
            5 => {
                let text = bounded_player_text(message.get("message")?.as_str()?, 256);
                let priority = message.get("priority")?.as_i64()?;
                log_skin_uploader_remote_message(priority, runtime_detail(&text));
            }
            unknown => tracing::warn!("The skin api sent the unknown event {unknown}"),
        }
        Some(())
    }
}

/// Waits for something while there is no connection.
async fn queue_during<T>(
    waiting: impl Future<Output = T>,
    uploads: &mut mpsc::UnboundedReceiver<String>,
    queue: &mut Queue,
) -> T {
    tokio::pin!(waiting);
    loop {
        tokio::select! {
            done = &mut waiting => return done,
            Some(upload) = uploads.recv() => {
                let Some(queue) = queue else { continue };
                // The players with the most recent skins are the most likely to still be online
                if queue.len() >= MAX_QUEUED_ENTRIES {
                    queue.pop_front();
                }
                queue.push_back(upload);
            }
        }
    }
}

/// What the Floodgate plugin expects: value and signature of the textures.
fn java_skin(message: &Value) -> Option<Vec<u8>> {
    let data = message.get("data")?;
    let value = data.get("value")?.as_str()?;
    let signature = data.get("signature")?.as_str()?;
    Some(format!("{value}\0{signature}").into_bytes())
}

/// Before the player is spawned a proxy may have no server for them yet, and drop the message.
///
/// Ported from: `FloodgateSkinUploader.sendSkinWhenSpawned`
async fn send_skin_when_spawned(session: Arc<GeyserSession>, skin: Vec<u8>) {
    for _ in 0..10 {
        if session.is_closed() {
            return;
        }
        if session.is_spawned() {
            plugin_message_utils::send_message(&session, SKIN_CHANNEL, skin);
            return;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

fn log_close_reason(reason: &str) {
    let Ok(reason) = serde_json::from_str::<Value>(reason) else { return };
    let text = |key: &str| Some(bounded_player_text(reason.get(key)?.as_str()?, 256));
    // The first means that we did nothing wrong, the second that we did
    if let Some(info) = text("info") {
        tracing::debug!("Got disconnected from the skin uploader: {}", runtime_detail(&info));
    }
    if let Some(error) = text("error") {
        tracing::info!("Got disconnected from the skin uploader: {}", runtime_detail(&error));
    }
}

/// Production log boundary for remote errors; accepts a privacy wrapper rather than raw text.
pub(crate) fn log_skin_uploader_remote_error(error: impl PrivacySafeDisplay) {
    tracing::error!("Skin uploader remote error: {}", error);
}

/// Production log boundary for skin upload identities.
pub(crate) fn log_failed_skin_upload(player: impl PrivacySafeDisplay) {
    tracing::info!("Failed to upload skin for {}", player);
}

/// Production log boundary for arbitrary text sent by the remote skin service.
pub(crate) fn log_skin_uploader_remote_message(priority: i64, message: impl PrivacySafeDisplay) {
    match priority {
        -1 => tracing::debug!("Got a message from skin uploader: {}", message),
        1 => tracing::error!("Got a message from skin uploader: {}", message),
        _ => tracing::info!("Got a message from skin uploader: {}", message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{AuthChainData, AuthPayloadKind, IdentityData};
    use tokio::net::TcpListener;

    async fn session_with(chain: &[&str], token: Option<&str>) -> GeyserSession {
        let session = GeyserSession::for_test().await;
        session.set_auth_chain_data(AuthChainData {
            payload_kind: AuthPayloadKind::CertificateChain,
            identity: IdentityData::default(),
            xbox_authed: true,
            chain: chain.iter().map(ToString::to_string).collect(),
            token: token.map(str::to_string),
            client_data_jwt: "skin".to_string(),
        });
        session
    }

    #[tokio::test]
    async fn uploads_skins_and_learns_who_may_subscribe() {
        let api = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let uploader =
            FloodgateSkinUploader::connect(format!("ws://{}", api.local_addr().unwrap()));
        let (socket, _) = api.accept().await.unwrap();
        let mut api = tokio_tungstenite::accept_async(socket).await.unwrap();
        api.send(Message::Text(r#"{"event_id":0,"id":7,"verify_code":"abc"}"#.to_string()))
            .await
            .unwrap();
        while uploader.subscriber().is_none() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(uploader.subscriber(), Some((7, "abc".to_string())));

        uploader.upload_skin(&session_with(&["a", "b"], None).await);
        uploader.upload_skin(&session_with(&[], Some("t")).await);
        let mut uploads = Vec::new();
        while uploads.len() < 2 {
            if let Message::Text(upload) = api.next().await.unwrap().unwrap() {
                uploads.push(serde_json::from_str::<Value>(&upload).unwrap());
            }
        }
        assert_eq!(uploads[0], json!({"chain_data": ["a", "b"], "client_data": "skin"}));
        assert_eq!(uploads[1], json!({"token": "t", "client_data": "skin"}));

        uploader.close();
        while !matches!(api.next().await, Some(Ok(Message::Close(_))) | None) {}
    }

    #[tokio::test]
    async fn queues_only_after_the_api_was_reached_once() {
        let (sender, mut uploads) = mpsc::unbounded_channel();
        let mut queue = None;
        sender.send("lost".to_string()).unwrap();
        let pause = || tokio::time::sleep(Duration::from_millis(20));
        queue_during(pause(), &mut uploads, &mut queue).await;
        assert_eq!(queue, None);

        queue = Some(VecDeque::new());
        for index in 0..=MAX_QUEUED_ENTRIES {
            sender.send(index.to_string()).unwrap();
        }
        queue_during(pause(), &mut uploads, &mut queue).await;
        let queue = queue.unwrap();
        assert_eq!(queue.len(), MAX_QUEUED_ENTRIES);
        assert_eq!(queue[0], "1");
    }

    #[tokio::test]
    async fn the_api_can_turn_subscribers_off() {
        let uploader = FloodgateSkinUploader::connect("ws://127.0.0.1:1".to_string());
        let created = r#"{"event_id":0,"id":1,"verify_code":"","allow_subscribers":false}"#;
        assert_eq!(uploader.handle_message(created), Some(()));
        assert_eq!(uploader.subscriber(), None);
        assert_eq!(uploader.handle_message(r#"{"event_id":1}"#), None);
        uploader.close();
    }

    #[test]
    fn floodgate_gets_value_and_signature() {
        let message = json!({"data": {"value": "v", "signature": "s"}});
        assert_eq!(java_skin(&message), Some(b"v\0s".to_vec()));
    }
}
