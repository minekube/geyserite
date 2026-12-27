//! A host against a provider on this machine, from registering to leaving.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderClientTest.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/test/java/org/cloudburstmc/netty/signaling/ProviderClientTest.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderJourneysTest.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/test/java/org/cloudburstmc/netty/signaling/ProviderJourneysTest.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderWebSocketTest.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/test/java/org/cloudburstmc/netty/signaling/ProviderWebSocketTest.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderDiagnosticsTest.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/test/java/org/cloudburstmc/netty/signaling/ProviderDiagnosticsTest.java

mod live;
mod outcomes;

use std::cell::Cell;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Map, Value};
use tempfile::TempDir;
use tokio::sync::mpsc;
use tokio::time::{sleep, timeout};
use tracing::Level;

use super::announcer::Announcer;
use super::client::{Client, Observation, Registering, Registration};
use super::contract::ListedStatus;
use super::fake_provider::{FakeProvider, State, INSTANCE, TOKEN};
use super::host::Host;
use super::host_identity::HostIdentity;
use super::settings::tests::settings;
use super::settings::{Config, Location, Settings};
use super::state_store::StateStore;
use super::testing::Logged;
use super::Failure;
use crate::network::nethernet::tests::Dialer;
use crate::network::nethernet::{OperatorIdentity, WebRtcPort};
use crate::network::{Connection, IpRangeSet};

const LOCAL: &str = "127.0.0.1:0";
/// Only for what would never end. Every change is written through to the disk, and on a busy
/// machine that alone can take many seconds.
const PATIENCE: Duration = Duration::from_secs(60);

/// A host of the provider, with everything a test can change about it.
struct Server {
    client: Client,
    registering: Option<Registering>,
    accepted: mpsc::Receiver<Connection>,
    host: Arc<Host>,
    announcer: Arc<Announcer>,
    port: Arc<WebRtcPort>,
    logged: Logged,
    players: Arc<AtomicU32>,
    /// The name in server lists. `None` cannot be read.
    name: Arc<Mutex<Option<&'static str>>>,
    _home: Home,
}

/// The directory of a host, which is there as long as anyone uses it.
#[derive(Clone)]
struct Home(Arc<TempDir>);

impl Home {
    fn new() -> Self {
        Self(Arc::new(tempfile::tempdir().unwrap()))
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn state(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.path().join("provider-state.json")).unwrap()).unwrap()
    }

    fn write(&self, state: &Value) {
        std::fs::write(self.path().join("provider-state.json"), state.to_string()).unwrap();
    }

    /// Without a token or anything else that is optional.
    async fn open(&self, provider: &FakeProvider) -> Server {
        self.open_with(settings(&provider.origin), |_| {}).await
    }

    async fn started(&self, provider: &FakeProvider) -> Server {
        self.open(provider).await.started().await
    }

    /// `change` can ask for what an operator could only get from a provider on another machine.
    async fn open_with(&self, settings: Settings, change: impl FnOnce(&mut Config)) -> Server {
        let port = Arc::new(WebRtcPort::bind(LOCAL.parse().unwrap(), IpRangeSet::default()).unwrap());
        let (mut config, _) = settings.resolve(port.number(), false).await.unwrap();
        change(&mut config);
        let store = StateStore::open(self.path()).unwrap();
        let identity = HostIdentity::load_or_create(&store).unwrap();
        let (accepting, accepted) = mpsc::channel(8);
        let host = Host::open(port.mux.clone(), identity, accepting);
        let (announcer, _) = Announcer::new(host.clone(), config.configured.clone(), config.finding).unwrap();
        let announcer = Arc::new(announcer);
        let players = Arc::new(AtomicU32::new(0));
        let name = Arc::new(Mutex::new(Some("Example")));
        let observe = {
            let (players, name) = (players.clone(), name.clone());
            Arc::new(move || Observation {
                status: name
                    .lock()
                    .unwrap()
                    .ok_or("nobody answered".to_owned())
                    .and_then(|name| ListedStatus::new(name.to_owned(), "world".to_owned(), 40, 0)),
                players: players.load(Ordering::Relaxed),
            })
        };
        let logged = Logged::default();
        let started =
            Client::start(config, store, host.clone(), announcer.clone(), port.clone(), observe, logged.sink());
        let (client, registering) = started.unwrap();
        let registering = Some(registering);
        Server { client, registering, accepted, host, announcer, port, logged, players, name, _home: self.clone() }
    }
}

impl Server {
    async fn registered(&mut self) -> Result<Registration, Failure> {
        let registering = self.registering.take().expect("nobody waited for it yet");
        timeout(PATIENCE, registering).await.expect("it takes so long").expect("an outcome")
    }

    async fn started(mut self) -> Self {
        self.registered().await.unwrap();
        self
    }

