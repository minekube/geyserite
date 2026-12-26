//! Uploads the skins of Bedrock players to the skin conversion api
//!
//! Skins that have been converted before are returned right away. Others are queued by the Global
//! API, which gives us a ticket that the watcher watches until the skin has been converted.
//!
//! Ported from: org/geysermc/geyser/skin/uploader/SkinConversionUploader.java

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use parking_lot::Mutex;
use serde::Deserialize;
use tokio::sync::{watch, Semaphore};
use tokio::time::Instant;

use super::data::SkinUploadData;
use super::watcher::SkinConversionWatcher;
use crate::privacy::{bounded_player_text, runtime_detail};
use crate::session::GeyserSession;
use crate::skin::ConvertedSkin;
use crate::util::web::{ConnectError, PostError, PostResponse};
use crate::util::web_utils::WebUtils;

/// How many skins are submitted at the same time
const SUBMISSIONS: usize = 4;
const MAX_RETRIES: u32 = 4;
/// Longer than this no skin is kept to try it again, and no pause of the api is respected.
const MAX_RETRY_AFTER: u64 = 10 * 60;
/// How often a waiting skin checks that its player is still there
const PLAYER_CHECK_INTERVAL: Duration = Duration::from_secs(5);

pub(super) struct SkinConversionUploader {
    url: String,
    submissions: Semaphore,
    watcher: SkinConversionWatcher,
    errors: Arc<ConnectionErrorLog>,
    state: Mutex<State>,
    closed: watch::Sender<bool>,
}

struct State {
    /// Until when no skin is submitted, because the API is rate limiting us. To wait for that
    /// doesn't use up the retries of a skin, only the request that caused it does.
    paused_until: Instant,
    /// Until when skins are dropped, because the API couldn't be reached. Some servers can never
    /// reach it, and would keep the skins in memory for nothing.
    unreachable_until: Instant,
    /// When the last network error was counted. Requests that started before that failed for the
    /// same reason.
    last_network_error_at: Option<Instant>,
    network_errors: u32,
}

/// What happens to a skin after an attempt to submit it
#[derive(Debug, PartialEq, Eq)]
enum Next {
    Done,
    Wait(Duration),
    Retry(Duration),
}

#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "lowercase", rename_all_fields = "camelCase")]
enum ConvertResult {
    Converted {
        skin: ConvertedSkin,
    },
    Failed {
        reason: Option<String>,
        /// Only there if submitting the same skin again can work
        retry_after_seconds: Option<i64>,
    },
    Pending {
        skin_id: i64,
        ticket: String,
        /// To show while the player waits for the real one
        approximate: Option<ConvertedSkin>,
    },
}

impl SkinConversionUploader {
    pub fn new(url: String, watch_url: String) -> Arc<Self> {
        let now = Instant::now();
        let errors = Arc::new(ConnectionErrorLog::default());
        let closed = watch::Sender::new(false);
        Arc::new(Self {
            url,
            submissions: Semaphore::new(SUBMISSIONS),
            watcher: SkinConversionWatcher::start(watch_url, errors.clone(), closed.subscribe()),
            errors,
            state: Mutex::new(State {
                paused_until: now,
                unreachable_until: now,
                last_network_error_at: None,
                network_errors: 0,
            }),
            closed,
        })
    }

    pub fn upload_skin(self: &Arc<Self>, session: &Arc<GeyserSession>, data: &SkinUploadData) {
        if *self.closed.borrow() || self.state.lock().is_unreachable() {
            return;
        }
        let Some(json) = data.to_convert_json() else {
            tracing::debug!("The skin conversion api only takes skins of players with a token");
            return;
        };
        let (uploader, session) = (self.clone(), Arc::downgrade(session));
        let mut closed = self.closed.subscribe();
        tokio::spawn(async move {
            tokio::select! {
                () = is_closed(&mut closed) => {}
                () = has_left(&session) => {}
                () = uploader.submit(&session, json) => {}
            }
        });
    }

    /// Submits the skin until the API answers. Only holds the player during an attempt, as the API can ask
    /// us to wait for minutes.
    async fn submit(&self, player: &Weak<GeyserSession>, json: String) {
        let mut retries = 0;
        loop {
            let next = {
                let _submission = self.submissions.acquire().await;
                let Some(session) = player.upgrade() else { return };
                self.send(&session, &json, backoff(retries)).await
            };
            let delay = match next {
                Next::Done => return,
                Next::Wait(delay) => delay,
                Next::Retry(_) if retries == MAX_RETRIES => {
                    if let Some(session) = player.upgrade() {
                        tracing::debug!(
                            "Giving up on uploading the skin of {}",
                            runtime_detail(&session.bedrock_username())
                        );
                    }
                    return;
                }
                Next::Retry(delay) => {
                    retries += 1;
                    delay
                }
            };
            tokio::time::sleep(delay).await;
        }
    }

