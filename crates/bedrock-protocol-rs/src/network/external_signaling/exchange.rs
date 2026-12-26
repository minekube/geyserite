//! One request to a provider: signed, repeated while that helps, and over the live connection if
//! there is one.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderClient.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderClient.java

use std::sync::atomic::Ordering;
use std::time::Duration;

use rand::Rng;
use reqwest::Method;
use serde_json::{json, Value};

use super::client::Provider;
use super::contract::MAX_WHOLE;
use super::crypto::{Request, SIGNATURE};
use super::failure::{reason_of, Failure, Refusal};
use super::log::Operation;
use super::origin::is_loopback;
use super::profile::HostProfileSnapshot;
use super::unix_millis;
use super::websocket::MAX_FRAME;

const TIMEOUT: Duration = Duration::from_secs(15);
const ATTEMPTS: u32 = 3;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// A longer wait is left to whoever asked.
const MAX_WAIT: Duration = Duration::from_secs(10);
const MAX_BODY: usize = 65_536;
/// A clock that is off by less is left alone.
const CLOCK_TOLERANCE: u64 = 2000;
const CLOCK_WARNING: u64 = 10_000;
/// What the live connection carries as well.
const OVER_SOCKET: [&str; 5] = ["heartbeat", "outcomes", "rotate", "retire", "deregister"];
/// Names the operation in the saved state that went over the live connection without an answer. The
/// provider may have carried it out or not, so nothing else is signed before the registration was
/// recovered.
pub(super) const PENDING: &str = "pendingWebSocketOperation";

pub(super) type Headers = Vec<(&'static str, String)>;

/// What came back, however it was carried.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub provider_time: Option<String>,
    pub retry_after: Option<String>,
    pub body: String,
}

pub(super) struct Call<'a> {
    method: Method,
    path: String,
    /// The last part of the path of an operation.
    operation: &'a str,
    body: Option<String>,
    token: Option<String>,
    /// Names the operation through all its attempts, once it is signed.
    intent: Option<String>,
    /// What the body says about this host. The call ends once that changes.
    snapshot: Option<&'a HostProfileSnapshot>,
    timeout: Duration,
    attempts: u32,
}

impl<'a> Call<'a> {
    pub fn get(path: &str) -> Self {
        Self {
            method: Method::GET,
            path: path.to_owned(),
            operation: "",
            body: None,
            token: None,
            intent: None,
            snapshot: None,
            timeout: TIMEOUT,
            attempts: ATTEMPTS,
        }
    }

    pub fn post(operation: &'a str, body: &Value) -> Self {
        let path = format!("/v1/nxs/{operation}");
        Self { method: Method::POST, operation, body: Some(body.to_string()), ..Self::get(&path) }
    }

    pub fn authorized(self, token: Option<String>) -> Self {
        Self { token, ..self }
    }

    pub fn signed(self) -> Self {
        self.signed_as(new_intent())
    }

    pub fn signed_as(self, intent: String) -> Self {
        Self { intent: Some(intent), ..self }
    }

    pub fn about(self, snapshot: Option<&'a HostProfileSnapshot>) -> Self {
        Self { snapshot, ..self }
    }

    pub fn once_within(self, timeout: Duration) -> Self {
        Self { timeout, attempts: 1, ..self }
    }

    fn require_current(&self) -> Result<(), Failure> {
        Ok(self.snapshot.map_or(Ok(()), HostProfileSnapshot::require_current)?)
    }
}

pub(super) fn new_intent() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub(super) fn http_client(origin: &str) -> Result<reqwest::Client, String> {
    let mut builder =
        reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).connect_timeout(CONNECT_TIMEOUT);
    if is_loopback(origin) {
        builder = builder.no_proxy();
    }
    builder.build().map_err(|error| reason_of(&error))
}

