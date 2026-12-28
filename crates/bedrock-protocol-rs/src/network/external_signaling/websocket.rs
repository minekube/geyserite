//! The live connection to a provider, over which it can ask this host to help a player connect.
//!
//! It carries the same signed operations as HTTPS does, and whatever goes wrong here is repeated
//! there.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderWebSocket.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderWebSocket.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/control/JdkWebSocketTransport.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/control/JdkWebSocketTransport.java

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use rand::Rng;
use serde::Deserialize;
use serde_json::json;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinSet;
use tokio::time::{timeout, Instant, MissedTickBehavior};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::control::AssistedJoin;
use super::crypto::PROTOCOL;
use super::diagnostics::MAX_ATTEMPT;
use super::exchange::{Headers, Reply};
use super::failure::reason_of;
use super::helper::{Help, Helper};
use super::unix_millis;

pub(super) const PATH: &str = "/v1/nxs/control";
/// The longest message in either direction.
pub(super) const MAX_FRAME: usize = 524_288;
/// The default of 128 KiB would stay for as long as the connection. Longer messages are read in several parts.
const READ_BUFFER: usize = 4 * 1024;
const MAX_REPLY_BODY: usize = 65_536;
const MAX_REPLY_HEADERS: usize = 32;
const TIMEOUT: Duration = Duration::from_secs(10);
const PING_INTERVAL: Duration = Duration::from_secs(20);
/// Players this host is asked to help at once.
const MAX_HELPED: usize = 32;
/// The most a provider lets a player wait.
const MAX_PLAYER_WAIT: Duration = Duration::from_secs(30);

/// Opens the connection when it is needed, and not too often.
pub(super) struct Socket {
    url: String,
    helper: Arc<Helper>,
    open: Option<Open>,
    backoff: Arc<Mutex<Backoff>>,
}

struct Open {
    /// The registration this was opened for.
    owner: String,
    operations: mpsc::Sender<Operation>,
    /// Closes the connection once this is dropped.
    _task: JoinSet<()>,
}

struct Operation {
    frame: String,
    /// The answer names it again.
    id: String,
    answer: oneshot::Sender<Reply>,
}

#[derive(Default)]
struct Backoff {
    failures: u32,
    until: Option<Instant>,
}

impl Backoff {
    fn fail(&mut self) {
        let wait = (Duration::from_millis(500) * 2u32.pow(self.failures.min(6))).min(Duration::from_secs(30));
        self.failures += 1;
        self.until = Some(Instant::now() + wait + rand::thread_rng().gen_range(Duration::ZERO..wait));
    }
}

fn lock(backoff: &Mutex<Backoff>) -> std::sync::MutexGuard<'_, Backoff> {
    backoff.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Socket {
    pub fn new(origin: &str, helper: Helper) -> Self {
        // Turns http into ws and https into wss
        let url = format!("ws{}{PATH}", origin.trim_start_matches("http"));
        Self { url, helper: Arc::new(helper), open: None, backoff: Arc::default() }
    }

    /// Makes sure that a connection for this registration is open. `false` while it is too early to
    /// try again.
    pub async fn open(&mut self, owner: &str, headers: Headers) -> Result<bool, String> {
        if self.open.as_ref().is_some_and(|open| open.owner == owner && !open.operations.is_closed()) {
            return Ok(true);
        }
        self.open = None;
        if lock(&self.backoff).until.is_some_and(|until| Instant::now() < until) {
            return Ok(false);
        }
        let connecting = timeout(TIMEOUT, connect(&self.url, headers));
        let socket = match connecting.await.unwrap_or_else(|_| Err("it took too long to connect".to_owned())) {
            Ok(socket) => socket,
            Err(reason) => {
                lock(&self.backoff).fail();
                return Err(reason);
            }
        };
        let (operations, asked) = mpsc::channel(1);
        let connection =
            Connection { socket, owner: owner.to_owned(), helper: self.helper.clone(), helping: JoinSet::new() };
        let backoff = self.backoff.clone();
        let mut task = JoinSet::new();
        task.spawn(connection.run(asked, backoff));
        self.open = Some(Open { owner: owner.to_owned(), operations, _task: task });
        Ok(true)
    }

    /// Sends one operation and waits for its answer. Whatever fails here ends the connection.
    pub async fn send(&mut self, frame: String, id: &str, within: Duration) -> Result<Reply, String> {
        const LOST: &str = "it was closed";
        let open = self.open.as_ref().ok_or(LOST)?;
        let (answer, answered) = oneshot::channel();
        let operation = Operation { frame, id: id.to_owned(), answer };
        open.operations.send(operation).await.map_err(|_| LOST)?;
        match timeout(within, answered).await {
            Ok(Ok(reply)) => {
                lock(&self.backoff).failures = 0;
                Ok(reply)
            }
            // The connection counted its end as a failure already
            Ok(Err(_)) => Err(LOST.to_owned()),
            Err(_) => {
                self.open = None;
                lock(&self.backoff).fail();
                Err("it took too long to answer".to_owned())
            }
        }
    }
}

