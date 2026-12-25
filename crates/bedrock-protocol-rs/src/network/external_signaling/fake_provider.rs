//! A provider on this machine, which checks every signature and has no players of its own.
//!
//! Ported from: org/cloudburstmc/netty/signaling/IndependentProviderStub.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/test/java/org/cloudburstmc/netty/signaling/IndependentProviderStub.java

use std::collections::HashMap;
use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};

use bytes::Bytes;
use futures::{SinkExt, StreamExt};
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use serde_json::{json, Map, Value};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::Role;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;

use super::admission::AdmissionKey;
use super::contract::REGISTRATION;
use super::crypto::{self, context_digest, digest, meets_difficulty, proof, PROTOCOL, SIGNATURE};
use super::exchange::Reply;
use super::issuing::TestKey;
use super::unix_millis;
use super::websocket::PATH;
use crate::network::nethernet::IdentityPublicKey;

pub const TOKEN: &str = "independent-provider-token";
pub const INSTANCE: &str = "example-machine-1";
const SECRET: &str = "LYDph--S9dykiRFwmo5VAzY5GO_QGapcKQ4luEgrCRM";

type Headers = HashMap<String, String>;
type Hook = Box<dyn FnMut(&mut State) + Send>;

/// What a test makes the provider do, and what it saw.
#[derive(Default)]
pub struct State {
    pub origin: String,
    /// How far its clock is ahead.
    pub clock_offset: i64,
    pub challenge_lifetime: u64,
    pub extensions: Option<Value>,
    /// The mode of every new challenge, instead of the one that fits.
    pub mode: Option<&'static str>,
    /// Whether the token is for joining a service that exists.
    pub attaches: bool,
    /// Registers hosts without an address of their own.
    pub pool_only: bool,
    pub breaks_keys: bool,
    pub loses_completion: bool,
    pub has_operator_actions: bool,
    /// When to come back. 0 leaves that to the discovery document.
    pub check_in: u64,
    /// Answers the next heartbeat as if it never got a profile.
    pub forgets_profile: bool,
    pub retirements: Option<Value>,
    /// Refuses an operation: how often, and with what.
    pub refusals: HashMap<&'static str, (u32, Reply)>,
    /// Runs after a heartbeat took effect, before its answer is sent.
    pub on_heartbeat: Option<Hook>,

    pub upgrade_refused: bool,
    /// Closes the live connection instead of answering this operation.
    pub drops_reply_to: Option<&'static str>,
    /// Sent once instead of an answer.
    pub broken_reply: Option<String>,
    /// Sent before each answer.
    pub before_reply: Option<String>,
    pub reply_headers: Map<String, Value>,
    /// What it says about an operation that is repeated.
    pub about_repeated: Option<Reply>,

    /// How often anything connected to it.
    pub connections: usize,
    /// Every operation, with whether it came over the live connection.
    pub operations: Vec<(String, bool)>,
    pub heartbeats: Vec<Value>,
    pub last_profile: Value,
    pub events: Vec<Value>,
    pub registrations: usize,
    pub difficulty: Option<u64>,
    pub authorization: Option<String>,
    pub generation: u64,
    pub registration: Option<Value>,
    pub profile_revision: u32,
    pub stale_signatures: usize,
    pub operator_requests: usize,
    pub upgrades: usize,
    /// The generation of each live connection.
    pub connected: Vec<u64>,
    pub repeated: usize,
    /// What the host said without being asked by an operation.
    pub said: Vec<Value>,

    sequence: u64,
    challenges: HashMap<String, Value>,
    keys: HashMap<String, Value>,
    first_challenge: String,
    key_request: Option<(String, String)>,
    epoch: u32,
    /// Everything it did over the live connection, with the request.
    done: HashMap<String, (Headers, String, Reply)>,
    socket: Option<mpsc::UnboundedSender<Message>>,
}

fn reply(status: u16, body: Value) -> Reply {
    Reply { status, body: body.to_string(), ..Reply::default() }
}

fn refused(status: u16, code: &str) -> Reply {
    reply(status, json!({"code": code}))
}