    /// What the provider says to a heartbeat now.
    async fn heartbeat(&self) -> Result<Value, Failure> {
        self.client.refresh().await
    }

    fn set_players(&self, players: u32) {
        self.players.store(players, Ordering::Relaxed);
        self.client.status_may_have_changed();
    }

    fn set_name(&self, name: Option<&'static str>) {
        *self.name.lock().unwrap() = name;
    }

    async fn stop(self) {
        timeout(PATIENCE, self.client.stop()).await.expect("it stops");
    }
}

fn with_token(provider: &FakeProvider) -> Settings {
    Settings { token: TOKEN.to_owned(), ..settings(&provider.origin) }
}

fn holds(server: &Server, key: &str) -> bool {
    let now = super::unix_millis();
    server.host.keys.holds(key, now, now)
}

/// Waits outside of tokio's clock, so this ends as well while that one stands.
async fn pause(time: Duration) {
    tokio::task::spawn_blocking(move || std::thread::sleep(time)).await.unwrap();
}

async fn until(met: impl Fn() -> bool) {
    let started = std::time::Instant::now();
    while !met() {
        assert!(started.elapsed() < PATIENCE, "it never happened");
        pause(Duration::from_millis(20)).await;
    }
}

async fn eventually(provider: &FakeProvider, condition: impl Fn(&State) -> bool) {
    until(|| condition(&provider.state())).await;
}

thread_local! {
    static UNDERWAY: Cell<usize> = const { Cell::new(0) };
}

/// Exists while a request waits for its answer. A test and what it starts share a thread.
pub(super) struct Underway;

impl Underway {
    pub fn new() -> Self {
        UNDERWAY.set(UNDERWAY.get() + 1);
        Self
    }
}

impl Drop for Underway {
    fn drop(&mut self) {
        UNDERWAY.set(UNDERWAY.get() - 1);
    }
}

/// Lets what is due now happen. An answer that is still on its way would time out if the clock moved.
async fn settled() {
    pause(Duration::from_millis(300)).await;
    until(|| UNDERWAY.get() == 0).await;
}

/// As long as this exists no time passes but what `pass` says, however busy the machine is:
/// nothing times out, and nothing happens only because some time is over.
///
/// Needs a test with `start_paused`. Tokio rounds the end of a wait up to a whole millisecond, so
/// if the clock stopped within one, not even a wait until now would end.
struct StoppedClock {
    since: std::time::Instant,
    _waiting: std::sync::mpsc::Sender<()>,
}

impl StoppedClock {
    fn new() -> Self {
        // Tokio skips the time in which everyone waits, but not while a blocking task runs
        let (waiting, end) = std::sync::mpsc::channel();
        tokio::task::spawn_blocking(move || end.recv_timeout(PATIENCE));
        Self { since: std::time::Instant::now(), _waiting: waiting }
    }

    /// Moves the clock by hand.
    async fn pass(&self, time: Duration) {
        settled().await;
        tokio::time::advance(time).await;
        // What is due now gets a moment, for those who expect that nothing is
        pause(Duration::from_millis(100)).await;
    }

    /// Catches up, as WebRTC goes by the clock of the system, which did not stop.
    async fn go_on(self) {
        tokio::time::advance(self.since.elapsed()).await;
    }
}

impl Drop for StoppedClock {
    fn drop(&mut self) {
        // The blocking task is over by then, and the time that was skipped since proves nothing
        let stood = self.since.elapsed() < PATIENCE || std::thread::panicking();
        assert!(stood, "the clock went on");
        tokio::time::resume();
    }
}

/// Lets time pass that nobody has to wait for.
async fn skip(time: Duration) {
    settled().await;
    tokio::time::pause();
    tokio::time::advance(time).await;
    tokio::time::resume();
}

