//! Watches the skins that are queued by the Global API, and sends them to the players once they're
//! converted
//!
//! There is only a connection while skins are pending. The API closes it when nothing has been
//! watched for a while. After any other disconnect we connect again and watch every pending skin.
//!
//! Ported from: org/geysermc/geyser/skin/uploader/SkinConversionWatcher.java

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Weak};
use std::time::Duration;

use futures::future::BoxFuture;
use futures::FutureExt;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

use super::conversion::{is_closed, ConnectionErrorLog};
use super::socket::{Event, Socket};
use crate::privacy::{bounded_player_text, runtime_detail};
use crate::session::GeyserSession;
use crate::skin::ConvertedSkin;
use crate::util::web::{get_user_agent, ConnectError};

/// Keeps the messages well below the largest that the API takes
const MAX_ENTRIES_PER_MESSAGE: usize = 200;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// For everything until the websocket is open. Otherwise a server that accepts the connection but
/// never answers would block the watcher forever.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
const PING_EVERY: Duration = Duration::from_secs(30);
/// Tickets are collected for a bit and then sent together
const FLUSH_AFTER: Duration = Duration::from_millis(1500);
const REWATCH_AFTER: Duration = Duration::from_secs(30);

/// The part that others talk to
pub(super) struct SkinConversionWatcher {
    to_watch: mpsc::UnboundedSender<(i64, String, Weak<GeyserSession>)>,
}

impl SkinConversionWatcher {
    pub fn start(
        url: String,
        errors: Arc<ConnectionErrorLog>,
        mut closed: watch::Receiver<bool>,
    ) -> Self {
        #[expect(clippy::disallowed_methods, reason = "one skin for each login")]
        let (to_watch, mut watched) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let mut watcher = Watcher::new(url, errors);
            loop {
                tokio::select! {
                    () = is_closed(&mut closed) => break,
                    Some((skin_id, ticket, session)) = watched.recv() => {
                        watcher.watch(skin_id, ticket, session);
                    }
                    () = sleep_until(watcher.next_task_at()) => watcher.run_due_tasks().await,
                    change = watcher.connection.change() => watcher.on_change(change).await,
                }
            }
            if let Connection::Open(socket) = watcher.connection {
                socket.close();
            }
        });
        Self { to_watch }
    }

    /// Watches the skin until it has been converted, and then sends it to the player.
    pub fn watch(&self, skin_id: i64, ticket: String, session: &Arc<GeyserSession>) {
        // Fails only once the watcher has been closed
        let _ = self.to_watch.send((skin_id, ticket, Arc::downgrade(session)));
    }
}

async fn sleep_until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

struct Watcher {
    url: String,
    errors: Arc<ConnectionErrorLog>,
    /// By the id of the skin
    pending: HashMap<i64, PendingSkin>,
    /// The tickets for the next message
    tickets_to_watch: Vec<String>,
    connection: Connection,
    reconnect_attempts: u32,
    flush_at: Option<Instant>,
    reconnect_at: Option<Instant>,
    /// Skins that the API didn't want to be watched yet, the next one first
    rewatch_at: VecDeque<(Instant, i64)>,
}

struct PendingSkin {
    ticket: String,
    waiting: Vec<Weak<GeyserSession>>,
}

enum Connection {
    None,
    Opening(BoxFuture<'static, Option<Result<Socket, ConnectError>>>),
    Open(Socket),
}

enum Change {
    /// `None` if it took too long
    Opened(Option<Result<Socket, ConnectError>>),
    Socket(Event),
}

impl Connection {
    /// Nothing gets lost if this is cancelled.
    async fn change(&mut self) -> Change {
        match self {
            Self::None => std::future::pending().await,
            Self::Opening(opening) => Change::Opened(opening.await),
            Self::Open(socket) => Change::Socket(socket.next().await),
        }
    }
}

#[derive(Deserialize)]
struct WatchMessage {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    skins: Vec<SkinStatus>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SkinStatus {
    skin_id: i64,
    status: String,
    skin: Option<ConvertedSkin>,
    reason: Option<String>,
}

impl Watcher {
    fn new(url: String, errors: Arc<ConnectionErrorLog>) -> Self {
        Self {
            url,
            errors,
            pending: HashMap::new(),
            tickets_to_watch: Vec::new(),
            connection: Connection::None,
            reconnect_attempts: 0,
            flush_at: None,
            reconnect_at: None,
            rewatch_at: VecDeque::new(),
        }
    }