impl State {
    fn now(&self) -> u64 {
        unix_millis().saturating_add_signed(self.clock_offset)
    }

    /// Refuses an operation `times` times.
    pub fn refuse(&mut self, operation: &'static str, times: u32, status: u16, body: Value, retry_after: Option<&str>) {
        let refusal = Reply { retry_after: retry_after.map(str::to_owned), ..reply(status, body) };
        self.refusals.insert(operation, (times, refusal));
    }

    /// How often an operation was asked for.
    pub fn count(&self, operation: &str) -> usize {
        self.operations.iter().filter(|(seen, _)| seen == operation).count()
    }

    pub fn last_heartbeat(&self) -> &Value {
        self.heartbeats.last().expect("a heartbeat")
    }

    /// Sends something over the live connection.
    pub fn push(&self, message: &Value) {
        let socket = self.socket.as_ref().expect("a live connection");
        socket.send(Message::Text(message.to_string())).expect("it is open");
    }

    fn key(&self, id: String) -> Value {
        let secret = if self.breaks_keys { "too short" } else { SECRET };
        json!({"keyId": id, "secret": secret})
    }

    /// `None` closes the connection without an answer.
    fn answer(&mut self, method: &str, path: &str, headers: &Headers, body: &str, live: bool) -> Option<Reply> {
        if path == "/.well-known/nethernet-external-signaling" {
            let mut discovery = json!({
                "provider": self.origin,
                "protocols": [PROTOCOL],
                "signatures": [SIGNATURE],
                "limits": {"heartbeatIntervalMs": 1000},
                "authorization": {"schemes": ["anonymous-proof-of-work", "bearer-token"]}
            });
            self.extend(&mut discovery);
            return Some(reply(200, discovery));
        }
        let operation = path.strip_prefix("/v1/nxs/").unwrap_or_default();
        self.operations.push((operation.to_owned(), live));
        let intent = headers.get("idempotency-key").cloned();
        if let Some((sent, sent_body, done)) = intent.as_ref().and_then(|intent| self.done.get(intent)) {
            // Whoever repeats an operation over HTTPS sends exactly what was signed before
            assert_eq!(sent_body, body);
            if self.repeated == 0 {
                assert!(sent.iter().all(|(name, value)| headers.get(name) == Some(value)));
            }
            self.repeated += 1;
            let done = Reply { status: done.status, body: done.body.clone(), ..Reply::default() };
            return Some(self.about_repeated.clone().unwrap_or(done));
        }
        let request: Value = serde_json::from_str(body).unwrap_or_default();
        let recovers = operation == "register" && request.get("registrationId").is_some();
        if let Some((times, refusal)) = self.refusals.get_mut(operation).filter(|_| !recovers) {
            if *times > 0 {
                *times -= 1;
                return Some(refusal.clone());
            }
        }
        let answer = match operation {
            "register" => self.register(&request, headers),
            "complete" => match self.complete(&request) {
                Ok(_) if std::mem::take(&mut self.loses_completion) => return None,
                completed => completed,
            },
            _ => self
                .authenticate(method, path, headers, body)
                .and_then(|()| self.operate(operation, &request, headers)),
        };
        let answer = answer.map_or_else(|refusal| refusal, |answer| reply(200, answer));
        if let Some(intent) = intent.filter(|_| live) {
            self.done.insert(intent, (headers.clone(), body.to_owned(), answer.clone()));
        }
        if operation == "heartbeat" && answer.status == 200 {
            if let Some(mut hook) = self.on_heartbeat.take() {
                hook(self);
                self.on_heartbeat.get_or_insert(hook);
            }
        }
        Some(answer)
    }

    fn extend(&self, document: &mut Value) {
        if let Some(extensions) = &self.extensions {
            document["extensions"] = extensions.clone();
        }
    }