impl Provider {
    /// Sends a request until it got an answer that will not change, and returns that.
    pub async fn exchange(&mut self, call: Call<'_>) -> Result<Value, Failure> {
        let signed = call.intent.is_some();
        if signed {
            self.require_resolved()?;
            let sequence = self.saved_number("sequence") + 1;
            self.state.insert("sequence".to_owned(), sequence.into());
            self.save().await?;
        }
        // Whether the provider may have done what was asked, although nobody said so
        let mut ambiguous = false;
        for attempt in 0..call.attempts {
            let is_last = attempt + 1 == call.attempts;
            let pause = Duration::from_millis(250 << attempt);
            call.require_current()?;
            let headers = match &call.intent {
                Some(intent) => self.signature(call.method.as_str(), &call.path, intent, call.body.as_deref()),
                None => Headers::new(),
            };
            let carried = self.over_socket(&call, &headers).await?;
            let over_socket = carried.is_some();
            ambiguous |= !over_socket && self.state.contains_key(PENDING);
            let reply = match carried {
                Some(reply) => reply,
                None => {
                    call.require_current()?;
                    match self.over_http(&call, headers).await {
                        Ok(reply) => reply,
                        Err(reason) if is_last => {
                            return Err(format!("Provider transport unavailable ({reason})").into());
                        }
                        Err(_) => {
                            ambiguous = true;
                            tokio::time::sleep(pause + jitter()).await;
                            continue;
                        }
                    }
                }
            };
            let received = unix_millis();
            if let Some(time) = reply.provider_time.as_deref().and_then(|time| time.trim().parse().ok()) {
                self.observe_clock(time, received);
            }

            let status = reply.status;
            if !ambiguous && (400..500).contains(&status) {
                self.clear_pending().await?;
            }
            ambiguous |= status >= 500;
            if !(200..300).contains(&status) {
                let refusal = Refusal::read(status, reply.retry_after.as_deref(), &reply.body);
                let wait = refusal.retry_after.map_or(pause, |wait| wait.max(pause));
                if matches!(status, 429 | 502 | 503 | 504) && !is_last && wait <= MAX_WAIT {
                    tokio::time::sleep(wait + jitter()).await;
                    continue;
                }
                if signed && refusal.code == "generation_fenced" {
                    self.relinquish(super::log::ProviderLog::replaced);
                } else if signed && refusal.code == "registration_gone" {
                    self.relinquish(|log| log.registration_gone(&refusal.to_string()));
                }
                return Err(Failure::Refused(refusal));
            }

            let result = serde_json::from_str(&reply.body).ok().filter(Value::is_object);
            let result: Value = result.ok_or("The signaling service's answer is not a JSON object")?;
            if let Some(time) = result["serverTime"].as_u64() {
                self.observe_clock(time, received);
            }
            if signed {
                self.used_socket = over_socket;
                self.clear_pending().await?;
            }
            if over_socket {
                self.log.recovered(Operation::WebSocket);
            }
            return Ok(result);
        }
        Err("Provider retry limit exceeded".into())
    }

    /// What proves that this host sent a request.
    pub(super) fn signature(&self, method: &str, path: &str, intent: &str, body: Option<&str>) -> Headers {
        let (instance, key) = (self.registration("instanceId"), self.registration("keyId"));
        let request = Request {
            audience: &self.config.origin,
            method,
            path,
            timestamp: unix_millis(),
            instance,
            key,
            intent,
            generation: self.saved_number("generation"),
            sequence: self.saved_number("sequence"),
            body: body.unwrap_or_default(),
        };
        vec![
            ("nxs-instance-id", instance.to_owned()),
            ("nxs-key-id", key.to_owned()),
            ("nxs-timestamp", request.timestamp.to_string()),
            ("nxs-signature-version", SIGNATURE.to_owned()),
            ("nxs-generation", request.generation.to_string()),
            ("nxs-sequence", request.sequence.to_string()),
            ("idempotency-key", intent.to_owned()),
            ("nxs-signature", self.key.sign(&request.payload())),
        ]
    }