    async fn send(&self, session: &Arc<GeyserSession>, json: &str, backoff: Duration) -> Next {
        let started_at = Instant::now();
        {
            let state = self.state.lock();
            if session.is_closed() || state.is_unreachable() {
                return Next::Done;
            }
            if state.paused_until > started_at {
                return Next::Wait(state.paused_until - started_at);
            }
        }
        match WebUtils::post_json(&self.url, json.to_string()).await {
            Ok(response) => self.handle_response(session, &response, backoff),
            Err(PostError::Connect(error)) => {
                self.errors.log(&error);
                self.state.lock().on_unreachable(started_at);
                Next::Done
            }
            // We did reach the API, so it most likely works again soon
            Err(PostError::AfterConnect(error)) => {
                self.errors.log(&ConnectError::Other(error));
                Next::Retry(backoff)
            }
        }
    }

    fn handle_response(
        &self,
        session: &Arc<GeyserSession>,
        response: &PostResponse,
        backoff: Duration,
    ) -> Next {
        self.state.lock().network_errors = 0;
        let body = || bounded_player_text(&response.body, 256);
        match response.status {
            200 | 202 => match serde_json::from_str(&response.body) {
                Ok(result) => self.handle_result(session, result, backoff),
                Err(error) => {
                    tracing::error!(
                        "Got an invalid response from the skin conversion api ({}, {error}): {}",
                        response.status,
                        runtime_detail(&body())
                    );
                    Next::Done
                }
            },
            429 | 503 => {
                let pause = response.retry_after_seconds(30).min(MAX_RETRY_AFTER);
                let mut state = self.state.lock();
                state.paused_until =
                    state.paused_until.max(Instant::now() + Duration::from_secs(pause));
                // The pause already decides when we can try again
                Next::Retry(Duration::ZERO)
            }
            500.. => Next::Retry(backoff),
            // The API won't take this skin, so there's no point in trying again
            status => {
                tracing::debug!(
                    "The skin conversion api rejected the skin of {} ({status}): {}",
                    runtime_detail(&session.bedrock_username()),
                    runtime_detail(&body())
                );
                Next::Done
            }
        }
    }

    fn handle_result(
        &self,
        session: &Arc<GeyserSession>,
        result: ConvertResult,
        backoff: Duration,
    ) -> Next {
        match result {
            ConvertResult::Converted { skin } => session.send_floodgate_skin(skin),
            ConvertResult::Failed { reason, retry_after_seconds } => {
                tracing::debug!(
                    "Failed to convert the skin of {}: {}",
                    runtime_detail(&session.bedrock_username()),
                    runtime_detail(&bounded_player_text(&reason.unwrap_or_default(), 256))
                );
                // The submitted data is quite large, so it's only kept to try again soon
                let retry_after = retry_after_seconds.map(|seconds| seconds.max(0) as u64);
                if let Some(seconds) = retry_after.filter(|seconds| *seconds <= MAX_RETRY_AFTER) {
                    return Next::Retry(backoff.max(Duration::from_secs(seconds)));
                }
            }
            ConvertResult::Pending { skin_id, ticket, approximate } => {
                tracing::debug!("Skin {skin_id} is queued for conversion");
                // Before we start to watch, so that it always arrives before the final skin
                if let Some(skin) = approximate {
                    session.send_floodgate_skin(skin);
                }
                self.watcher.watch(skin_id, ticket, session);
            }
        }
        Next::Done
    }

    pub fn close(&self) {
        self.closed.send_replace(true);
    }
}

impl State {
    fn is_unreachable(&self) -> bool {
        self.unreachable_until > Instant::now()
    }

    /// Maybe this server can't reach the API at all. Instead of every skin finding that out by
    /// itself, all of them are dropped for a while.
    fn on_unreachable(&mut self, request_started_at: Instant) {
        if self.last_network_error_at.is_some_and(|last| request_started_at <= last) {
            return;
        }
        let pause = Duration::from_secs((5 << self.network_errors.min(6)).min(5 * 60));
        self.network_errors += 1;
        let now = Instant::now();
        self.unreachable_until = self.unreachable_until.max(now + pause);
        self.last_network_error_at = Some(now);
    }
}

fn backoff(retries: u32) -> Duration {
    Duration::from_secs(2 << retries)
}

/// Waits until the player has left, so that their skin isn't kept for an API that is slow or lets us wait
async fn has_left(player: &Weak<GeyserSession>) {
    while player.upgrade().is_some_and(|session| !session.is_closed()) {
        tokio::time::sleep(PLAYER_CHECK_INTERVAL).await;
    }
}

/// Waits until the uploader is closed.
pub(super) async fn is_closed(closed: &mut watch::Receiver<bool>) {
    // Without the uploader it's as good as closed
    let _ = closed.wait_for(|closed| *closed).await;
}