    fn register(&mut self, request: &Value, headers: &Headers) -> Result<Value, Reply> {
        assert_eq!(request["protocol"], PROTOCOL);
        let recovered = match request.get("registrationId") {
            None => None,
            Some(id) => {
                // A lost completion recovers by the challenge that created the registration
                let known = self.registration.as_ref();
                let known = known.filter(|known| known["registrationId"] == *id || *id == self.first_challenge);
                Some(known.ok_or_else(|| refused(403, "recovery_unavailable"))?.clone())
            }
        };
        let has_token = recovered.is_none() && headers.contains_key("authorization");
        if has_token {
            self.authorization = headers.get("authorization").cloned();
            if self.authorization.as_deref() != Some(&format!("Bearer {TOKEN}")) {
                return Err(refused(401, "invalid_bearer_token"));
            }
        }
        let mode = match &recovered {
            Some(_) => "recover",
            None if self.mode.is_some() => self.mode.expect("it is some"),
            None if has_token && self.attaches => "attach-instance",
            None => "new-service",
        };
        let context = json!({
            "mode": mode,
            "label": request["label"].as_str().unwrap_or_default(),
            "authorizationId": if has_token { "independent-authority" } else { "" },
            "serviceId": "",
            "registrationId": recovered.as_ref().map_or("", |known| known["registrationId"].as_str().unwrap())
        });
        let key = match &recovered {
            Some(known) => self.keys[known["keyId"].as_str().unwrap()].clone(),
            None => request["publicKeyJwk"].clone(),
        };
        let difficulty = if recovered.is_some() || has_token { 0 } else { 2 };
        self.difficulty = Some(difficulty);
        let id = uuid::Uuid::new_v4().to_string();
        let mut challenge = json!({
            "protocol": PROTOCOL,
            "signature": SIGNATURE,
            "challengeId": id,
            "audience": self.origin,
            "nonce": uuid::Uuid::new_v4().to_string(),
            "thumbprint": crypto::thumbprint(&key),
            "expiresAt": self.now() + self.challenge_lifetime,
            "serverTime": self.now(),
            "contextDigest": context_digest(&context),
            "context": context,
            "pow": {"difficulty": difficulty}
        });
        if has_token {
            challenge["authorization"] = json!({"scheme": "bearer-token", "reference": "independent-authority"});
        }
        self.challenges.insert(id.clone(), challenge.clone());
        self.keys.insert(id, key);
        Ok(challenge)
    }

    fn complete(&mut self, request: &Value) -> Result<Value, Reply> {
        let text = |field: &str| request[field].as_str().unwrap();
        let id = text("challengeId");
        let challenge = self.challenges.get(id).ok_or_else(|| refused(409, "recovery_required"))?;
        let payload = proof(challenge, text("proofNonce"), text("idempotencyKey"));
        let difficulty = challenge["pow"]["difficulty"].as_u64().unwrap();
        if !crypto::verify(&self.keys[id], text("signature"), &payload)
            || !meets_difficulty(&digest(&payload), difficulty)
        {
            return Err(refused(401, "proof_invalid"));
        }
        let recovers = challenge["context"]["mode"] == "recover";
        self.challenges.remove(id);
        self.generation += 1;
        self.sequence = 0;
        self.profile_revision = 0;
        if recovers {
            let known = self.registration.as_mut().expect("it was there for the challenge");
            known["leaseGeneration"] = self.generation.into();
            let mut known = known.clone();
            if self.pool_only {
                let members = known.as_object_mut().unwrap();
                members.remove("serviceId");
                members.remove("publicAddress");
            }
            return Ok(known);
        }
        if self.registration.is_some() {
            return Err(refused(409, "already_registered"));
        }
        self.registrations += 1;
        self.first_challenge = id.to_owned();
        self.keys.insert("example-key-1".to_owned(), self.keys[id].clone());
        let mut registration = json!({
            "protocol": PROTOCOL,
            "provider": self.origin,
            "registrationId": format!("example-registration-{}", self.registrations),
            "instanceId": INSTANCE,
            "keyId": "example-key-1",
            "leaseGeneration": self.generation
        });
        assert!(REGISTRATION.iter().all(|field| registration.get(field).is_some()));
        if !self.pool_only {
            registration["serviceId"] = "example-service-1".into();
            registration["publicAddress"] = "https://play.example.invalid".into();
        }
        self.extend(&mut registration);
        self.registration = Some(registration.clone());
        self.epoch = 1;
        registration["admissionKey"] = self.key("T001".to_owned());
        if self.has_operator_actions {
            registration["operatorAction"] = self.operator_action("first");
        }
        Ok(registration)
    }