#[tokio::test]
async fn registers_keeps_the_provider_current_and_comes_back_as_the_same_host() {
    let provider = FakeProvider::start().await;
    let home = Home::new();
    let mut server = home.open(&provider).await;
    assert_eq!(server.client.published(), None);
    let registration = server.registered().await.unwrap();
    let expected = Registration {
        instance_id: INSTANCE.to_owned(),
        generation: 1,
        public_address: Some("https://play.example.invalid".to_owned()),
    };
    assert_eq!(registration, expected);
    let published = server.client.published().unwrap();
    let own = format!("127.0.0.1:{}", server.port.number());
    assert_eq!((published.endpoints, published.assisted_families), (vec![own.parse().unwrap()], vec![]));
    {
        let state = provider.state();
        assert_eq!((state.registrations, state.difficulty, &state.authorization), (1, Some(2), &None));
        let sent = state.last_heartbeat();
        assert_eq!((&sent["capacity"], &sent["acceptingPlayers"]), (&json!(20), &json!(true)));
        let status = json!({"name": "Example", "level": "world", "maxPlayerCount": 40, "gameType": 0});
        assert_eq!(sent["serverStatus"], status);
    }

    server.set_players(7);
    eventually(&provider, |state| state.last_heartbeat()["connectedPlayers"]["count"] == 7).await;
    server.set_name(Some("Renamed"));
    server.client.status_may_have_changed();
    eventually(&provider, |state| state.last_heartbeat()["serverStatus"]["name"] == "Renamed").await;
    assert_eq!(server.heartbeat().await.unwrap()["routable"], true);

    let key = home.state()["privateKey"].clone();
    server.client.rotate_machine_key().await.unwrap();
    assert_ne!(home.state()["privateKey"], key);
    assert_eq!(home.state()["registration"]["keyId"], provider.state().registration.as_ref().unwrap()["keyId"]);
    server.client.drain().await.unwrap();
    assert_eq!(server.client.published(), None, "a draining host offers nothing");
    assert_eq!(provider.state().last_heartbeat()["acceptingPlayers"], false);
    server.stop().await;
    assert_eq!(provider.state().count("deregister"), 0);

    let mut server = home.open(&provider).await;
    let registration = server.registered().await.unwrap();
    assert_eq!((registration.instance_id.as_str(), registration.generation), (INSTANCE, 2));
    assert_eq!(provider.state().registrations, 1);
    server.stop().await;
}

#[tokio::test]
async fn a_player_the_provider_answered_joins_without_asking_this_host() {
    let provider = FakeProvider::start().await;
    let home = Home::new();
    let mut server = home.started(&provider).await;
    let login = OperatorIdentity::generate("player").public_key();
    let mut dialer = Dialer::new(LOCAL).await;
    let answer = provider.answer(&dialer.offer("typ host"), login);
    let player = dialer.connect(&answer);
    let connection = timeout(PATIENCE, server.accepted.recv()).await.unwrap().unwrap();
    assert_eq!(connection.address(), player.address);
    let ticket = connection.nethernet_ticket().unwrap().to_owned();
    assert!(server.client.report_game_outcome(&ticket, super::GameOutcome::Joined, "play_ready"));
    server.client.drain().await.unwrap();
    let state = provider.state();
    let stages = state.events.iter().map(|event| (&event["ticketId"], event["stage"].as_str().unwrap()));
    let stages: Vec<_> = stages.collect();
    let ticket = json!(*ticket);
    let expected = ["ticket.ice_seen", "ticket.data_channels_open", "ticket.game_joined"];
    assert_eq!(stages, expected.map(|stage| (&ticket, stage)));
}

#[tokio::test]
async fn a_token_replaces_the_work_and_is_never_saved() {
    for attaches in [false, true] {
        let provider = FakeProvider::start().await;
        provider.state().attaches = attaches;
        provider.state().pool_only = attaches;
        let home = Home::new();
        for generation in [1, 2] {
            let mut server = home.open_with(with_token(&provider), |_| {}).await;
            let registration = server.registered().await.unwrap();
            assert_eq!((registration.instance_id.as_str(), registration.generation), (INSTANCE, generation));
            assert_eq!(registration.public_address.is_some(), !attaches && generation == 1);
            assert_eq!(provider.state().difficulty, Some(0));
            assert!(!home.state().to_string().contains(TOKEN));
            server.stop().await;
            provider.state().pool_only = true;
        }
        assert_eq!(provider.state().registrations, 1);
        assert_eq!(provider.state().authorization.as_deref(), Some(&*format!("Bearer {TOKEN}")));
    }
}

#[tokio::test]
async fn joins_no_service_without_a_token() {
    for mode in ["automatic", "unknown", "attach-instance"] {
        let provider = FakeProvider::start().await;
        provider.state().mode = Some(mode);
        let mut server = Home::new().open(&provider).await;
        assert_eq!(server.registered().await.unwrap_err().to_string(), "Challenge registration context changed");
        assert_eq!(provider.state().count("complete"), 0);
        server.stop().await;
    }
}

#[tokio::test]
async fn sends_no_token_to_a_provider_that_requires_something_unknown() {
    let provider = FakeProvider::start().await;
    provider.state().extensions = Some(json!({"org.example.required": {"version": 1, "critical": true, "data": {}}}));
    let mut server = Home::new().open_with(with_token(&provider), |_| {}).await;
    assert!(server.registered().await.is_err());
    assert!(provider.state().operations.is_empty());
    server.stop().await;
}

