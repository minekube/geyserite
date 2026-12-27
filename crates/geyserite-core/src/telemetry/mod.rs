//! Tells an OpenTelemetry collector how Geyserite is doing
//!
//! No Java counterpart: Java Geyser only has the statistics of bStats.
//!
//! `docs/telemetry.md` lists what is sent. It is off until somebody names a collector. Then nothing here runs, except
//! that each session finds an empty pointer.
//!
//! The connections and sessions count for themselves. A packet touches nothing that players share, except the two
//! histograms, which are plain atomics. Every minute a task adds up what is new for each session, and sends that. The
//! end of a session does the same once more, so nothing is counted twice and a session needs nothing afterwards.
//!
//! **Labels of metrics are constants**, see [`otlp::Label`]. What a single player did is in one log record at the end of
//! their session. It is no span, as those are only sent when they end, and what stores traces expects that to be
//! seconds after they began, not hours. The login is a trace of its own, and both have the same trace id.
//!
//! # Why not the official crates
//!
//! `opentelemetry`, `opentelemetry_sdk` and `opentelemetry-otlp` 0.33 with `http-proto` and without tonic were
//! compared. They need a thread of their own for each of the three signals, as their exporters block, and another
//! `reqwest` and `prost` next to ours. They would keep their own numbers for each combination of labels, but the
//! sessions have these already. What we need of the protocol are its messages, which are stable and about 200 lines in
//! [`otlp`]. The numbers of the comparison are in `docs/telemetry.md`. The tests read what is sent with
//! `opentelemetry-proto`, so a mistake in our messages would be noticed.

mod counts;
mod exporter;
mod otlp;
mod session;
mod settings;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use parking_lot::{Mutex, RwLock};
use tokio::sync::Notify;
use uuid::Uuid;

use self::counts::{Counts, Histogram};
pub(crate) use self::exporter::Running;
use self::session::{Client, Steps, Watched};
pub(crate) use self::session::{EndReason, LoginStep, SessionTelemetry};
use self::settings::Settings;
use crate::config::PlayerIdentity;
use crate::session::GeyserSession;

/// How many logins, and how many ends of sessions, may wait for the collector. These are about 250 bytes each.
const MOST_WAITING: usize = 512;

/// From so many on the exporter doesn't wait for its time
const MANY_WAITING: usize = MOST_WAITING / 2;

/// The most characters of a player's name in a record. Those of Xbox have less.
const LONGEST_NAME: usize = 32;

/// How long to wait for the last packets to the Java server, so that they count. They have 5 seconds.
const LAST_PACKETS: Duration = Duration::from_secs(6);

const TICK_BOUNDS: &[f64] = &[0.0001, 0.00025, 0.0005, 0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25];
const TRANSLATION_BOUNDS: &[f64] = &[0.00001, 0.000025, 0.00005, 0.0001, 0.00025, 0.0005, 0.001, 0.0025, 0.01, 0.05];
const ROUND_TRIP_BOUNDS: &[f64] = &[0.01, 0.025, 0.05, 0.075, 0.1, 0.15, 0.2, 0.3, 0.5, 1.0, 2.0];
const STEP_BOUNDS: &[f64] = &[0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0, 120.0];
const LENGTH_BOUNDS: &[f64] = &[10.0, 60.0, 300.0, 900.0, 1800.0, 3600.0, 7200.0, 14400.0, 28800.0];

/// Where new sessions are counted. A reload can turn it on and off.
static CURRENT: RwLock<Option<Arc<Telemetry>>> = RwLock::new(None);

/// Everything that is sent, and what isn't sent yet
pub(crate) struct Telemetry {
    settings: Settings,
    /// In nanoseconds since 1970
    started_at: u64,
    ticks: Histogram,
    translations: Histogram,
    round_trips: Histogram,
    /// In the order of [`LoginStep::ALL`]
    steps: [Histogram; LoginStep::ALL.len()],
    lengths: Histogram,
    /// Only locked when somebody joins or leaves, and by the exporter
    state: Mutex<State>,
    /// There is much to send
    has_many: Notify,
}

#[derive(Default)]
struct State {
    sessions: Vec<Observed>,
    /// Of all sessions so far
    counts: Counts,
    joins: BTreeMap<Client, u64>,
    failed_joins: BTreeMap<(EndReason, LoginStep), u64>,
    disconnects: BTreeMap<EndReason, u64>,
    logins: VecDeque<Login>,
    ends: VecDeque<End>,
    /// Logins and ends that nobody will hear of
    lost_logins: u64,
    lost_ends: u64,
    /// By signal
    failed_exports: [u64; 3],
}

/// A session that hasn't ended
struct Observed {
    id: u64,
    session: Weak<GeyserSession>,
    /// What is in the sum already
    counted: Counts,
}

/// A login that worked or not
#[derive(Clone)]
struct Login {
    trace: [u8; 16],
    /// In nanoseconds since 1970
    started_at: u64,
    length: Duration,
    steps: Steps,
    client: Client,
    failed: Option<EndReason>,
}

/// The end of a session
#[derive(Clone)]
struct End {
    trace: [u8; 16],
    ended_at: u64,
    length: Duration,
    client: Client,
    server: String,
    port: u16,
    has_joined: bool,
    reason: EndReason,
    counts: Counts,
    player: Player,
}