    fn operator_action(&self, name: &str) -> Value {
        json!({
            "url": format!("https://panel.example/claim/{name}"),
            "text": "Claim this server.",
            "expiresAt": self.now() + 60_000
        })
    }

    fn signed_by(&self, method: &str, path: &str, headers: &Headers, body: &str) -> Option<bool> {
        let text = |name: &str| headers.get(name).map(String::as_str);
        let number = |name: &str| text(name)?.parse::<u64>().ok();
        let request = crypto::Request {
            audience: &self.origin,
            method,
            path,
            timestamp: number("nxs-timestamp")?,
            instance: text("nxs-instance-id")?,
            key: text("nxs-key-id")?,
            intent: text("idempotency-key")?,
            generation: number("nxs-generation")?,
            sequence: number("nxs-sequence")?,
            body,
        };
        let key = self.keys.get(request.key)?;
        let fits = text("nxs-signature-version")? == SIGNATURE && request.instance == INSTANCE;
        Some(fits && crypto::verify(key, text("nxs-signature")?, &request.payload()))
    }

    fn authenticate(&mut self, method: &str, path: &str, headers: &Headers, body: &str) -> Result<(), Reply> {
        let number = |name: &str| headers.get(name).and_then(|value| value.parse::<u64>().ok()).unwrap_or(0);
        if number("nxs-generation") < self.generation {
            return Err(refused(409, "generation_fenced"));
        }
        if self.now().abs_diff(number("nxs-timestamp")) > 60_000 {
            self.stale_signatures += 1;
            let time = Some(self.now().to_string());
            return Err(Reply { provider_time: time, ..refused(401, "stale_provider_signature") });
        }
        let sequence = number("nxs-sequence");
        let is_next = number("nxs-generation") == self.generation && sequence > self.sequence;
        if !is_next || self.signed_by(method, path, headers, body) != Some(true) {
            return Err(refused(401, "signature_invalid"));
        }
        self.sequence = sequence;
        Ok(())
    }

    fn operate(&mut self, operation: &str, request: &Value, headers: &Headers) -> Result<Value, Reply> {
        match operation {
            "heartbeat" => self.heartbeat(request),
            "operator-action" => {
                self.operator_requests += 1;
                Ok(json!({"operatorAction": self.operator_action(&self.operator_requests.to_string())}))
            }
            "deregister" => Ok(json!({})),
            "outcomes" => {
                self.events.extend(request["events"].as_array().unwrap().iter().cloned());
                Ok(json!({}))
            }
            "rotate" => {
                let new = &request["publicKeyJwk"];
                let payload = json!([
                    PROTOCOL,
                    "rotate",
                    self.origin,
                    INSTANCE,
                    headers["nxs-key-id"],
                    crypto::thumbprint(new),
                    self.generation,
                    headers["idempotency-key"]
                ]);
                if !crypto::verify(new, request["proof"].as_str().unwrap(), &payload.to_string()) {
                    return Err(refused(401, "replacement_proof_invalid"));
                }
                let id = format!("example-key-{}", self.keys.len());
                self.keys.insert(id.clone(), new.clone());
                self.registration.as_mut().unwrap()["keyId"] = id.as_str().into();
                Ok(json!({"keyId": id}))
            }
            "retire" => {
                self.keys.remove(request["keyId"].as_str().unwrap());
                Ok(json!({}))
            }
            _ => Err(refused(422, "unknown_operation")),
        }
    }