#[tokio::test]
async fn keeps_to_the_providers_schedule_and_wakes_for_players() {
    let provider = FakeProvider::start().await;
    provider.state().check_in = 900_000;
    let home = Home::new();
    let server = home.started(&provider).await;
    assert_eq!(provider.state().heartbeats.len(), 1);
    for _ in 0..100 {
        server.client.status_may_have_changed();
        tokio::task::yield_now().await;
    }
    sleep(Duration::from_millis(2200)).await;
    assert_eq!(provider.state().heartbeats.len(), 1, "nothing changed");

    server.set_players(1);
    eventually(&provider, |state| state.last_heartbeat()["connectedPlayers"]["count"] == 1).await;
    assert_eq!(provider.state().heartbeats.len(), 2);
    let sent = provider.state().last_heartbeat().clone();
    assert_eq!(sent["hostProfileRevision"], "example-profile-1");
    for repeated in ["hostProfile", "software", "gameOutcomes", "location", "bedrockProtocols"] {
        assert_eq!(sent.get(repeated), None, "{repeated} did not change");
    }
    skip(Duration::from_secs(900)).await;
    eventually(&provider, |state| state.heartbeats.len() == 3).await;
    server.stop().await;
    assert_eq!(provider.state().last_heartbeat()["acceptingPlayers"], false);
    assert_eq!(provider.state().last_heartbeat()["connectedPlayers"]["count"], 1);

    // A new start does not wait for the schedule of the last one
    let server = home.started(&provider).await;
    assert_eq!(provider.state().heartbeats.len(), 5);
    server.stop().await;
}

#[tokio::test]
async fn leaves_for_good_only_when_asked_to() {
    for deregisters in [false, true] {
        let provider = FakeProvider::start().await;
        let home = Home::new();
        let settings = Settings { deregister_on_shutdown: deregisters, ..settings(&provider.origin) };
        let server = home.open_with(settings, |_| {}).await.started().await;
        // A report the provider does not take is no reason to stay
        provider.state().refuse("outcomes", u32::MAX, 503, json!({}), None);
        assert!(server.client.report_game_outcome("undeliverable", super::GameOutcome::Joined, "play_ready"));
        server.stop().await;
        assert_eq!(provider.state().count("deregister"), usize::from(deregisters));
        assert_eq!(home.state().get("registration").is_none(), deregisters);
        assert_eq!(home.state() == json!({}), deregisters);
    }
}

#[tokio::test]
async fn a_key_this_host_cannot_use_is_not_saved() {
    let provider = FakeProvider::start().await;
    let home = Home::new();
    provider.state().breaks_keys = true;
    let mut server = home.open(&provider).await;
    assert!(server.registered().await.is_err());
    server.stop().await;
    assert_eq!(home.state()["ticketKeys"], json!([]));

    provider.state().breaks_keys = false;
    home.started(&provider).await.stop().await;
    assert_eq!(home.state()["ticketKeys"][0]["keyId"], "T002");
}

#[tokio::test]
async fn an_old_key_retires_when_it_was_first_said_even_after_a_restart() {
    let provider = FakeProvider::start().await;
    provider.state().check_in = 3_600_000;
    let home = Home::new();
    let server = home.started(&provider).await;
    let retire_after = super::unix_millis() + 300_000;
    let retirement = |time: u64| Some(json!([{"keyId": "T001", "retireAfter": time}]));
    provider.state().retirements = retirement(retire_after);
    server.client.rotate_admission_key().await.unwrap();
    let expect_keys = |server: &Server| {
        let saved = home.state()["ticketKeys"].clone();
        assert_eq!((&saved[0]["keyId"], &saved[0]["retireAfter"]), (&json!("T001"), &json!(retire_after)));
        assert_eq!((&saved[1]["keyId"], saved[1].get("retireAfter")), (&json!("T002"), None));
        assert!(holds(server, "T001") && holds(server, "T002"));
    };
    expect_keys(&server);
    provider.state().retirements = retirement(retire_after + 300_000);
    server.heartbeat().await.unwrap();
    expect_keys(&server);
    server.stop().await;

    let server = home.started(&provider).await;
    server.heartbeat().await.unwrap();
    expect_keys(&server);
    assert_eq!(provider.state().last_profile["admissionKeyId"], "T002");
    server.stop().await;
}

#[tokio::test]
async fn a_new_key_waits_for_a_profile_that_names_it() {
    let provider = FakeProvider::start().await;
    let server = Home::new().started(&provider).await;
    server.client.drain().await.unwrap();
    assert_eq!(provider.state().last_heartbeat()["installedAdmissionKeyIds"], json!(["T001"]));
    server.client.rotate_admission_key().await.unwrap();
    assert!(holds(&server, "T002"));
    assert_eq!(provider.state().last_heartbeat().get("hostProfile"), None);
    assert_eq!(provider.state().last_heartbeat().get("installedAdmissionKeyIds"), None);
    server.stop().await;
}

