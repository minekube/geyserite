//! A host's side of the exchange with its provider, from registering to leaving.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderClient.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderClient.java

use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use serde_json::{json, Map, Value};
use tokio::sync::{mpsc, oneshot, Notify};
use tokio::task::JoinSet;
use tokio::time::{Instant, MissedTickBehavior};
use tracing::Level;

use super::admission::AdmissionKey;
use super::announcer::Announcer;
use super::connectivity::ConnectivityLog;
use super::contract::ListedStatus;
use super::crypto::MachineKey;
use super::exchange::{http_client, Call};
use super::failure::Failure;
use super::heartbeat::CheckIns;
use super::helper::SharedAuthority;
use super::host::Host;
use super::host_identity::HostIdentity;
use super::log::{LogSink, Operation, ProviderLog};
use super::operator::OperatorAction;
use super::outcomes::{GameOutcome, Outcomes, QUEUE};
use super::profile::{Family, HostProfile};
use super::settings::{Config, Settings};
use super::state_store::StateStore;
use super::unix_millis;
use super::websocket::Socket;
use crate::network::nethernet::WebRtcPort;
use crate::network::Connection;

const TICK: Duration = Duration::from_secs(1);
/// Players nobody has accepted yet.
const ACCEPT_QUEUE: usize = 128;

/// Who this host is to its provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registration {
    pub instance_id: String,
    /// Counts the starts of the host.
    pub generation: u64,
    /// Where players join, if the provider decides that for this host alone.
    pub public_address: Option<String>,
}

/// What the provider last confirmed to hand joining players.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedEndpoints {
    pub endpoints: Vec<SocketAddr>,
    /// The families it helps players to connect over.
    pub assisted_families: Vec<Family>,
}

impl PublishedEndpoints {
    pub(super) fn of(profile: &HostProfile) -> Self {
        Self {
            endpoints: profile.candidates.iter().map(|candidate| candidate.endpoint).collect(),
            assisted_families: profile.assisted_families.clone().unwrap_or_default(),
        }
    }
}

/// How the server is doing right now.
pub struct Observation {
    /// What server lists show, or why that is not known.
    pub status: Result<ListedStatus, String>,
    /// Players on this host alone.
    pub players: u32,
}

pub type Observe = Arc<dyn Fn() -> Observation + Send + Sync>;

/// What others see while the exchange goes on.
#[derive(Default)]
pub(super) struct Shared {
    published: Mutex<Option<PublishedEndpoints>>,
    /// How many milliseconds the provider's clock is ahead of this machine's.
    pub clock_offset: AtomicI64,
    pub authority: SharedAuthority,
    closing: AtomicBool,
    /// Something about the server may have changed.
    refresh: Notify,
}

impl Shared {
    pub fn set_published(&self, published: Option<PublishedEndpoints>) {
        *self.published.lock().unwrap_or_else(PoisonError::into_inner) = published;
    }

    fn close(&self) {
        self.closing.store(true, Ordering::Release);
        self.authority.set(None);
    }

    fn is_closing(&self) -> bool {
        self.closing.load(Ordering::Acquire)
    }
}

type Answer<T> = oneshot::Sender<Result<T, Failure>>;

enum Command {
    Refresh(Answer<Value>),
    OperatorAction(Answer<Option<OperatorAction>>),
    RotateAdmissionKey(Answer<()>),
    RotateMachineKey(Answer<()>),
    Drain(Answer<()>),
    Stop,
}

/// A running exchange. It ends once this is dropped, though only [`Client::stop`] waits for that.
pub struct Client {
    commands: mpsc::Sender<Command>,
    game_outcomes: mpsc::Sender<Value>,
    shared: Arc<Shared>,
    host: Weak<Host>,
}

/// Done once the host is registered, which can take as long as the provider wants. Without an answer
/// the client stopped before.
pub type Registering = oneshot::Receiver<Result<Registration, Failure>>;