type Stream = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn connect(url: &str, headers: Headers) -> Result<Stream, String> {
    let mut request = url.into_client_request().map_err(|error| reason_of(&error))?;
    let header = |value: &str| HeaderValue::from_str(value).map_err(|error| reason_of(&error));
    request.headers_mut().insert("sec-websocket-protocol", header(PROTOCOL)?);
    for (name, value) in headers {
        request.headers_mut().insert(name, header(&value)?);
    }
    let limits = WebSocketConfig::default()
        .max_message_size(Some(MAX_FRAME))
        .max_frame_size(Some(MAX_FRAME))
        .read_buffer_size(READ_BUFFER);
    let connected = tokio_tungstenite::connect_async_with_config(request, Some(limits), true).await;
    connected.map(|(socket, _)| socket).map_err(|error| reason_of(&error))
}

/// One player or check this host was asked to help, once that is done.
struct Helped {
    join: AssistedJoin,
    until: Instant,
    help: Help,
}

struct Connection {
    socket: Stream,
    owner: String,
    helper: Arc<Helper>,
    helping: JoinSet<Helped>,
}

impl Connection {
    async fn run(mut self, mut operations: mpsc::Receiver<Operation>, backoff: Arc<Mutex<Backoff>>) {
        let mut asked = None;
        if self.serve(&mut operations, &mut asked).await.is_err() {
            // Before whoever waits hears about it
            lock(&backoff).fail();
        }
    }

    /// Runs until the connection is lost. Without an error, nobody needs it anymore.
    async fn serve(
        &mut self,
        operations: &mut mpsc::Receiver<Operation>,
        asked: &mut Option<Operation>,
    ) -> Result<(), String> {
        let mut ping = tokio::time::interval_at(Instant::now() + PING_INTERVAL, PING_INTERVAL);
        // A machine that slept has to leave time for an answer
        ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut pinged = false;
        loop {
            tokio::select! {
                operation = operations.recv() => {
                    let Some(mut operation) = operation else {
                        return Ok(());
                    };
                    let frame = std::mem::take(&mut operation.frame);
                    *asked = Some(operation);
                    self.write(frame).await?;
                }
                message = self.socket.next() => match message {
                    Some(Ok(Message::Text(text))) if text == "pong" => pinged = false,
                    Some(Ok(Message::Text(text))) => self.receive(&text, asked)?,
                    Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {}
                    Some(Ok(Message::Binary(_))) => return Err("it sent something else than text".to_owned()),
                    Some(Ok(Message::Close(_))) | None => return Err("it was closed".to_owned()),
                    Some(Err(error)) => return Err(reason_of(&error)),
                },
                Some(helped) = self.helping.join_next() => {
                    if let Ok(helped) = helped {
                        self.answer(helped).await?;
                    }
                }
                _ = ping.tick() => {
                    if pinged {
                        return Err("it does not answer".to_owned());
                    }
                    pinged = true;
                    self.write("ping".to_owned()).await?;
                }
            }
        }
    }

    async fn write(&mut self, text: String) -> Result<(), String> {
        let sent = timeout(TIMEOUT, self.socket.send(Message::text(text))).await;
        sent.map_err(|_| "it takes nothing")?.map_err(|error| reason_of(&error))
    }

    fn receive(&mut self, text: &str, asked: &mut Option<Operation>) -> Result<(), String> {
        #[derive(Deserialize)]
        struct Kind {
            kind: String,
        }
        let Kind { kind } = serde_json::from_str(text).map_err(|_| "it sent something without a kind")?;
        match kind.as_str() {
            "assisted-join" => self.help(AssistedJoin::read(text)?),
            "response" => {
                let (id, reply) = read_response(text)?;
                let operation = asked.take_if(|operation| operation.id == id);
                let operation = operation.ok_or("it answered something nobody asked")?;
                let _ = operation.answer.send(reply);
                Ok(())
            }
            // Later kinds are for hosts that know them
            _ => Ok(()),
        }
    }