    fn watch(&mut self, skin_id: i64, ticket: String, session: Weak<GeyserSession>) {
        if let Some(pending) = self.pending.get_mut(&skin_id) {
            // Another player has the same skin, or the same player has joined again
            if !pending.waiting.iter().any(|waiting| waiting.ptr_eq(&session)) {
                pending.waiting.push(session);
            }
            return;
        }
        self.pending.insert(skin_id, PendingSkin { ticket: ticket.clone(), waiting: vec![session] });
        self.tickets_to_watch.push(ticket);
        self.schedule_flush();
        self.connect();
    }

    /// Does nothing if there is a connection, or will be one.
    fn connect(&mut self) {
        if !matches!(self.connection, Connection::None) || self.reconnect_at.is_some() {
            return;
        }
        let url = self.url.clone();
        let opening = async move {
            let user_agent = get_user_agent();
            let socket = Socket::connect(&url, Some(&user_agent), CONNECT_TIMEOUT, PING_EVERY);
            tokio::time::timeout(HANDSHAKE_TIMEOUT, socket).await.ok()
        };
        self.connection = Connection::Opening(opening.boxed());
    }

    fn next_task_at(&self) -> Option<Instant> {
        let rewatch_at = self.rewatch_at.front().map(|(at, _)| *at);
        [self.flush_at, self.reconnect_at, rewatch_at].into_iter().flatten().min()
    }

    async fn run_due_tasks(&mut self) {
        let now = Instant::now();
        let is_due = |at: &mut Option<Instant>| at.take_if(|at| *at <= now).is_some();
        if is_due(&mut self.reconnect_at) {
            self.remove_left_players();
            if !self.pending.is_empty() {
                self.connect();
            }
        }
        while self.rewatch_at.front().is_some_and(|(at, _)| *at <= now) {
            let Some((_, skin_id)) = self.rewatch_at.pop_front() else { break };
            self.remove_left_players();
            if let Some(pending) = self.pending.get(&skin_id) {
                self.tickets_to_watch.push(pending.ticket.clone());
                self.schedule_flush();
            }
        }
        if is_due(&mut self.flush_at) {
            let tickets = std::mem::take(&mut self.tickets_to_watch);
            // Every pending skin is watched once the connection is open
            if !self.send_watches(&tickets).await && !self.pending.is_empty() {
                self.connect();
            }
        }
    }

    fn schedule_flush(&mut self) {
        self.flush_at.get_or_insert_with(|| Instant::now() + FLUSH_AFTER);
    }

    /// Returns whether the connection is open.
    async fn send_watches(&mut self, tickets: &[String]) -> bool {
        for tickets in tickets.chunks(MAX_ENTRIES_PER_MESSAGE) {
            let Connection::Open(socket) = &mut self.connection else { return false };
            if !socket.send(json!({ "type": "watch", "tickets": tickets }).to_string()).await {
                return false;
            }
        }
        true
    }

    async fn on_change(&mut self, change: Change) {
        match change {
            Change::Opened(Some(Ok(socket))) => {
                tracing::debug!("Connected to the skin conversion api");
                self.on_open(socket).await;
            }
            Change::Opened(Some(Err(error))) => {
                match &error {
                    ConnectError::Other(error) => {
                        tracing::error!("Got an error from the skin conversion api: {error}");
                    }
                    error => self.errors.log(error),
                }
                self.on_closed();
            }
            Change::Opened(None) => {
                tracing::debug!("The connection to the skin conversion api didn't open in time");
                self.on_closed();
            }
            Change::Socket(Event::Message(message)) => self.on_message(&message),
            Change::Socket(Event::Closed { code, reason }) => {
                tracing::debug!(
                    "Disconnected from the skin conversion api ({code}): {}",
                    runtime_detail(&bounded_player_text(&reason, 256))
                );
                self.on_closed();
            }
        }
    }