impl Client {
    /// Registers this host with the provider that the settings name. The players it sends arrive on
    /// `port` and come out of the receiver.
    ///
    /// Everything this host has to remember is in `directory`, which only one of these can use.
    pub async fn open(
        port: Arc<WebRtcPort>,
        directory: &Path,
        settings: Settings,
        observe: Observe,
        sink: LogSink,
    ) -> Result<(Self, Registering, mpsc::Receiver<Connection>), String> {
        let mux = &port.mux;
        let (config, left_out) = settings.resolve(mux.port(), mux.is_relayed()).await?;
        let store = StateStore::open(directory).map_err(|error| error.to_string())?;
        let identity = HostIdentity::load_or_create(&store)?;
        let (accepted_sender, accepted) = mpsc::channel(ACCEPT_QUEUE);
        let host = Host::open(mux.clone(), identity, accepted_sender);
        let (announcer, to_tell) = Announcer::new(host.clone(), config.configured.clone(), config.finding)?;
        for warning in left_out.into_iter().chain(to_tell.into_iter().map(str::to_owned)) {
            sink(Level::WARN, warning);
        }
        let (client, registering) = Self::start(config, store, host, Arc::new(announcer), port, observe, sink)?;
        Ok((client, registering, accepted))
    }

    pub(super) fn start(
        config: Config,
        store: StateStore,
        host: Arc<Host>,
        announcer: Arc<Announcer>,
        port: Arc<WebRtcPort>,
        observe: Observe,
        sink: LogSink,
    ) -> Result<(Self, Registering), String> {
        let (commands, commanded) = mpsc::channel(16);
        let (game_outcomes, decided) = mpsc::channel(QUEUE);
        let (registered, registering) = oneshot::channel();
        let shared = Arc::new(Shared::default());
        let serving = Arc::downgrade(&host);
        let provider = Provider {
            http: http_client(&config.origin)?,
            connectivity: ConnectivityLog::new(sink.clone(), config.finding.assisted, config.connection_checks),
            log: ProviderLog::new(sink.clone()),
            sink,
            config,
            shared: shared.clone(),
            host,
            announcer,
            _port: port,
            store: Arc::new(store),
            observe,
            state: Map::new(),
            key: MachineKey::generate(),
            discovery: Value::Null,
            socket: None,
            used_socket: false,
            assisting: false,
            installed_keys: Vec::new(),
            delivered_key: None,
            check_ins: CheckIns::new(),
            outcomes: Outcomes::new(decided),
            last_response: Value::Null,
            operator_action: None,
            operator_action_offered: false,
            warned_offset: 0,
            started: false,
            draining: false,
            relinquished: false,
            stopping: false,
        };
        tokio::spawn(provider.run(commanded, registered));
        Ok((Self { commands, game_outcomes, shared, host: serving }, registering))
    }