#[tokio::test]
async fn an_unreadable_status_warns_once_and_leaves_out_only_that() {
    let provider = FakeProvider::start().await;
    let server = Home::new().started(&provider).await;
    server.set_name(None);
    server.heartbeat().await.unwrap();
    server.heartbeat().await.unwrap();
    assert_eq!(provider.state().last_heartbeat().get("serverStatus"), None);
    assert_eq!(server.logged.at(Level::WARN, "Cannot read the server status: nobody answered").len(), 1);
    server.set_name(Some("Back"));
    server.heartbeat().await.unwrap();
    server.heartbeat().await.unwrap();
    assert_eq!(server.logged.at(Level::INFO, "Server status is available again.").len(), 1);
    server.stop().await;
}

#[tokio::test(start_paused = true)]
async fn publishes_again_when_the_provider_has_no_profile() {
    let _clock = StoppedClock::new();
    let provider = FakeProvider::start().await;
    let location = [("country", " gb "), ("latitude", "51.5"), ("longitude", "-0.12")];
    let location = location.map(|(key, value)| (key.to_owned(), value.to_owned())).into();
    let settings = Settings { location: Location::read(&location).unwrap(), ..settings(&provider.origin) };
    let home = Home::new();
    let server = home.open_with(settings, |_| {}).await.started().await;
    let published = |state: &State| {
        let sent = state.last_heartbeat();
        assert_eq!(sent["location"], json!({"country": "GB", "latitude": 51.5, "longitude": -0.12}));
        assert_eq!(sent["bedrockProtocols"], json!({"accepted": [818, 819, 2225], "version": "26.60"}));
        assert_eq!(sent["software"], json!({"name": "fixture", "version": "1.0"}));
        assert_eq!(sent["gameOutcomes"], "available");
    };
    published(&provider.state());
    server.heartbeat().await.unwrap();
    assert_eq!(provider.state().last_heartbeat().get("hostProfile"), None);
    provider.state().forgets_profile = true;
    server.heartbeat().await.unwrap();
    published(&provider.state());
    assert_eq!(provider.state().profile_revision, 2);
    assert!(server.client.published().is_some(), "known again once it is published again");
    server.stop().await;

    // Without the setting, null clears what was declared before
    let server = home.started(&provider).await;
    assert_eq!(provider.state().last_heartbeat().get("location"), Some(&Value::Null));
    server.stop().await;
}

#[tokio::test(start_paused = true)]
async fn a_refusal_for_now_is_waited_out() {
    let clock = StoppedClock::new();
    let provider = FakeProvider::start().await;
    let body = json!({"code": "capacity_reached", "message": "Full for now."});
    provider.state().refuse("register", 1, 403, body, Some("1"));
    let mut server = Home::new().open(&provider).await;
    let warning =
        "The signaling service cannot register this server yet: Full for now. (403 capacity_reached). Trying \
        again in 10 seconds.";
    until(|| !server.logged.at(Level::WARN, warning).is_empty()).await;
    clock.pass(Duration::from_secs(9)).await;
    assert_eq!(provider.state().count("register"), 1);
    clock.pass(Duration::from_secs(1)).await;
    server.registered().await.unwrap();
    assert_eq!(provider.state().count("register"), 2);
    server.stop().await;
}

#[tokio::test]
async fn stopping_ends_the_wait_with_the_refusal() {
    let provider = FakeProvider::start().await;
    provider.state().refuse("register", u32::MAX, 429, json!({"code": "rate_limited"}), Some("60"));
    let mut server = Home::new().open(&provider).await;
    eventually(&provider, |state| state.count("register") == 1).await;
    server.client.stop().await;
    let refused = server.registered().await.unwrap_err();
    assert_eq!(refused.to_string(), "Provider request failed: 429 rate_limited");
    assert_eq!(provider.state().count("register"), 1);
}

#[tokio::test(start_paused = true)]
async fn a_refused_heartbeat_waits_as_long_as_the_provider_wants() {
    let clock = StoppedClock::new();
    let provider = FakeProvider::start().await;
    let server = Home::new().started(&provider).await;
    let before = provider.state().count("heartbeat");
    let body = json!({"code": "rate_limited", "message": "Slow down."});
    provider.state().refuse("heartbeat", 1, 429, body, Some("30"));
    clock.pass(Duration::from_secs(1)).await;
    until(|| !server.logged.at(Level::WARN, "Slow down. (429 rate_limited)").is_empty()).await;
    // Without that it would try again after 10 seconds
    clock.pass(Duration::from_secs(29)).await;
    assert_eq!(provider.state().count("heartbeat"), before + 1);
    // Up to a tenth more, so that not everyone comes back at once
    clock.pass(Duration::from_secs(4)).await;
    until(|| !server.logged.at(Level::INFO, "Signaling service updates have resumed.").is_empty()).await;
    assert_eq!(provider.state().count("heartbeat"), before + 2);
    assert_eq!(server.logged.at(Level::WARN, "Slow down. (429 rate_limited)").len(), 1);
    server.stop().await;
}