    fn help(&mut self, join: AssistedJoin) -> Result<(), String> {
        let wait = Duration::from_millis(join.expires_at.saturating_sub(unix_millis()));
        let longest = if join.is_diagnostic() { MAX_ATTEMPT } else { MAX_PLAYER_WAIT };
        if self.owner != format!("{}:{}", join.instance_id, join.generation) {
            return Err("Assisted owner mismatch".to_owned());
        }
        if wait.is_zero() || wait > longest || self.helping.len() >= MAX_HELPED {
            return Err("Assisted joins unavailable".to_owned());
        }
        let until = Instant::now() + wait;
        let helper = self.helper.clone();
        self.helping.spawn(async move {
            let help = tokio::time::timeout_at(until, helper.help(&join)).await;
            Helped { join, until, help: help.unwrap_or_else(|_| Err("Assisted deadline".to_owned())) }
        });
        Ok(())
    }

    async fn answer(&mut self, Helped { join, until, help }: Helped) -> Result<(), String> {
        let is_waiting = Instant::now() < until && unix_millis() < join.expires_at;
        let help = help.and_then(|(answer, is_current)| match is_waiting && is_current() {
            true => Ok(answer),
            false => Err("Assisted authority expired".to_owned()),
        });
        let mut result = json!({"kind": "assisted-join-result", "id": join.id, "accepted": help.is_ok()});
        match help {
            Ok(answer) => result["answer"] = answer.into(),
            Err(reason) => self.helper.failed(&join, &reason),
        }
        if !is_waiting {
            return Ok(());
        }
        self.write(result.to_string()).await
    }
}

/// The id of the operation, and the answer as HTTPS would have brought it.
fn read_response(text: &str) -> Result<(String, Reply), String> {
    #[derive(Deserialize)]
    struct Response {
        id: String,
        status: u16,
        headers: HashMap<String, String>,
        body: String,
    }
    let invalid = || "it sent an invalid answer".to_owned();
    let response: Response = serde_json::from_str(text).map_err(|_| invalid())?;
    let is_id = (16..=128).contains(&response.id.len())
        && response.id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b));
    let is_token = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+.^_`|~-".contains(&b);
    let is_header = |(name, value): (&String, &String)| {
        (1..=128).contains(&name.len())
            && name.bytes().all(is_token)
            && value.chars().count() <= 1024
            && !value.contains(|c: char| c.is_ascii_control())
    };
    let count = response.headers.len();
    let valid = is_id
        && (200..600).contains(&response.status)
        && count <= MAX_REPLY_HEADERS
        && response.headers.iter().all(is_header)
        && response.body.len() <= MAX_REPLY_BODY;
    let mut headers: HashMap<String, String> =
        response.headers.into_iter().map(|(name, value)| (name.to_ascii_lowercase(), value)).collect();
    if !valid || headers.len() != count {
        return Err(invalid());
    }
    let reply = Reply {
        status: response.status,
        provider_time: headers.remove("x-provider-time"),
        retry_after: headers.remove("retry-after"),
        body: response.body,
    };
    Ok((response.id, reply))
}

/// Ported from: org/cloudburstmc/netty/signaling/ProviderWebSocketTest.java
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_as_strict_as_its_envelope() {
        let response = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut response = json!({
                "kind": "response",
                "id": "0123456789abcdef",
                "status": 429,
                "headers": {"Content-Type": "application/json", "Retry-After": "3", "X-Provider-Time": "7"},
                "body": "{}",
                "later": {"more": 1}
            });
            change(&mut response);
            read_response(&response.to_string())
        };
        let reply = Reply {
            status: 429,
            provider_time: Some("7".to_owned()),
            retry_after: Some("3".to_owned()),
            body: "{}".to_owned(),
        };
        assert_eq!(response(&|_| {}), Ok(("0123456789abcdef".to_owned(), reply)));
        let changes: [&dyn Fn(&mut serde_json::Value); 10] = [
            &|response| response["id"] = "short".into(),
            &|response| response["id"] = "0123456789abcde/".into(),
            &|response| response["status"] = 199.into(),
            &|response| response["status"] = 200.5.into(),
            &|response| response["body"] = json!({}),
            &|response| response["body"] = "x".repeat(MAX_REPLY_BODY + 1).into(),
            &|response| response["headers"]["content-type"] = "text/plain".into(),
            &|response| response["headers"]["two words"] = "".into(),
            &|response| response["headers"]["x"] = "a\nb".into(),
            &|response| {
                let headers: HashMap<String, &str> = (0..33).map(|n| (n.to_string(), "")).collect();
                response["headers"] = json!(headers);
            },
        ];
        for (index, change) in changes.iter().enumerate() {
            assert!(response(change).is_err(), "{index}");
        }
        assert!(read_response(
            r#"{"id":"0123456789abcdef","id":"0123456789abcdef","status":200,"headers":{},"body":""}"#
        )
        .is_err());
    }
}