    fn heartbeat(&mut self, request: &Value) -> Result<Value, Reply> {
        self.heartbeats.push(request.clone());
        let mut answer = json!({"serverTime": self.now()});
        if let Some(profile) = request.get("hostProfile") {
            let names_key = request["installedAdmissionKeyIds"]
                .as_array()
                .is_some_and(|installed| installed.contains(&profile["admissionKeyId"]));
            if !names_key || profile["statelessAdmission"]["capability"] != "nethernet.stateless-admission.v1" {
                return Err(refused(400, "invalid_host_profile"));
            }
            self.last_profile = profile.clone();
            self.profile_revision += 1;
        }
        if let Some(wanted) = request["admissionKeyRequestId"].as_str() {
            if self.key_request.as_ref().map(|(id, _)| id.as_str()) != Some(wanted) {
                self.epoch += 1;
                let id = format!("T{:03}", self.epoch);
                answer["admissionKey"] = self.key(id.clone());
                self.key_request = Some((wanted.to_owned(), id));
            }
            let (id, key) = self.key_request.as_ref().unwrap();
            answer["admissionKeyRequest"] = json!({"id": id, "keyId": key});
        }
        if let Some(retirements) = &self.retirements {
            answer["admissionKeyRetirements"] = retirements.clone();
        }
        let forgets = request.get("hostProfile").is_none() && std::mem::take(&mut self.forgets_profile);
        let revision = format!("example-profile-{}", self.profile_revision);
        answer["hostProfileRevision"] = if forgets { Value::Null } else { revision.into() };
        answer["routable"] = (self.profile_revision > 0 && request["acceptingPlayers"] == true).into();
        self.extend(&mut answer);
        if self.has_operator_actions {
            answer["operatorActionAvailable"] = true.into();
        }
        if self.check_in > 0 {
            answer["checkIn"] = json!({
                "afterMillis": self.check_in,
                "leaseMillis": self.check_in + 30_000,
                "minUpdateIntervalMillis": 1000
            });
        }
        Ok(answer)
    }

    /// What it sends back over the live connection. `None` closes that.
    fn hear(&mut self, text: &str) -> Option<Vec<String>> {
        if text == "ping" {
            return Some(vec!["pong".to_owned()]);
        }
        let message: Value = serde_json::from_str(text).unwrap();
        if message["kind"] != "operation" {
            self.said.push(message);
            return Some(Vec::new());
        }
        let operation = message["operation"].as_str().unwrap();
        let headers = message["headers"].as_object().unwrap();
        let headers: Headers =
            headers.iter().map(|(name, value)| (name.clone(), value.as_str().unwrap().to_owned())).collect();
        let path = format!("/v1/nxs/{operation}");
        let done = self.answer("POST", &path, &headers, message["body"].as_str().unwrap(), true)?;
        if self.drops_reply_to == Some(operation) {
            self.drops_reply_to = None;
            return None;
        }
        if let Some(broken) = self.broken_reply.take() {
            return Some(vec![broken]);
        }
        let mut reply_headers = self.reply_headers.clone();
        if let Some(time) = done.provider_time {
            reply_headers.insert("x-provider-time".to_owned(), time.into());
        }
        let answer = json!({
            "kind": "response",
            "id": headers["idempotency-key"],
            "status": done.status,
            "headers": reply_headers,
            "body": done.body
        });
        Some(self.before_reply.clone().into_iter().chain([answer.to_string()]).collect())
    }
}

/// Runs until it is dropped.
pub struct FakeProvider {
    pub origin: String,
    state: Arc<Mutex<State>>,
    _serving: JoinSet<()>,
}

impl FakeProvider {
    pub async fn start() -> Self {
        Self::start_at("127.0.0.1:0").await
    }