#[tokio::test]
async fn an_outage_is_repeated_at_once_and_then_less_and_less() {
    let provider = FakeProvider::start().await;
    let server = Home::new().started(&provider).await;
    let before = provider.state().count("heartbeat");
    provider.state().refuse("heartbeat", 2, 503, json!({}), None);
    server.heartbeat().await.unwrap();
    assert_eq!(provider.state().count("heartbeat"), before + 3);

    provider.state().refuse("heartbeat", u32::MAX, 503, json!({}), None);
    assert!(server.heartbeat().await.is_err());
    server.stop().await;
}

#[tokio::test]
async fn a_registration_that_is_gone_stops_this_host() {
    let provider = FakeProvider::start().await;
    let settings = Settings { deregister_on_shutdown: true, ..settings(&provider.origin) };
    let home = Home::new();
    let server = home.open_with(settings, |_| {}).await.started().await;
    let body = json!({"code": "registration_gone", "message": "Its owner removed it."});
    let before = provider.state().count("heartbeat");
    provider.state().refuse("heartbeat", u32::MAX, 403, body, None);
    timeout(PATIENCE, server.client.commands_closed()).await.unwrap();
    assert_eq!(provider.state().count("heartbeat"), before + 1);
    assert_eq!(provider.state().count("deregister"), 0);
    assert_eq!(server.client.published(), None);
    assert!(!server.host.is_serving());
    let warnings = server.logged.at(Level::WARN, "ignaling");
    let expected = "The signaling service no longer has this server's registration: Its owner removed it. (403 \
        registration_gone). Signaling is stopping until the server restarts.";
    assert_eq!(warnings, [expected]);
    assert!(home.state().get("registration").is_some());
}

#[tokio::test]
async fn a_second_host_with_the_same_registration_takes_over() {
    let provider = FakeProvider::start().await;
    let settings = Settings { deregister_on_shutdown: true, ..settings(&provider.origin) };
    let server = Home::new().open_with(settings, |_| {}).await.started().await;
    provider.state().generation += 1;
    timeout(PATIENCE, server.client.commands_closed()).await.unwrap();
    assert_eq!(provider.state().count("deregister"), 0);
    assert_eq!(server.logged.at(Level::WARN, "Another process took over this server's").len(), 1);
}

#[tokio::test]
async fn a_host_that_cannot_save_its_state_stops() {
    let provider = FakeProvider::start().await;
    let home = Home::new();
    let server = home.started(&provider).await;
    let file = home.path().join("provider-state.json");
    std::fs::rename(&file, home.path().join("saved")).unwrap();
    std::fs::create_dir(&file).unwrap();
    assert!(server.heartbeat().await.is_err());
    timeout(PATIENCE, server.client.commands_closed()).await.unwrap();
    assert!(!server.host.is_serving());
    assert_eq!(server.logged.at(Level::WARN, "Cannot save signaling settings").len(), 1);
}

#[tokio::test]
async fn names_the_difference_between_the_clocks() {
    let provider = FakeProvider::start().await;
    provider.state().clock_offset = 300_000;
    let mut server = Home::new().open(&provider).await;
    let refused = server.registered().await.unwrap_err();
    assert!(refused.has_code("stale_provider_signature"), "{refused}");
    assert!(server.client.clock_offset().abs_diff(300_000) < 5000);
    let warnings = server.logged.at(Level::WARN, "This machine's clock is 5 minutes behind the signaling service,");
    assert_eq!(warnings.len(), 1);
    server.stop().await;

    let provider = FakeProvider::start().await;
    provider.state().check_in = 900_000;
    let server = Home::new().started(&provider).await;
    assert_eq!(server.client.clock_offset(), 0);
    provider.state().clock_offset = -300_000;
    assert!(server.heartbeat().await.is_err());
    assert_eq!(provider.state().stale_signatures, 1);
    assert!(server.client.clock_offset().abs_diff(-300_000) < 5000);
    assert_eq!(server.logged.at(Level::WARN, "5 minutes ahead of the signaling service,").len(), 1);
    provider.state().clock_offset = 0;
    server.heartbeat().await.unwrap();
    assert_eq!(server.client.clock_offset(), 0);
    assert_eq!(server.logged.at(Level::INFO, "in step with the signaling service again.").len(), 1);
    server.stop().await;
}