/// Logs that the API couldn't be reached, by the uploader or by the watcher.
///
/// Ported from: `SkinConversionUploader.logConnectionError`
#[derive(Default)]
pub(super) struct ConnectionErrorLog {
    logged_unknown_host: AtomicBool,
}

impl ConnectionErrorLog {
    pub fn log(&self, error: &ConnectError) {
        if matches!(error, ConnectError::UnknownHost(_))
            && !self.logged_unknown_host.swap(true, Ordering::Relaxed)
        {
            tracing::error!(
                "Unable to resolve the skin api! This can be caused by your connection or the skin \
                 api being unreachable. {error}"
            );
        } else {
            tracing::debug!("Unable to reach the skin api: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::super::testing::{next_skins, player, sent_skins, skin, MockApi};
    use super::*;

    async fn upload(convert: &str, watch: &str) -> (Arc<SkinConversionUploader>, Arc<GeyserSession>) {
        let uploader = SkinConversionUploader::new(convert.to_string(), watch.to_string());
        let session = player(Some("t"), &[]).await;
        uploader.upload_skin(&session, &SkinUploadData::from(&session).unwrap());
        (uploader, session)
    }

    #[tokio::test]
    async fn shows_an_approximate_skin_until_the_real_one_is_there() {
        let (api, watch) = (MockApi::start().await, MockApi::start().await);
        let (uploader, session) = upload(&api.url("http"), &watch.url("ws")).await;
        let pending = |approximate| {
            json!({ "status": "pending", "skinId": 5, "ticket": "t5", "approximate": approximate })
        };
        api.answer("202 Accepted", &pending(skin("approximate"))).await;
        let mut socket = watch.websocket().await;
        assert!(socket.user_agent.as_ref().is_some_and(|agent| agent.starts_with("Geyser")));
        let watched = json!({ "type": "watch", "tickets": ["t5"] });
        assert_eq!(socket.receive().await, Some(watched));
        assert_eq!(sent_skins(&session), ["approximate"]);

        // Not in the world yet, and has the same skin as the other
        let joining = player(Some("t"), &[]).await;
        joining.set_spawned(false);
        assert_eq!(Arc::strong_count(&joining), 1);
        uploader.upload_skin(&joining, &SkinUploadData::from(&joining).unwrap());
        api.answer("202 Accepted", &pending(Value::Null)).await;
        // The attempt keeps the player from leaving, and ends once it has told the watcher about them
        let is_watched = async {
            while Arc::strong_count(&joining) > 1 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(20), is_watched).await.expect("the attempt never ends");
        assert_eq!(Arc::weak_count(&joining), 1, "nobody waits for the skin");
        // Lets the watcher read that before the messages of the API
        tokio::task::yield_now().await;

        let state = json!({ "type": "state", "skins": [{ "skinId": 5, "status": "pending" }] });
        socket.send(state).await;
        let done = json!({ "skinId": 5, "status": "converted", "skin": skin("real") });
        socket.send(json!({ "type": "result", "skins": [done] })).await;
        assert_eq!(next_skins(&session).await, ["real"]);
        assert_eq!(sent_skins(&joining), [""; 0]);
        joining.set_spawned(true);
        joining.send_pending_floodgate_skin();
        assert_eq!(sent_skins(&joining), ["real"]);
        joining.send_pending_floodgate_skin();
        assert_eq!(sent_skins(&joining), [""; 0]);

        uploader.close();
        assert_eq!(socket.receive().await, None);
    }

    #[tokio::test]
    async fn gives_up_after_four_retries() {
        let api = MockApi::start().await;
        let (_uploader, session) = upload(&api.url("http"), "ws://127.0.0.1:1").await;
        for _ in 0..5 {
            api.answer("429 Too Many Requests\r\nRetry-After: 0", &Value::Null).await;
        }
        assert!(!api.is_asked().await);
        assert_eq!(sent_skins(&session), [""; 0]);
    }

    #[tokio::test]
    async fn waits_as_long_as_the_api_says() {
        let api = MockApi::start().await;
        let (uploader, first) = upload(&api.url("http"), "ws://127.0.0.1:1").await;
        api.answer("503 Service Unavailable\r\nRetry-After: 1", &Value::Null).await;
        while uploader.state.lock().paused_until <= Instant::now() {
            tokio::task::yield_now().await;
        }
        // The pause is for everyone
        let second = player(Some("t"), &[]).await;
        uploader.upload_skin(&second, &SkinUploadData::from(&second).unwrap());
        assert!(!api.is_asked().await);
        for _ in 0..2 {
            api.answer("200 OK", &json!({ "status": "converted", "skin": skin("java") })).await;
        }
        assert_eq!(next_skins(&first).await, ["java"]);
        assert_eq!(next_skins(&second).await, ["java"]);
    }

    #[tokio::test]
    async fn who_leaves_during_a_pause_is_not_kept() {
        let api = MockApi::start().await;
        let (uploader, session) = upload(&api.url("http"), "ws://127.0.0.1:1").await;
        api.answer("503 Service Unavailable\r\nRetry-After: 600", &Value::Null).await;
        while Arc::strong_count(&session) > 1 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(uploader.state.lock().paused_until > Instant::now());
        let left = Arc::downgrade(&session);
        drop(session);
        assert!(left.upgrade().is_none());

        // The task has the skin, and the uploader too
        assert_eq!(Arc::strong_count(&uploader), 2);
        tokio::time::pause();
        tokio::time::sleep(PLAYER_CHECK_INTERVAL + Duration::from_secs(1)).await;
        assert_eq!(Arc::strong_count(&uploader), 1);
    }

    #[tokio::test]
    async fn who_leaves_while_others_submit_is_not_kept() {
        let api = MockApi::start().await;
        let uploader = SkinConversionUploader::new(api.url("http"), "ws://127.0.0.1:1".to_string());
        let _others = uploader.submissions.acquire_many(SUBMISSIONS as u32).await.unwrap();
        let session = player(Some("t"), &[]).await;
        uploader.upload_skin(&session, &SkinUploadData::from(&session).unwrap());
        tokio::time::pause();
        tokio::time::sleep(PLAYER_CHECK_INTERVAL * 2).await;
        assert_eq!(Arc::strong_count(&uploader), 2, "the player is still there");

        drop(session);
        tokio::time::sleep(PLAYER_CHECK_INTERVAL + Duration::from_secs(1)).await;
        assert_eq!(Arc::strong_count(&uploader), 1);
    }

    #[tokio::test]
    async fn server_errors_are_temporary() {
        let api = MockApi::start().await;
        let (_uploader, session) = upload(&api.url("http"), "ws://127.0.0.1:1").await;
        api.answer("500 Internal Server Error", &Value::Null).await;
        let failed = Instant::now();
        api.answer("200 OK", &json!({ "status": "converted", "skin": skin("java") })).await;
        assert!(failed.elapsed() >= Duration::from_millis(1900));
        assert_eq!(next_skins(&session).await, ["java"]);
    }

    #[tokio::test]
    async fn what_the_api_refuses_is_not_sent_again() {
        let api = MockApi::start().await;
        for (status, body) in [
            ("400 Bad Request", json!("no")),
            ("200 OK", json!({ "status": "something else" })),
            ("200 OK", json!({ "status": "converted" })),
            ("200 OK", json!({ "status": "failed", "reason": "no" })),
            ("200 OK", json!({ "status": "failed", "retryAfterSeconds": 601 })),
        ] {
            let (_uploader, session) = upload(&api.url("http"), "ws://127.0.0.1:1").await;
            api.answer(status, &body).await;
            assert!(!api.is_asked().await, "{body}");
            assert_eq!(sent_skins(&session), [""; 0]);
        }
    }

    #[tokio::test]
    async fn drops_skins_while_the_api_can_not_be_reached() {
        // Nobody listens there once this is dropped
        let nowhere = MockApi::start().await.url("http");
        let (uploader, session) = upload(&nowhere, "ws://127.0.0.1:1").await;
        while !uploader.state.lock().is_unreachable() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(uploader.send(&session, "{}", Duration::ZERO).await, Next::Done);
        assert_eq!(uploader.state.lock().network_errors, 1, "it wasn't even tried");
    }

    #[test]
    fn the_longer_it_is_unreachable_the_longer_it_is_left_alone() {
        let long_ago = Instant::now() - Duration::from_secs(60);
        let mut state = State {
            paused_until: long_ago,
            unreachable_until: long_ago,
            last_network_error_at: None,
            network_errors: 0,
        };
        for seconds in [5, 10, 20, 40, 80, 160, 300, 300] {
            // Two that were on their way at the same time
            let started_at = Instant::now();
            state.on_unreachable(started_at);
            state.on_unreachable(started_at);
            let pause = state.unreachable_until - started_at;
            assert_eq!(pause.as_secs(), seconds);
            assert!(state.is_unreachable());

            state.unreachable_until = long_ago;
            assert!(!state.is_unreachable());
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[tokio::test]
    async fn nothing_is_sent_for_players_that_left() {
        let api = MockApi::start().await;
        let uploader = SkinConversionUploader::new(api.url("http"), "ws://127.0.0.1:1".to_string());
        let session = player(Some("t"), &[]).await;
        session.disconnect("");
        uploader.upload_skin(&session, &SkinUploadData::from(&session).unwrap());
        assert!(!api.is_asked().await);
    }
}
