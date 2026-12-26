//! The websocket that older Geyser versions use to get skins converted
//!
//! It's used until the Global API has the skin conversion api.
//!
//! Ported from: org/geysermc/geyser/skin/uploader/LegacySkinUploader.java
//! Ported from: org/geysermc/floodgate/util/WebsocketEventType.java

use std::collections::VecDeque;
use std::future::Future;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use serde_json::Value;
use tokio::sync::{mpsc, Notify};

use super::data::SkinUploadData;
use super::socket::{Event, Socket};
use crate::geyser::Geyser;
use crate::privacy::{bounded_player_text, runtime_detail, PrivacySafeDisplay};
use crate::skin::ConvertedSkin;
use crate::util::web::ConnectError;

const MAX_QUEUED_ENTRIES: usize = 500;
/// Java has no such limit. An entry has a whole skin in it, so 500 of them can be 58 MB.
const MAX_QUEUED_BYTES: usize = 4 * 1024 * 1024;
/// The Global API closes the connection with this once it has the skin conversion api.
const CONVERSION_AVAILABLE_CLOSE_CODE: u16 = 4003;
const PING_EVERY: Duration = Duration::from_secs(11);

/// Skins that wait until the API can be reached again.
///
/// `None` until it was reached once. Some servers block access to it, and the queue would fill up
/// with skins that are never uploaded there.
type Queue = Option<VecDeque<String>>;

pub(super) struct LegacySkinUploader {
    uploads: mpsc::UnboundedSender<String>,
    subscriber: Mutex<Option<(i64, String)>>,
    subscribers_count: AtomicI64,
    closed: Notify,
}

/// Why the uploader doesn't connect again
#[derive(Debug, PartialEq, Eq)]
pub(super) enum End {
    ConversionAvailable,
    Closed,
}

impl LegacySkinUploader {
    pub fn new() -> (Arc<Self>, mpsc::UnboundedReceiver<String>) {
        #[expect(clippy::disallowed_methods, reason = "one skin for each login, as in Java")]
        let (uploads, to_upload) = mpsc::unbounded_channel();
        let uploader = Arc::new(Self {
            uploads,
            subscriber: Mutex::new(None),
            subscribers_count: AtomicI64::new(0),
            closed: Notify::new(),
        });
        (uploader, to_upload)
    }

    /// The id and code with which Floodgate can subscribe to the uploaded skins too, unless the
    /// API has turned that off.
    pub fn subscriber(&self) -> Option<(i64, String)> {
        self.subscriber.lock().clone()
    }

    pub fn close(&self) {
        self.closed.notify_one();
    }

    pub fn upload_skin(&self, data: &SkinUploadData) {
        // Fails only once the uploader has been closed
        let _ = self.uploads.send(data.to_legacy_json());
    }

    /// Connects to the API, and again whenever the connection is lost.
    pub async fn run(&self, url: &str, mut uploads: mpsc::UnboundedReceiver<String>) -> End {
        let mut queue = None;
        loop {
            let connecting = Socket::connect(url, None, Duration::MAX, PING_EVERY);
            let socket = tokio::select! {
                () = self.closed.notified() => return self.log_closed(),
                socket = queue_during(connecting, &mut uploads, &mut queue) => socket,
            };
            match socket {
                Ok(mut socket) => {
                    let end = self.serve(&mut socket, &mut uploads, &mut queue).await;
                    *self.subscriber.lock() = None;
                    socket.close();
                    match end {
                        // Skins that are still queued are lost, which is fine as this happens once
                        Some(End::ConversionAvailable) => return End::ConversionAvailable,
                        Some(End::Closed) => return self.log_closed(),
                        None => {}
                    }
                }
                Err(ConnectError::UnknownHost(error)) => tracing::error!(
                    "Unable to resolve the skin api! This can be caused by your connection or the \
                     skin api being unreachable. {error}"
                ),
                Err(ConnectError::Unreachable(error)) => {
                    tracing::debug!("Can't reach the skin api: {error}");
                }
                Err(ConnectError::Other(error)) => {
                    tracing::error!("Can't connect to the skin api: {error}");
                }
            }
            let pause = Duration::from_secs(8 + rand::random::<u64>() % 7);
            tokio::select! {
                () = self.closed.notified() => return self.log_closed(),
                () = queue_during(tokio::time::sleep(pause), &mut uploads, &mut queue) => {}
            }
        }
    }

    fn log_closed(&self) -> End {
        tracing::info!("The skin uploader has been closed");
        End::Closed
    }