#[tokio::test]
async fn recovers_a_registration_whose_answer_got_lost() {
    for attaches in [false, true] {
        let provider = FakeProvider::start().await;
        provider.state().attaches = attaches;
        provider.state().loses_completion = true;
        let home = Home::new();
        let settings = if attaches { with_token(&provider) } else { settings(&provider.origin) };
        let mut server = home.open_with(settings, |_| {}).await;
        assert_eq!(server.registered().await.unwrap().generation, 2);
        assert_eq!(provider.state().registrations, 1);
        assert_eq!(server.heartbeat().await.unwrap()["routable"], true, "the lost key was replaced");
        assert_eq!(home.state()["registration"]["registrationId"], "example-registration-1");
        assert_eq!(home.state().get("challenge"), None);
        server.stop().await;
    }
}

#[tokio::test]
async fn an_expired_challenge_is_replaced() {
    let provider = FakeProvider::start().await;
    provider.state().challenge_lifetime = 0;
    let home = Home::new();
    let mut server = home.open(&provider).await;
    let refused = server.registered().await.unwrap_err();
    assert_eq!(refused.to_string(), "Challenge expired before proof completed");
    server.stop().await;
    provider.state().challenge_lifetime = 60_000;
    home.started(&provider).await.stop().await;
    assert_eq!(provider.state().registrations, 1);
}

#[tokio::test]
async fn a_forgotten_host_registers_again_with_a_new_key() {
    let provider = FakeProvider::start().await;
    let home = Home::new();
    home.started(&provider).await.stop().await;
    let before = home.state();
    provider.state().registration = None;
    let server = home.started(&provider).await;
    assert_eq!(provider.state().registrations, 2);
    assert_ne!(home.state()["privateKey"], before["privateKey"]);
    assert_ne!(home.state()["registration"]["registrationId"], before["registration"]["registrationId"]);
    assert_eq!(server.logged.at(Level::WARN, INSTANCE).len(), 1);
    server.stop().await;
}

#[tokio::test]
async fn a_state_belongs_to_one_provider_whatever_version_wrote_it() {
    let provider = FakeProvider::start().await;
    let home = Home::new();
    home.started(&provider).await.stop().await;
    let mut old = home.state();
    let key = old["privateKey"].clone();
    old["registration"]["protocol"] = "legacy-protocol-fixture".into();
    old["registration"]["profile"] = "legacy-profile-fixture".into();
    home.write(&old);
    home.started(&provider).await.stop().await;
    assert_eq!(provider.state().registrations, 1);
    assert_eq!(provider.state().generation, 2);
    assert_eq!(home.state()["privateKey"], key);

    let other = FakeProvider::start().await;
    let mut server = home.open(&other).await;
    let refused = server.registered().await.unwrap_err();
    assert_eq!(refused.to_string(), "State belongs to another provider; use a separate directory");
    assert!(other.state().operations.is_empty());
    server.stop().await;
}

#[tokio::test]
async fn has_the_operators_link_when_the_provider_offers_one() {
    let provider = FakeProvider::start().await;
    provider.state().has_operator_actions = true;
    let home = Home::new();
    let server = home.started(&provider).await;
    let action = server.client.operator_action().await.unwrap().unwrap();
    assert_eq!(
        (action.url.as_str(), action.text.as_str()),
        ("https://panel.example/claim/first", "Claim this server.")
    );
    assert_eq!(provider.state().operator_requests, 0, "the first one is still good");
    assert!(!home.state().to_string().contains("panel.example"));
    server.stop().await;

    let server = home.started(&provider).await;
    let action = server.client.operator_action().await.unwrap().unwrap();
    assert_eq!(action.url, "https://panel.example/claim/1");
    provider.state().has_operator_actions = false;
    server.heartbeat().await.unwrap();
    assert!(server.client.operator_action().await.unwrap().is_some());
    assert_eq!(provider.state().operator_requests, 1);
    server.stop().await;
}

#[tokio::test]
async fn the_operator_sees_what_became_of_the_players() {
    let provider = FakeProvider::start().await;
    let server = Home::new().started(&provider).await;
    let diagnostics = server.client.diagnostics().unwrap();
    assert_eq!(diagnostics["bind"], json!(format!("127.0.0.1:{}", server.port.mux.port())));
    assert_eq!(diagnostics["native"]["admission"]["accepted"], 0);
    server.host.drain();
    assert_eq!(server.client.diagnostics(), None);
}

#[tokio::test]
async fn whoever_drops_the_client_stops_it() {
    let provider = FakeProvider::start().await;
    let home = Home::new();
    let Server { client, .. } = home.started(&provider).await;
    drop(client);
    eventually(&provider, |state| state.last_heartbeat()["acceptingPlayers"] == false).await;
}

/// Checks need a provider with HTTPS, so the settings would refuse them here.
fn checked(config: &mut Config) {
    config.connection_checks = true;
}