    async fn over_http(&self, call: &Call<'_>, headers: Headers) -> Result<Reply, String> {
        #[cfg(test)]
        let _underway = super::tests::Underway::new();
        let url = format!("{}{}", self.config.origin, call.path);
        let mut request = self.http.request(call.method.clone(), url).timeout(call.timeout);
        request = request.header("accept", "application/json");
        if let Some(body) = &call.body {
            request = request.header("content-type", "application/json").body(body.clone());
        }
        if let Some(token) = &call.token {
            request = request.bearer_auth(token);
        }
        for (name, value) in headers {
            request = request.header(name, value);
        }
        let failed = |error: reqwest::Error| {
            let reason = reason_of(&error);
            if error.is_timeout() {
                "it took too long".to_owned()
            } else if reason.contains("proxy authorization required") {
                "the HTTP proxy requires a login (HTTP 407), which is not supported".to_owned()
            } else {
                reason
            }
        };
        let mut response = request.send().await.map_err(failed)?;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(failed)? {
            if body.len() + chunk.len() > MAX_BODY {
                return Err("the answer is too long".to_owned());
            }
            body.extend_from_slice(&chunk);
        }
        let header = |name| response.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_owned);
        Ok(Reply {
            status: response.status().as_u16(),
            provider_time: header("x-provider-time"),
            retry_after: header("retry-after"),
            body: String::from_utf8_lossy(&body).into_owned(),
        })
    }

    /// `None` when the request has to go over HTTPS: exactly as it is, since the provider tells by
    /// its name whether it did it already.
    async fn over_socket(&mut self, call: &Call<'_>, headers: &Headers) -> Result<Option<Reply>, Failure> {
        #[cfg(test)]
        let _underway = super::tests::Underway::new();
        let Some(intent) = call.intent.as_deref().filter(|_| OVER_SOCKET.contains(&call.operation)) else {
            return Ok(None);
        };
        if self.socket.is_none() {
            return Ok(None);
        }
        let signed: serde_json::Map<String, Value> =
            headers.iter().map(|(name, value)| ((*name).to_owned(), value.as_str().into())).collect();
        let body = call.body.as_deref();
        let frame = json!({"kind": "operation", "operation": call.operation, "headers": signed, "body": body});
        let frame = frame.to_string();
        if frame.len() > MAX_FRAME {
            return Ok(None);
        }
        let upgrade = self.upgrade_headers();
        let owner = self.owner();
        let socket = self.socket.as_mut().expect("it is there");
        match socket.open(&owner, upgrade).await {
            Ok(true) => {}
            Ok(false) => return Ok(None),
            Err(reason) => {
                self.log.failed(Operation::WebSocket, &reason);
                return Ok(None);
            }
        }
        call.require_current()?;
        self.state.insert(PENDING.to_owned(), intent.into());
        self.save().await?;
        if let Err(changed) = call.require_current() {
            self.clear_pending().await?; // Nothing was sent
            return Err(changed);
        }
        let socket = self.socket.as_mut().expect("it is still there");
        match socket.send(frame, intent, call.timeout).await {
            Ok(reply) => Ok(Some(reply)),
            Err(reason) => {
                self.log.failed(Operation::WebSocket, &reason);
                Ok(None)
            }
        }
    }

    /// Opening the live connection is signed as well.
    fn upgrade_headers(&self) -> Headers {
        let mut headers = self.signature("GET", super::websocket::PATH, &new_intent(), None);
        if self.assisting {
            headers.push(("nxs-assisted", "1".to_owned()));
        }
        headers
    }

    /// The registration a live connection belongs to.
    fn owner(&self) -> String {
        format!("{}:{}", self.registration("instanceId"), self.saved_number("generation"))
    }

    pub(super) fn require_resolved(&self) -> Result<(), Failure> {
        if self.state.contains_key(PENDING) {
            return Err("Unresolved provider operation; ordinary registration recovery required".into());
        }
        Ok(())
    }

    pub(super) async fn clear_pending(&mut self) -> Result<(), Failure> {
        let Some(pending) = self.state.remove(PENDING) else {
            return Ok(());
        };
        let saved = self.save().await;
        if saved.is_err() {
            self.state.insert(PENDING.to_owned(), pending);
        }
        saved
    }

    /// Compares the clock of the provider with the one of this machine, which signs every request.
    fn observe_clock(&mut self, provider: u64, own: u64) {
        if !(1..=MAX_WHOLE).contains(&provider) {
            return;
        }
        let mut offset = provider as i64 - own as i64;
        if offset.unsigned_abs() < CLOCK_TOLERANCE {
            offset = 0;
        }
        if offset.abs_diff(self.shared.clock_offset.load(Ordering::Relaxed)) < CLOCK_TOLERANCE {
            return;
        }
        self.shared.clock_offset.store(offset, Ordering::Relaxed);
        if offset.unsigned_abs() >= CLOCK_WARNING {
            // Said again only when the difference itself moves
            if offset.abs_diff(self.warned_offset) >= CLOCK_WARNING {
                self.warned_offset = offset;
                self.log.clock_skew(offset);
            }
        } else if self.warned_offset != 0 {
            self.warned_offset = 0;
            self.log.clock_in_step();
        }
    }
}

fn jitter() -> Duration {
    Duration::from_millis(rand::thread_rng().gen_range(0..100))
}