    /// `None` if only the connection has ended.
    async fn serve(
        &self,
        socket: &mut Socket,
        uploads: &mut mpsc::UnboundedReceiver<String>,
        queue: &mut Queue,
    ) -> Option<End> {
        let queue = queue.get_or_insert_with(VecDeque::new);
        while let Some(upload) = queue.front() {
            if !socket.send(upload.clone()).await {
                return None;
            }
            queue.pop_front();
        }
        loop {
            tokio::select! {
                () = self.closed.notified() => return Some(End::Closed),
                Some(upload) = uploads.recv() => {
                    if !socket.send(upload.clone()).await {
                        queue.push_back(upload);
                        return None;
                    }
                }
                event = socket.next() => match event {
                    Event::Message(message) => {
                        if self.handle_message(&message).is_none() {
                            tracing::error!("Got a message from the skin api that makes no sense");
                        }
                    }
                    Event::Closed { code: CONVERSION_AVAILABLE_CLOSE_CODE, .. } => {
                        return Some(End::ConversionAvailable);
                    }
                    Event::Closed { reason, .. } => {
                        log_close_reason(&reason);
                        return None;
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
                self.subscribers_count.store(1, Ordering::Relaxed);
            }
            // SUBSCRIBER_COUNT
            1 => {
                let count = message.get("subscribers_count")?.as_i64()?;
                self.subscribers_count.store(count, Ordering::Relaxed);
            }
            // SKIN_UPLOADED
            3 if self.sends_skins_itself() => {
                let xuid = message.get("xuid")?.as_str()?;
                let session = Geyser::try_instance()
                    .and_then(|geyser| geyser.session_manager().session_by_xuid(xuid));
                let Some(session) = session else { return Some(()) };
                if message.get("success")?.as_bool()? {
                    session.send_floodgate_skin(converted_skin(&message)?);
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

    /// With more subscribers than us the Floodgate plugins take care of the converted skins.
    fn sends_skins_itself(&self) -> bool {
        self.subscribers_count.load(Ordering::Relaxed) == 1 || self.subscriber.lock().is_none()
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
                if let Some(queue) = queue {
                    enqueue(queue, upload);
                }
            }
        }
    }
}

fn enqueue(queue: &mut VecDeque<String>, mut upload: String) {
    upload.shrink_to_fit();
    let mut bytes = upload.len() + queue.iter().map(String::len).sum::<usize>();
    // The players with the most recent skins are the most likely to still be online
    while queue.len() >= MAX_QUEUED_ENTRIES || bytes > MAX_QUEUED_BYTES {
        let Some(oldest) = queue.pop_front() else { break };
        bytes -= oldest.len();
    }
    queue.push_back(upload);
}

fn converted_skin(message: &Value) -> Option<ConvertedSkin> {
    serde::Deserialize::deserialize(message.get("data")?).ok()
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
        0 => tracing::info!("Got a message from skin uploader: {}", message),
        _ => tracing::info!("{}", message),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn queues_only_after_the_api_was_reached_once() {
        #[expect(clippy::disallowed_methods, reason = "it is a test")]
        let (sender, mut uploads) = mpsc::unbounded_channel();
        let mut queue = None;
        sender.send("lost".to_string()).unwrap();
        // The time only moves on once all entries were received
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

    #[test]
    fn large_skins_take_the_place_of_older_ones() {
        let skin = |index: usize| index.to_string().repeat(MAX_QUEUED_BYTES / 4);
        let mut queue = VecDeque::new();
        for index in 0..6 {
            enqueue(&mut queue, skin(index));
        }
        assert!(queue.iter().eq(&[skin(2), skin(3), skin(4), skin(5)]));
        enqueue(&mut queue, "small".to_string());
        assert!(queue.iter().eq(&[skin(3), skin(4), skin(5), "small".to_string()]));
    }

    #[test]
    fn floodgate_plugins_only_take_over_if_they_may_subscribe() {
        let (uploader, _uploads) = LegacySkinUploader::new();
        let created = r#"{"event_id":0,"id":1,"verify_code":"a","allow_subscribers":true}"#;
        assert_eq!(uploader.handle_message(created), Some(()));
        assert_eq!(uploader.subscriber(), Some((1, "a".to_string())));
        assert!(uploader.sends_skins_itself());
        assert_eq!(uploader.handle_message(r#"{"event_id":1,"subscribers_count":2}"#), Some(()));
        assert!(!uploader.sends_skins_itself());

        let not_allowed = r#"{"event_id":0,"id":1,"verify_code":"","allow_subscribers":false}"#;
        assert_eq!(uploader.handle_message(not_allowed), Some(()));
        assert_eq!(uploader.subscriber(), None);
        assert_eq!(uploader.handle_message(r#"{"event_id":1,"subscribers_count":2}"#), Some(()));
        assert!(uploader.sends_skins_itself());
        assert_eq!(uploader.handle_message(r#"{"event_id":1}"#), None);
    }

    #[test]
    fn floodgate_gets_value_and_signature() {
        let message = json!({"data": {"value": "v", "signature": "s"}});
        assert_eq!(converted_skin(&message).unwrap().to_floodgate_payload(), b"v\0s");
    }
}