    async fn on_open(&mut self, socket: Socket) {
        self.tickets_to_watch.clear();
        self.remove_left_players();
        if self.pending.is_empty() {
            // Everyone we connected for has left. The API expects us to watch something right away,
            // so we go before it closes the connection on us.
            socket.close();
            self.connection = Connection::None;
            return;
        }
        self.connection = Connection::Open(socket);
        let tickets: Vec<_> = self.pending.values().map(|pending| pending.ticket.clone()).collect();
        self.send_watches(&tickets).await;
    }

    fn on_message(&mut self, message: &str) {
        // Only an answer means that the API accepts what we watch. If it closes the connection
        // before that, it would most likely do so again right away.
        self.reconnect_attempts = 0;
        match serde_json::from_str::<WatchMessage>(message) {
            // How the skins are that we just started to watch, and what became of them later
            Ok(watch) if matches!(watch.kind.as_str(), "state" | "result") => {
                watch.skins.into_iter().for_each(|skin| self.on_status(skin));
            }
            Ok(watch) => tracing::debug!(
                "Got an unknown message type from the skin conversion api: {}",
                runtime_detail(&bounded_player_text(&watch.kind, 256))
            ),
            Err(error) => tracing::error!(
                "Can't read a message from the skin conversion api ({error}): {}",
                runtime_detail(&bounded_player_text(message, 256))
            ),
        }
    }

    fn on_status(&mut self, SkinStatus { skin_id, status, skin, reason }: SkinStatus) {
        match status.as_str() {
            "converted" => {
                let Some(pending) = self.pending.remove(&skin_id) else { return };
                let Some(skin) = skin else {
                    tracing::error!("The skin conversion api converted {skin_id} but didn't send it");
                    return;
                };
                tracing::debug!("Skin {skin_id} has been converted");
                for session in pending.waiting.iter().filter_map(Weak::upgrade) {
                    session.send_floodgate_skin(skin.clone());
                }
            }
            // The API remembers this for a while, so trying again right away changes nothing
            "failed" => {
                self.give_up(skin_id, &format!("the conversion failed: {}", reason.unwrap_or_default()));
            }
            // Its ticket expired for example. This rarely happens, so we don't keep what we have
            // submitted, which is quite large.
            "resubmit" => self.give_up(skin_id, "it has to be submitted again"),
            // It's still being converted, but we already watch too many
            "rejected" if self.pending.contains_key(&skin_id) => {
                tracing::debug!("Skin {skin_id} can't be watched right now, there are too many");
                self.rewatch_at.push_back((Instant::now() + REWATCH_AFTER, skin_id));
            }
            "rejected" | "pending" => {}
            unknown => tracing::debug!(
                "Got an unknown status for skin {skin_id}: {}",
                runtime_detail(&bounded_player_text(unknown, 256))
            ),
        }
    }

    /// The players get their skin the next time they join.
    fn give_up(&mut self, skin_id: i64, reason: &str) {
        if self.pending.remove(&skin_id).is_some() {
            tracing::debug!(
                "Unable to get the converted skin {skin_id}: {}",
                runtime_detail(&bounded_player_text(reason, 256))
            );
        }
    }

    fn on_closed(&mut self) {
        if let Connection::Open(socket) = std::mem::replace(&mut self.connection, Connection::None) {
            socket.close();
        }
        self.remove_left_players();
        if !self.pending.is_empty() && self.reconnect_at.is_none() {
            let delay = (1000_u64 << self.reconnect_attempts.min(6)).min(60_000);
            self.reconnect_attempts += 1;
            let delay = delay + rand::random::<u64>() % (delay / 2 + 1);
            self.reconnect_at = Some(Instant::now() + Duration::from_millis(delay));
        }
    }