/// Only what the config allows
#[derive(Clone, PartialEq, Eq)]
enum Player {
    Unnamed,
    Uuid(Uuid),
    Name(String),
}

impl Player {
    fn of(session: &GeyserSession, allowed: PlayerIdentity) -> Self {
        match allowed {
            PlayerIdentity::None => Self::Unnamed,
            // Nobody has one before the Java server says so
            PlayerIdentity::Uuid => {
                Some(session.player_uuid()).filter(|uuid| !uuid.is_nil()).map_or(Self::Unnamed, Self::Uuid)
            }
            // Without the validation of logins it can be anything
            PlayerIdentity::Name => Self::Name(session.bedrock_username().chars().take(LONGEST_NAME).collect()),
        }
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64
}

/// Counts a session from now on, if there is telemetry
pub(crate) fn watch(session: &Arc<GeyserSession>) {
    let current = CURRENT.read().clone();
    if let Some(telemetry) = current {
        telemetry.watch(session);
    }
}

/// To be called once the connection to the client is gone. Waits until the last packets to the server count.
pub(crate) async fn ended(session: Arc<GeyserSession>) {
    let Some(telemetry) = session.telemetry().watched().map(|watched| watched.telemetry.clone()) else { return };
    let server = session.downstream().read().clone();
    if let Some(server) = server {
        let written = async {
            while !server.is_written() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        let _ = tokio::time::timeout(LAST_PACKETS, written).await;
    }
    telemetry.finish(&session);
}

/// Queues something for the collector. Without room the oldest one has to go.
fn queue<T>(waiting: &mut VecDeque<T>, lost: &mut u64, new: T) {
    if waiting.len() >= MOST_WAITING {
        waiting.pop_front();
        *lost += 1;
    }
    waiting.push_back(new);
}

impl Telemetry {
    fn new(settings: Settings) -> Arc<Self> {
        Arc::new(Self {
            settings,
            started_at: unix_now(),
            ticks: Histogram::new(TICK_BOUNDS),
            translations: Histogram::new(TRANSLATION_BOUNDS),
            round_trips: Histogram::new(ROUND_TRIP_BOUNDS),
            steps: LoginStep::ALL.map(|_| Histogram::new(STEP_BOUNDS)),
            lengths: Histogram::new(LENGTH_BOUNDS),
            state: Mutex::default(),
            has_many: Notify::new(),
        })
    }

    fn watch(self: &Arc<Self>, session: &Arc<GeyserSession>) {
        session.telemetry().watch(self.clone());
        self.state.lock().sessions.push(Observed {
            id: session.session_id(),
            session: Arc::downgrade(session),
            counted: Counts::default(),
        });
    }

    fn joined(&self, session: &GeyserSession, watched: &Watched) {
        let login = Login {
            trace: watched.trace,
            started_at: watched.started_at,
            length: session.telemetry().length(),
            steps: watched.steps(),
            client: Client::of(session),
            failed: None,
        };
        self.add_steps(&login.steps);
        let mut state = self.state.lock();
        *state.joins.entry(login.client).or_default() += 1;
        self.queue_login(&mut state, login);
    }

    fn add_steps(&self, steps: &Steps) {
        for (step, start, end) in steps.done() {
            self.steps[step as usize].add(Duration::from_millis((end - start).into()));
        }
    }

    fn queue_login(&self, state: &mut State, login: Login) {
        let State { logins, lost_logins, .. } = state;
        queue(logins, lost_logins, login);
        self.tell(state);
    }

    fn tell(&self, state: &State) {
        if state.logins.len().max(state.ends.len()) >= MANY_WAITING {
            self.has_many.notify_one();
        }
    }

    /// Counts what the session did since the last time, and that it ended
    fn finish(&self, session: &GeyserSession) {
        let own = session.telemetry();
        let Some(watched) = own.watched() else { return };
        let connection = session.upstream().read().connection();
        let counts = own.counts(session, &connection);
        let (client, length, reason, steps) = (Client::of(session), own.length(), own.reason(), watched.steps());
        // Whoever never said who they are is no player, but somebody who looks for open ports
        let is_player = session.client_data().is_some();
        let server = session.remote_server();
        let end = is_player.then(|| End {
            trace: watched.trace,
            ended_at: watched.started_at + length.as_nanos() as u64,
            length,
            client,
            server: server.address.clone(),
            port: server.port,
            has_joined: watched.has_joined(),
            reason,
            counts,
            player: Player::of(session, self.settings.player_identity),
        });

        let mut state = self.state.lock();
        // The exporter may have done this already, as Geyserite ends
        let Some(index) = state.sessions.iter().position(|other| other.id == session.session_id()) else { return };
        let observed = state.sessions.swap_remove(index);
        state.counts.add_since(counts, observed.counted);
        if watched.has_joined() {
            *state.disconnects.entry(reason).or_default() += 1;
            self.lengths.add(length);
        } else {
            *state.failed_joins.entry((reason, steps.current())).or_default() += 1;
            self.add_steps(&steps);
            if is_player {
                let started_at = watched.started_at;
                let login = Login { trace: watched.trace, started_at, length, steps, client, failed: Some(reason) };
                self.queue_login(&mut state, login);
            }
        }
        if let Some(end) = end {
            let State { ends, lost_ends, .. } = &mut *state;
            queue(ends, lost_ends, end);
            self.tell(&state);
        }
    }
}