    pub async fn start_at(address: &str) -> Self {
        let listener = TcpListener::bind(address).await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let state = State { origin: origin.clone(), challenge_lifetime: 60_000, ..State::default() };
        let state = Arc::new(Mutex::new(state));
        let mut serving = JoinSet::new();
        serving.spawn(serve(listener, state.clone()));
        Self { origin, state, _serving: serving }
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// Lets a player in, whose offer never reaches the host.
    pub fn answer(&self, offer: &str, login: IdentityPublicKey) -> String {
        let state = self.state();
        let profile = &state.last_profile;
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        let key = AdmissionKey {
            id: text(&profile["admissionKeyId"]),
            secret: SECRET.to_owned(),
            retire_after: u64::MAX,
        };
        let candidates = profile["candidates"].as_array().unwrap().iter();
        let endpoints: Vec<SocketAddr> = candidates
            .map(|candidate| {
                let port = candidate["port"].as_u64().unwrap() as u16;
                SocketAddr::new(candidate["address"].as_str().unwrap().parse().unwrap(), port)
            })
            .collect();
        let incarnation = text(&profile["statelessAdmission"]["incarnation"]);
        TestKey(key).answer_for(&incarnation, &text(&profile["dtlsFingerprint"]), &endpoints, offer, login, 30_000)
    }
}

async fn serve(listener: TcpListener, state: Arc<Mutex<State>>) {
    let mut connections = JoinSet::new();
    while let Ok((stream, _)) = listener.accept().await {
        state.lock().unwrap().connections += 1;
        let state = state.clone();
        connections.spawn(async move {
            let service = hyper::service::service_fn(|request| handle(request, state.clone()));
            let connection = hyper::server::conn::http1::Builder::new().serve_connection(TokioIo::new(stream), service);
            let _ = connection.with_upgrades().await;
        });
    }
}

async fn handle(mut request: Request<Incoming>, state: Arc<Mutex<State>>) -> io::Result<Response<Full<Bytes>>> {
    let headers: Headers = request
        .headers()
        .iter()
        .map(|(name, value)| (name.as_str().to_owned(), value.to_str().unwrap().to_owned()))
        .collect();
    if request.uri().path() == PATH {
        let mut locked = state.lock().unwrap();
        locked.upgrades += 1;
        if locked.upgrade_refused {
            return Ok(Response::builder().status(403).body(Full::default()).unwrap());
        }
        assert_eq!(headers["sec-websocket-protocol"], PROTOCOL);
        assert_eq!(locked.signed_by("GET", PATH, &headers, ""), Some(true));
        locked.connected.push(headers["nxs-generation"].parse().unwrap());
        drop(locked);
        let upgrade = hyper::upgrade::on(&mut request);
        tokio::spawn(async move {
            let stream = TokioIo::new(upgrade.await.unwrap());
            talk(WebSocketStream::from_raw_socket(stream, Role::Server, None).await, state).await;
        });
        return Ok(Response::builder()
            .status(101)
            .header("connection", "upgrade")
            .header("upgrade", "websocket")
            .header("sec-websocket-protocol", PROTOCOL)
            .header("sec-websocket-accept", derive_accept_key(headers["sec-websocket-key"].as_bytes()))
            .body(Full::default())
            .unwrap());
    }
    let (method, path) = (request.method().to_string(), request.uri().path().to_owned());
    let body = request.into_body().collect().await.map_err(io::Error::other)?.to_bytes();
    let body = String::from_utf8(body.to_vec()).unwrap();
    let answer = state.lock().unwrap().answer(&method, &path, &headers, &body, false);
    let answer = answer.ok_or_else(|| io::Error::other("the answer gets lost"))?;
    let mut response = Response::builder().status(answer.status).header("content-type", "application/json");
    for (name, value) in [("retry-after", answer.retry_after), ("x-provider-time", answer.provider_time)] {
        if let Some(value) = value {
            response = response.header(name, value);
        }
    }
    Ok(response.body(Full::from(answer.body)).unwrap())
}

async fn talk(mut socket: WebSocketStream<TokioIo<hyper::upgrade::Upgraded>>, state: Arc<Mutex<State>>) {
    let (pushing, mut pushed) = mpsc::unbounded_channel();
    state.lock().unwrap().socket = Some(pushing);
    loop {
        tokio::select! {
            Some(message) = pushed.recv() => {
                if socket.send(message).await.is_err() {
                    return;
                }
            }
            message = socket.next() => {
                let Some(Ok(Message::Text(text))) = message else { return };
                let Some(replies) = state.lock().unwrap().hear(&text) else { return };
                for reply in replies {
                    if socket.send(Message::Text(reply)).await.is_err() {
                        return;
                    }
                }
            }
        }
    }
}