    /// What the provider confirmed last. `None` while it confirmed nothing that still holds.
    pub fn published(&self) -> Option<PublishedEndpoints> {
        self.shared.published.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// What became of the players the provider sent, and where they arrive. `None` once this host
    /// takes no more of them.
    pub fn diagnostics(&self) -> Option<Value> {
        let host = self.host.upgrade().filter(|host| host.is_serving())?;
        Some(json!({ "native": host.stats(), "bind": host.mux.bound_to() }))
    }

    /// How many milliseconds the provider's clock is ahead of this machine's, or 0 while they agree.
    pub fn clock_offset(&self) -> i64 {
        self.shared.clock_offset.load(Ordering::Relaxed)
    }

    /// Looks whether anything changed that server lists show. Does nothing if not.
    pub fn status_may_have_changed(&self) {
        self.shared.refresh.notify_one();
    }

    /// Tells the provider what the game made of a player, by the id of their ticket. Returns whether
    /// it will be sent.
    pub fn report_game_outcome(&self, ticket: &str, outcome: GameOutcome, reason: &str) -> bool {
        !self.shared.is_closing() && self.game_outcomes.try_send(outcome.report(ticket, reason)).is_ok()
    }

    /// The provider's link for the operator, if it has one.
    pub async fn operator_action(&self) -> Result<Option<OperatorAction>, Failure> {
        self.ask(Command::OperatorAction).await
    }

    /// Sends a heartbeat now and returns the provider's answer.
    pub async fn refresh(&self) -> Result<Value, Failure> {
        self.ask(Command::Refresh).await
    }

    /// Has the provider seal its tokens with another key.
    pub async fn rotate_admission_key(&self) -> Result<(), Failure> {
        self.ask(Command::RotateAdmissionKey).await
    }

    /// Replaces the key this host proves itself with.
    pub async fn rotate_machine_key(&self) -> Result<(), Failure> {
        self.ask(Command::RotateMachineKey).await
    }

    /// Lets nobody in from now on, while whoever is in stays.
    pub async fn drain(&self) -> Result<(), Failure> {
        self.ask(Command::Drain).await
    }

    #[cfg(test)]
    pub(super) async fn commands_closed(&self) {
        self.commands.closed().await;
    }

    async fn ask<T>(&self, command: impl FnOnce(Answer<T>) -> Command) -> Result<T, Failure> {
        const CLOSED: &str = "The exchange with the signaling service is over";
        let (answer, answered) = oneshot::channel();
        self.commands.send(command(answer)).await.map_err(|_| CLOSED)?;
        answered.await.map_err(|_| CLOSED)?
    }

    /// Tells the provider that this host is gone, and returns once its files are free again.
    pub async fn stop(&self) {
        self.shared.close();
        let _ = self.commands.send(Command::Stop).await;
        self.commands.closed().await;
    }
}

/// Everything about the exchange. One task has it, so that requests go out one after the other.
pub(super) struct Provider {
    pub config: Config,
    pub shared: Arc<Shared>,
    pub host: Arc<Host>,
    pub announcer: Arc<Announcer>,
    pub _port: Arc<WebRtcPort>,
    pub store: Arc<StateStore>,
    pub observe: Observe,
    pub sink: LogSink,
    pub log: ProviderLog,
    pub connectivity: ConnectivityLog,
    pub http: reqwest::Client,
    /// What outlasts this process.
    pub state: Map<String, Value>,
    pub key: MachineKey,
    pub discovery: Value,
    pub socket: Option<Socket>,
    /// Whether the last signed operation went over it.
    pub used_socket: bool,
    /// Whether the provider was told that it may ask for help.
    pub assisting: bool,
    /// From the oldest to the newest.
    pub installed_keys: Vec<AdmissionKey>,
    /// A key that is not saved before the host took it.
    pub delivered_key: Option<Value>,
    pub check_ins: CheckIns,
    pub outcomes: Outcomes,
    pub last_response: Value,
    pub operator_action: Option<OperatorAction>,
    pub operator_action_offered: bool,
    /// The clock difference the operator was told.
    pub warned_offset: i64,
    pub started: bool,
    pub draining: bool,
    /// The registration belongs to someone else now, or is gone.
    pub relinquished: bool,
    pub stopping: bool,
}

impl Provider {
    async fn run(mut self, mut commands: mpsc::Receiver<Command>, registered: Answer<Registration>) {
        let mut keeping_current = JoinSet::new();
        let announcer = self.announcer.clone();
        keeping_current.spawn(async move {
            loop {
                tokio::time::sleep(TICK).await;
                announcer.tick();
            }
        });

        let mut registered = Some(registered);
        let mut refusal = None;
        let mut next_try = Some(Instant::now());
        let mut ticks = tokio::time::interval(TICK);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let shared = self.shared.clone();
        while !self.stopping {
            tokio::select! {
                command = commands.recv() => match command {
                    None | Some(Command::Stop) => break,
                    Some(command) => self.obey(command).await,
                },
                () = tokio::time::sleep_until(next_try.unwrap_or_else(Instant::now)), if next_try.is_some() => {
                    let result = self.register().await;
                    next_try = None;
                    if let Err(failure) = &result {
                        let wait = failure.registration_retry().filter(|_| !self.stopping && !shared.is_closing());
                        if let Some(wait) = wait {
                            self.log.registration_deferred(&failure.to_string(), wait);
                            next_try = Some(Instant::now() + wait);
                            refusal = Some(failure.clone());
                            continue;
                        }
                    }
                    ticks.reset();
                    if let Some(registered) = registered.take() {
                        let _ = registered.send(result);
                    }
                }
                () = shared.refresh.notified(), if self.started => self.check_in().await,
                _ = ticks.tick(), if self.started => {
                    self.check_in().await;
                    // A heartbeat can find that the registration is gone
                    if self.started {
                        self.report_outcomes().await;
                    }
                }
            }
        }
        self.leave().await;
        drop(self);
        if let (Some(registered), Some(refusal)) = (registered, refusal) {
            let _ = registered.send(Err(refusal));
        }
    }