fn connectivity(state: &State) -> Map<String, Value> {
    let extension = &state.last_heartbeat()["extensions"]["dev.opencollab.nxs.connectivity"];
    assert_eq!((&extension["version"], &extension["critical"]), (&json!(1), &json!(false)));
    extension["data"].as_object().unwrap().clone()
}

#[tokio::test]
async fn the_provider_may_check_only_what_it_acknowledged() {
    let provider = FakeProvider::start().await;
    provider.state().check_in = 10_000;
    let mut server = Home::new().open_with(settings(&provider.origin), checked).await;
    let allowed = Arc::new(Mutex::new(Vec::new()));
    {
        let (allowed, host) = (allowed.clone(), server.host.clone());
        provider.state().on_heartbeat = Some(Box::new(move |state| {
            allowed.lock().unwrap().push((connectivity(state)["diagnostics"] == true, host.diagnostics.is_allowed()));
        }));
    }
    server.registered().await.unwrap();
    // They are allowed before the provider hears that they are
    assert_eq!(*allowed.lock().unwrap(), [(false, false), (true, true)]);
    provider.state().on_heartbeat = None;
    let expected = json!({"diagnostics": true, "candidateRevision": 1, "method": "discovered"});
    assert_eq!(Value::Object(connectivity(&provider.state())), expected);

    // The short lease does not turn the timer into a loop
    let before = provider.state().heartbeats.len();
    sleep(Duration::from_millis(2200)).await;
    assert_eq!(provider.state().heartbeats.len(), before);

    server.client.drain().await.unwrap();
    assert!(!server.host.diagnostics.is_allowed());
    assert_eq!(provider.state().last_heartbeat().get("extensions"), None);
    server.stop().await;

    let server = Home::new().started(&FakeProvider::start().await).await;
    assert!(!server.host.diagnostics.is_allowed(), "the operator did not want them");
    server.stop().await;
}

#[tokio::test]
async fn new_endpoints_do_not_wait_for_the_schedule() {
    let provider = FakeProvider::start().await;
    provider.state().check_in = 900_000;
    let server = Home::new().started(&provider).await;
    let before = provider.state().heartbeats.len();
    server.announcer.move_away();
    eventually(&provider, |state| state.heartbeats.len() > before).await;
    assert_eq!(connectivity(&provider.state())["candidateRevision"], 2);
    server.stop().await;
}

#[tokio::test]
async fn an_acknowledgement_of_old_endpoints_does_not_count() {
    let provider = FakeProvider::start().await;
    provider.state().check_in = 900_000;
    let home = Home::new();
    let mut server = home.open_with(settings(&provider.origin), checked).await;
    let (announcer, moves) = (server.announcer.clone(), Arc::new(AtomicBool::new(true)));
    let moving = moves.clone();
    provider.state().on_heartbeat = Some(Box::new(move |_| {
        if moving.load(Ordering::Relaxed) {
            announcer.move_away();
        }
    }));
    server.registered().await.unwrap();
    assert_eq!(provider.state().heartbeats.len(), 3, "one heartbeat ends at some point");
    assert_eq!(server.client.published(), None);
    assert!(!server.host.diagnostics.is_allowed());
    assert_eq!(home.state().get("profilePublishedAt"), None);

    moves.store(false, Ordering::Relaxed);
    eventually(&provider, |state| state.heartbeats.len() > 3).await;
    timeout(PATIENCE, async {
        while server.client.published().is_none() {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert!(home.state()["profilePublishedAt"].as_u64().unwrap() > 0);
    server.stop().await;
}

#[tokio::test]
async fn a_repeated_heartbeat_never_carries_old_endpoints() {
    let provider = FakeProvider::start().await;
    provider.state().check_in = 900_000;
    let server = Home::new().started(&provider).await;
    let before = provider.state().count("heartbeat");
    provider.state().refuse("heartbeat", 1, 503, json!({}), None);
    let heartbeat = server.heartbeat();
    let moving = async {
        eventually(&provider, |state| state.count("heartbeat") == before + 1).await;
        server.announcer.move_away();
    };
    let (heartbeat, ()) = tokio::join!(heartbeat, moving);
    heartbeat.unwrap();
    // The one that was refused, and the one with the new endpoints
    assert_eq!(provider.state().count("heartbeat"), before + 2);
    assert_eq!(connectivity(&provider.state())["candidateRevision"], 2);
    server.stop().await;
}

#[tokio::test]
async fn a_closed_host_does_not_register() {
    let provider = FakeProvider::start().await;
    let mut server = Home::new().open(&provider).await;
    let announcer = server.announcer.clone();
    provider.state().on_heartbeat = Some(Box::new(move |_| announcer.drain()));
    assert!(server.registered().await.is_err());
    assert_eq!(provider.state().heartbeats.len(), 1);
    assert_eq!(server.client.published(), None);
    server.stop().await;
}