    /// The skins of players that left are still converted, but nothing has to stay connected for
    /// them.
    fn remove_left_players(&mut self) {
        self.pending.retain(|_, pending| {
            pending.waiting.retain(|session| {
                session.upgrade().is_some_and(|session| !session.is_closed())
            });
            !pending.waiting.is_empty()
        });
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::super::testing::{next_skins, player, sent_skins, skin, MockApi};
    use super::*;

    fn status(skin_id: i64, status: &str) -> SkinStatus {
        serde_json::from_value(json!({ "skinId": skin_id, "status": status })).unwrap()
    }

    fn tickets(message: Option<Value>) -> Vec<String> {
        let mut tickets: Vec<String> =
            serde_json::from_value(message.expect("it is connected")["tickets"].take()).unwrap();
        tickets.sort();
        tickets
    }

    #[tokio::test]
    async fn watches_everything_again_after_the_connection_was_lost() {
        let api = MockApi::start().await;
        let closed = watch::Sender::new(false);
        let watcher =
            SkinConversionWatcher::start(api.url("ws"), Arc::default(), closed.subscribe());
        let (first, second, gone) =
            (player(None, &[]).await, player(None, &[]).await, player(None, &[]).await);
        watcher.watch(1, "a".to_string(), &first);
        watcher.watch(2, "b".to_string(), &gone);
        let mut socket = api.websocket().await;
        assert_eq!(tickets(socket.receive().await), ["a", "b"]);
        // Tickets that come later are sent on their own
        watcher.watch(3, "c".to_string(), &second);
        assert_eq!(tickets(socket.receive().await), ["c"]);

        gone.disconnect("");
        socket.close(1001).await;
        let mut socket = api.websocket().await;
        assert_eq!(tickets(socket.receive().await), ["a", "c"]);
        let converted =
            |skin_id| json!({ "skinId": skin_id, "status": "converted", "skin": skin("java") });
        socket.send(json!({ "type": "state", "skins": [converted(1), converted(3)] })).await;
        assert_eq!(next_skins(&first).await, ["java"]);
        assert_eq!(next_skins(&second).await, ["java"]);

        // Nobody waits for anything anymore
        socket.close(1000).await;
        tokio::time::sleep(Duration::from_millis(1600)).await;
        assert!(!api.is_asked().await);
        assert_eq!(sent_skins(&gone), [""; 0]);
    }

    #[tokio::test]
    async fn rejected_skins_are_watched_again_later() {
        let mut watcher = Watcher::new(String::new(), Arc::default());
        let session = player(None, &[]).await;
        watcher.watch(1, "a".to_string(), Arc::downgrade(&session));
        watcher.run_due_tasks().await;
        assert_eq!(watcher.tickets_to_watch, ["a"], "more could come");
        watcher.flush_at = Some(Instant::now());
        watcher.run_due_tasks().await;
        assert!(watcher.tickets_to_watch.is_empty());

        watcher.on_status(status(1, "rejected"));
        watcher.on_status(status(2, "rejected"));
        assert_eq!(watcher.rewatch_at.len(), 1, "nobody waits for the second one");
        let next = watcher.next_task_at().unwrap();
        assert!(next > Instant::now() + REWATCH_AFTER - Duration::from_secs(5));
        watcher.rewatch_at[0].0 = Instant::now();
        watcher.run_due_tasks().await;
        assert_eq!(watcher.tickets_to_watch, ["a"]);
        assert_eq!(watcher.next_task_at(), watcher.flush_at);

        watcher.on_status(status(1, "pending"));
        assert_eq!(watcher.pending.len(), 1);
        for end in ["failed", "resubmit"] {
            watcher.watch(1, "a".to_string(), Arc::downgrade(&session));
            watcher.on_status(status(1, end));
            assert!(watcher.pending.is_empty(), "{end}");
        }
    }

    #[tokio::test]
    async fn takes_longer_to_connect_each_time_until_there_is_an_answer() {
        let mut watcher = Watcher::new(String::new(), Arc::default());
        let session = player(None, &[]).await;
        watcher.watch(1, "a".to_string(), Arc::downgrade(&session));
        let mut lose_connection = |answer: bool| {
            if answer {
                watcher.on_message(r#"{"type":"state","skins":[]}"#);
            }
            watcher.reconnect_at = None;
            let lost_at = Instant::now();
            watcher.on_closed();
            // The test itself takes a moment too
            (watcher.reconnect_at.unwrap() - lost_at).as_millis()
        };
        for delay in [1000, 2000, 4000, 8000, 16_000, 32_000, 60_000, 60_000] {
            let actual = lose_connection(false);
            assert!((delay..=delay * 3 / 2 + 50).contains(&actual), "{actual} instead of {delay}");
        }
        assert!(lose_connection(true) <= 1550);

        session.disconnect("");
        watcher.reconnect_at = None;
        watcher.on_closed();
        assert_eq!(watcher.reconnect_at, None);
    }
}