    async fn obey(&mut self, command: Command) {
        match command {
            Command::Refresh(answer) => {
                let refreshed = self.heartbeat().await.map(|()| self.last_response.clone());
                let _ = answer.send(refreshed);
            }
            Command::OperatorAction(answer) => {
                let _ = answer.send(self.current_operator_action().await);
            }
            Command::RotateAdmissionKey(answer) => {
                let _ = answer.send(self.rotate_admission_key().await);
            }
            Command::RotateMachineKey(answer) => {
                let _ = answer.send(self.rotate_machine_key().await);
            }
            Command::Drain(answer) => {
                let _ = answer.send(self.drain().await);
            }
            Command::Stop => self.stopping = true,
        }
    }

    async fn leave(&mut self) {
        self.shared.close();
        if self.started {
            match self.drain().await {
                // Only a provider that can be reached
                Ok(()) if self.config.deregister_on_shutdown => {
                    if let Err(failure) = self.deregister().await {
                        self.log.failed(Operation::Deregister, &failure.to_string());
                    }
                }
                Ok(()) => {}
                Err(failure) => self.log.failed(Operation::Drain, &failure.to_string()),
            }
        }
        self.shared.set_published(None);
        self.withdraw_checks();
        self.announcer.drain();
    }

    async fn current_operator_action(&mut self) -> Result<Option<OperatorAction>, Failure> {
        if self.operator_action.as_ref().is_some_and(|action| action.expires_at > unix_millis()) {
            return Ok(self.operator_action.clone());
        }
        self.operator_action = None;
        if self.started && self.operator_action_offered {
            let answer = self.exchange(Call::post("operator-action", &json!({})).signed()).await?;
            self.operator_action = OperatorAction::read(&answer["operatorAction"]);
        }
        Ok(self.operator_action.clone())
    }

    /// A text of the saved registration, empty if there is none.
    pub fn registration(&self, field: &str) -> &str {
        self.state.get("registration").and_then(|registration| registration[field].as_str()).unwrap_or_default()
    }

    pub fn saved_number(&self, field: &str) -> u64 {
        self.state.get(field).and_then(Value::as_u64).unwrap_or(0)
    }

    /// A host that cannot save what it is stops, as it could not prove that later.
    pub async fn save(&mut self) -> Result<(), Failure> {
        let (store, state) = (self.store.clone(), self.state.clone());
        let written = tokio::task::spawn_blocking(move || store.write(&state)).await;
        written.map_err(std::io::Error::other).flatten().map_err(|error| {
            let reason = error.to_string();
            self.log.failed(Operation::Storage, &reason);
            self.stopping = true;
            reason.into()
        })
    }

    /// Stops without telling the provider, as the registration is not this host's anymore.
    pub fn relinquish(&mut self, say: impl FnOnce(&ProviderLog)) {
        if !self.relinquished {
            self.relinquished = true;
            self.started = false;
            self.stopping = true;
            say(&self.log);
        }
    }
}
