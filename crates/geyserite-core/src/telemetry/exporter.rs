//! Sends the telemetry to the collector, now and then
//!
//! No Java counterpart: Java Geyser only has the statistics of bStats.
//!
//! Nothing waits for this. If the collector is slow or gone, only what waits here is lost, and that is counted. The
//! metrics are sums since the start, so a request that fails loses nothing of them.

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use flate2::write::GzEncoder;
use flate2::Compression;
use reqwest::header::{CONTENT_ENCODING, CONTENT_TYPE};
use reqwest::{redirect, StatusCode};
use tokio::task::JoinHandle;
use tokio::time::{interval_at, timeout, Instant, MissedTickBehavior};

use super::counts::{Counts, COUNTERS};
use super::otlp::{self, request, Kind, Label, Message, Metric, Metrics, Number, Period, Value};
use super::session::{EndReason, LoginStep};
use super::settings::{Settings, Signal, Target};
use super::{unix_now, Client, End, Login, Player, Telemetry, CURRENT};
use crate::config::TelemetryConfig;
use crate::statistics::{peak_bytes, ProcessStatistics};
use crate::util::build_data;

/// How many logins or ends of sessions are sent at once
const TOGETHER: usize = 64;

/// How long Geyserite waits for the collector when it ends
const LAST_EXPORT: Duration = Duration::from_secs(2);

/// The most of an answer that is read. It tells what the collector doesn't want.
const ANSWER: usize = 4096;

/// Sends the telemetry until it is stopped
pub(crate) struct Running {
    exporter: Arc<Exporter>,
    task: JoinHandle<()>,
}

pub(super) struct Exporter {
    pub telemetry: Arc<Telemetry>,
    client: reqwest::Client,
    /// Whether the last request failed, by signal, so that this is only logged once
    fails: [AtomicBool; 3],
}

/// The next message with logins or ends
struct Waiting {
    /// How many are in it
    count: usize,
    /// How many were lost up to now
    lost_before: u64,
    message: Vec<u8>,
}

/// What became of a request
enum Outcome {
    /// The collector took all but so many of the points, spans or records
    Sent { rejected: u64 },
    /// The collector will never take this
    Refused,
    /// It may work later
    Failed,
}

impl Running {
    /// Starts if the config or the environment names a collector. From now on sessions are counted.
    pub fn start(config: &TelemetryConfig) -> Option<Self> {
        let settings = Settings::read(config, |name| std::env::var(name).ok())?;
        let exporter = match Exporter::new(settings) {
            Ok(exporter) => Arc::new(exporter),
            Err(_) => {
                tracing::error!("Could not start the telemetry");
                return None;
            }
        };
        *CURRENT.write() = Some(exporter.telemetry.clone());
        // Not where, as the address can have a password in it
        tracing::info!(
            "Telemetry is on. It goes to an OpenTelemetry collector every {:?}",
            exporter.telemetry.settings.interval
        );
        Some(Self { task: tokio::spawn(exporter.clone().run()), exporter })
    }

    /// Whoever is still here has to leave, also those who are in the middle of their login
    pub fn shuts_down(&self) {
        self.exporter.telemetry.shuts_down();
    }

    /// Sends the rest, unless the collector takes too long
    pub async fn stop(self) {
        *CURRENT.write() = None;
        self.task.abort();
        // It must not send anything at the same time
        let _ = self.task.await;
        self.exporter.stop().await;
    }
}

impl Exporter {
    pub fn new(settings: Settings) -> reqwest::Result<Self> {
        let client = reqwest::Client::builder()
            // The headers are only for the collector
            .redirect(redirect::Policy::none())
            .http1_only()
            .pool_max_idle_per_host(1)
            .user_agent(format!("OTel-OTLP-Exporter-Geyserite/{}", build_data::VERSION))
            .build()?;
        Ok(Self { telemetry: Telemetry::new(settings), client, fails: Default::default() })
    }

    async fn run(self: Arc<Self>) {
        let period = self.telemetry.settings.interval;
        let mut interval = interval_at(Instant::now() + period, period);
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = interval.tick() => self.export().await,
                // While the collector is gone, not each player who leaves should be a reason to try it again
                () = self.telemetry.has_many.notified(), if !self.fails_with_records() => self.export_records().await,
            }
        }
    }

    fn fails_with_records(&self) -> bool {
        [Signal::Traces, Signal::Logs].iter().any(|signal| self.fails[*signal as usize].load(Ordering::Relaxed))
    }

    pub async fn stop(&self) {
        self.telemetry.shuts_down();
        for session in self.telemetry.sessions() {
            self.telemetry.finish(&session);
        }
        let _ = timeout(LAST_EXPORT, self.export()).await;
    }

    pub async fn export(&self) {
        self.export_records().await;
        // Last, as they tell what became of the others
        if self.telemetry.settings.targets[Signal::Metrics as usize].is_some() {
            self.send(Signal::Metrics, self.telemetry.metrics()).await;
        }
    }

    async fn export_records(&self) {
        self.export_all(Signal::Traces).await;
        self.export_all(Signal::Logs).await;
    }

    /// Sends what waits for a signal until nothing is left or it fails
    async fn export_all(&self, signal: Signal) {
        while let Some(Waiting { count, lost_before, message }) = self.telemetry.waiting(signal) {
            let outcome = match self.telemetry.settings.targets[signal as usize] {
                Some(_) => self.send(signal, message).await,
                None => Outcome::Sent { rejected: 0 },
            };
            match outcome {
                // A login has several spans
                Outcome::Sent { rejected } => {
                    self.telemetry.done(signal, count, lost_before, rejected.min(count as u64));
                }
                Outcome::Refused => self.telemetry.done(signal, count, lost_before, count as u64),
                Outcome::Failed => return,
            }
        }
    }

    async fn send(&self, signal: Signal, message: Vec<u8>) -> Outcome {
        let Some(target) = &self.telemetry.settings.targets[signal as usize] else {
            return Outcome::Sent { rejected: 0 };
        };
        let (outcome, problem) = match self.post(target, message).await {
            Ok((status, answer)) if status.is_success() => match otlp::rejected(&answer) {
                0 => (Outcome::Sent { rejected: 0 }, None),
                // Not why, as anything can be in that text
                rejected => (Outcome::Sent { rejected }, Some(format!("it rejects {rejected} of them"))),
            },
            // As the specification says, only these are tried again
            Ok((status, _)) if matches!(status.as_u16(), 429 | 502 | 503 | 504) => {
                (Outcome::Failed, Some(format!("it answered {}", status.as_u16())))
            }
            Ok((status, _)) => (Outcome::Refused, Some(format!("it answered {}", status.as_u16()))),
            // Not the error itself, as it has the address in it
            Err(error) if error.is_timeout() => (Outcome::Failed, Some("it takes too long".to_owned())),
            Err(_) => (Outcome::Failed, Some("it can't be reached".to_owned())),
        };
        if problem.is_some() {
            self.telemetry.state.lock().failed_exports[signal as usize] += 1;
        }
        let failed_before = self.fails[signal as usize].swap(problem.is_some(), Ordering::Relaxed);
        match problem {
            Some(problem) if !failed_before => {
                tracing::warn!("The telemetry collector doesn't get the {}, {problem}", signal.name());
            }
            None if failed_before => tracing::info!("The telemetry collector gets the {} again", signal.name()),
            _ => {}
        }
        outcome
    }

    async fn post(&self, target: &Target, message: Vec<u8>) -> reqwest::Result<(StatusCode, Vec<u8>)> {
        let mut request = self
            .client
            .post(target.url.clone())
            .headers(target.headers.clone())
            .header(CONTENT_TYPE, "application/x-protobuf")
            .timeout(target.timeout);
        request = if target.is_compressed {
            request.header(CONTENT_ENCODING, "gzip").body(compressed(&message))
        } else {
            request.body(message)
        };
        let mut answer = request.send().await?;
        let mut read = Vec::new();
        while let Ok(Some(part)) = answer.chunk().await {
            if read.len() + part.len() > ANSWER {
                break;
            }
            read.extend_from_slice(&part);
        }
        Ok((answer.status(), read))
    }
}

fn compressed(message: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    // A Vec takes everything
    let _ = encoder.write_all(message);
    encoder.finish().unwrap_or_default()
}

const fn metric(name: &'static str, unit: &'static str, description: &'static str) -> Metric {
    Metric { name, unit, description }
}

impl Telemetry {
    pub(super) fn shuts_down(&self) {
        self.sessions().iter().for_each(|session| session.telemetry().ends_because(EndReason::Shutdown));
    }

    fn sessions(&self) -> Vec<Arc<crate::session::GeyserSession>> {
        // Without the lock, as the sessions have some of their own
        self.state.lock().sessions.iter().filter_map(|observed| observed.session.upgrade()).collect()
    }

    /// The next logins or ends for a signal
    fn waiting(&self, signal: Signal) -> Option<Waiting> {
        let state = self.state.lock();
        let (logins, ends, lost_before): (Vec<Login>, Vec<End>, u64) = match signal {
            Signal::Traces => (state.logins.iter().take(TOGETHER).cloned().collect(), Vec::new(), state.lost_logins),
            _ => (Vec::new(), state.ends.iter().take(TOGETHER).cloned().collect(), state.lost_ends),
        };
        drop(state);
        let count = logins.len() + ends.len();
        (count > 0).then(|| {
            let message = request(&self.settings.resource, build_data::VERSION, |scope| {
                logins.iter().for_each(|login| write_login(scope, login));
                ends.iter().for_each(|end| write_end(scope, end));
            });
            Waiting { count, lost_before, message }
        })
    }

    /// The first ones that waited are gone, and `lost` of them for good
    fn done(&self, signal: Signal, count: usize, lost_before: u64, lost: u64) {
        let state = &mut *self.state.lock();
        let lost_sum = if signal == Signal::Traces { &mut state.lost_logins } else { &mut state.lost_ends };
        // The first of them had to go already if too many came meanwhile
        let gone = usize::try_from(*lost_sum - lost_before).unwrap_or(usize::MAX);
        *lost_sum += lost;
        let left = count.saturating_sub(gone);
        if signal == Signal::Traces {
            _ = state.logins.drain(..left);
        } else {
            _ = state.ends.drain(..left);
        }
    }

    /// Adds up what is new for each session
    fn count_sessions(&self) -> Vec<(Client, bool)> {
        let mut clients = Vec::new();
        let mut counted = Vec::new();
        for session in self.sessions() {
            let Some(watched) = session.telemetry().watched() else { continue };
            let connection = session.upstream().read().connection();
            counted.push((session.session_id(), session.telemetry().counts(&session, &connection)));
            clients.push((Client::of(&session), watched.has_joined()));
            let ping = connection.ping();
            if !ping.is_zero() {
                self.round_trips.add(ping);
            }
        }
        let state = &mut *self.state.lock();
        // One whose task ended with a panic
        state.sessions.retain(|observed| observed.session.strong_count() > 0);
        for (id, counts) in counted {
            // Not if the session ended meanwhile, as everything of it was counted then
            if let Some(observed) = state.sessions.iter_mut().find(|observed| observed.id == id) {
                state.counts.add_since(counts, observed.counted);
                observed.counted = observed.counted.most(counts);
            }
        }
        clients
    }

    pub(super) fn metrics(&self) -> Vec<u8> {
        let clients = self.count_sessions();
        let process = ProcessStatistics::without_ticks();
        request(&self.settings.resource, build_data::VERSION, |scope| {
            let period = Period { start: self.started_at, now: unix_now() };
            let mut metrics = Metrics { message: scope, period };
            self.write_players(&mut metrics, &clients);
            self.write_counts(&mut metrics);
            self.write_durations(&mut metrics);
            write_process(&mut metrics, &process);
        })
    }

    fn write_players(&self, metrics: &mut Metrics, clients: &[(Client, bool)]) {
        const PLAYERS: Metric = metric("geyserite.players", "{player}", "Players in the game");
        const JOINING: Metric =
            metric("geyserite.players.joining", "{player}", "Connections that aren't in the game yet");
        const CLIENTS: Metric = metric("geyserite.clients", "{player}", "Players in the game by what they use");
        const JOINS: Metric = metric("geyserite.joins", "{player}", "Players who got into the game");
        const FAILED: Metric = metric(
            "geyserite.joins.failed",
            "{player}",
            "Connections that ended before that, by why and in which step",
        );
        const DISCONNECTS: Metric = metric("geyserite.disconnects", "{player}", "Players who left the game, by why");

        // A collector goes on with the last number for minutes if there is none anymore, so those that left count as 0
        let mut players: BTreeMap<Client, u64> = self.state.lock().joins.keys().map(|client| (*client, 0)).collect();
        for (client, _) in clients.iter().filter(|(_, has_joined)| *has_joined) {
            *players.entry(*client).or_default() += 1;
        }
        let count: u64 = players.values().sum();
        amount(metrics, &PLAYERS, count);
        amount(metrics, &JOINING, clients.len() as u64 - count);
        let by_client = |clients: &BTreeMap<Client, u64>| -> Vec<([Label; 3], u64)> {
            clients.iter().map(|(client, count)| (client.labels(), *count)).collect()
        };
        let (joins, failed, disconnects) = {
            let state = self.state.lock();
            let failed: Vec<_> = state
                .failed_joins
                .iter()
                .map(|((reason, step), count)| ([(ERROR, reason.name()), label_of(*step)], *count))
                .collect();
            let disconnects: Vec<_> =
                state.disconnects.iter().map(|(reason, count)| ([(REASON, reason.name())], *count)).collect();
            (by_client(&state.joins), failed, disconnects)
        };
        numbers(metrics, &CLIENTS, Kind::Amount, &by_client(&players));
        numbers(metrics, &JOINS, Kind::Counter, &joins);
        numbers(metrics, &FAILED, Kind::Counter, &failed);
        numbers(metrics, &DISCONNECTS, Kind::Counter, &disconnects);
    }

    fn write_counts(&self, metrics: &mut Metrics) {
        const LOST: Metric =
            metric("geyserite.telemetry.lost", "{record}", "Logins and ends of sessions that the collector never got");
        const FAILED: Metric =
            metric("geyserite.telemetry.failed", "{request}", "Requests to the collector that failed");

        let (Counts(counts), lost, failed) = {
            let state = self.state.lock();
            (state.counts, [state.lost_logins, state.lost_ends], state.failed_exports)
        };
        let mut index = 0;
        for counters in COUNTERS.chunk_by(|one, other| one.metric.name == other.metric.name) {
            let points = counters.iter().zip(&counts[index..]);
            metrics.numbers(
                &counters[0].metric,
                Kind::Counter,
                points.map(|(counter, count)| (counter.labels, Number::Whole(*count))),
            );
            index += counters.len();
        }
        let signal = |signal: Signal| [("signal", signal.name())];
        numbers(metrics, &LOST, Kind::Counter, &[(signal(Signal::Traces), lost[0]), (signal(Signal::Logs), lost[1])]);
        numbers(metrics, &FAILED, Kind::Counter, &Signal::ALL.map(|it| (signal(it), failed[it as usize])));
    }

    fn write_durations(&self, metrics: &mut Metrics) {
        const TICKS: Metric = metric("geyserite.tick.duration", "s", "How long the ticks of the sessions take");
        const TRANSLATIONS: Metric =
            metric("geyserite.translation.duration", "s", "How long it takes to translate a packet of the Java server");
        const ROUND_TRIPS: Metric =
            metric("geyserite.client.round_trip", "s", "The way to the clients and back, once for each and export");
        const LENGTHS: Metric = metric("geyserite.session.duration", "s", "How long players stayed");
        const STEPS: Metric = metric("geyserite.login.step.duration", "s", "How long the steps of a login take");

        let all = [
            (&TICKS, &self.ticks),
            (&TRANSLATIONS, &self.translations),
            (&ROUND_TRIPS, &self.round_trips),
            (&LENGTHS, &self.lengths),
        ];
        for (metric, histogram) in all {
            metrics.durations(metric, [(&[][..], histogram.durations())]);
        }
        let labels = LoginStep::ALL.map(|step| [label_of(step)]);
        metrics.durations(
            &STEPS,
            labels.iter().zip(&self.steps).map(|(labels, histogram)| (&labels[..], histogram.durations())),
        );
    }
}

const REASON: &str = "geyserite.disconnect.reason";

fn label_of(step: LoginStep) -> Label {
    ("geyserite.login.step", step.name())
}

fn numbers<const LABELS: usize>(metrics: &mut Metrics, metric: &Metric, kind: Kind, points: &[([Label; LABELS], u64)]) {
    metrics.numbers(metric, kind, points.iter().map(|(labels, count)| (&labels[..], Number::Whole(*count))));
}

fn amount(metrics: &mut Metrics, metric: &Metric, amount: u64) {
    numbers(metrics, metric, Kind::Amount, &[([], amount)]);
}

fn write_process(metrics: &mut Metrics, process: &ProcessStatistics) {
    let memory = process.memory;
    let amounts = [
        (metric("process.memory.usage", "By", "Memory that the process has"), process.resident_bytes),
        (metric("geyserite.memory.peak", "By", "The most it ever had"), peak_bytes()),
        (
            metric("geyserite.memory.limit", "By", "What it may have, usually as the limit of its container"),
            memory.map(|it| it.limit),
        ),
        (metric("geyserite.memory.limited", "By", "What counts for that limit"), memory.map(|it| it.used)),
        (metric("geyserite.chunks.cached", "{chunk}", "Chunks that sessions remember"), Some(process.chunks as u64)),
        (
            metric("geyserite.chunks.memory", "By", "Memory for their blocks"),
            Some(process.chunk_bytes.in_memory as u64),
        ),
        (
            metric("geyserite.chunks.file", "By", "Their blocks that are in the file, as nobody reads them"),
            Some(process.chunk_bytes.in_file as u64),
        ),
        (
            metric(
                "geyserite.stored.memory",
                "By",
                "Memory for what else is stored, mostly batches that wait for slow clients",
            ),
            Some(process.other_bytes.in_memory as u64),
        ),
        (metric("geyserite.stored.file", "By", "The same in the file"), Some(process.other_bytes.in_file as u64)),
        (
            metric("geyserite.file.size", "By", "The length of the file with both. It can have holes"),
            Some(process.file_bytes.into()),
        ),
        (metric("geyserite.entities", "{entity}", "Entities that sessions know"), Some(process.entities as u64)),
        (
            metric("geyserite.bedrock.waiting", "By", "What waits for the clients"),
            Some(process.queued_bytes_to_clients as u64),
        ),
        (
            metric("geyserite.bedrock.waiting.packets", "{packet}", "The same in packets"),
            Some(process.queued_to_clients as u64),
        ),
        (
            metric("geyserite.translation.waiting", "By", "What waits to be translated"),
            Some(process.waiting_bytes as u64),
        ),
        (
            metric("geyserite.java.waiting.packets", "{packet}", "What waits for the Java servers"),
            Some(process.queued_to_servers as u64),
        ),
    ];
    for (metric, bytes) in &amounts {
        if let Some(bytes) = bytes {
            amount(metrics, metric, *bytes);
        }
    }
    const PROCESSOR: Metric = metric("process.cpu.time", "s", "Time of the processor since the start");
    metrics.numbers(&PROCESSOR, Kind::Counter, [(&[][..], Number::Seconds(process.processor_time.as_secs_f64()))]);
}

const INTERNAL: u64 = 1;
const SERVER: u64 = 2;

fn write_span(
    scope: &mut Message,
    trace: &[u8; 16],
    (id, parent): (&[u8], &[u8]),
    (name, kind): (&str, u64),
    (start, end): (u64, u64),
    attributes: &[(&str, Value)],
) {
    let failed = attributes.iter().any(|(name, _)| *name == ERROR);
    scope.message(2, |span| {
        span.bytes(1, trace);
        span.bytes(2, id);
        span.bytes(4, parent);
        span.text(5, name);
        span.number(6, kind);
        span.fixed64(7, start);
        span.fixed64(8, end);
        attributes.iter().for_each(|(name, value)| span.attribute(9, name, value));
        // Error, or not set
        span.message(15, |status| status.number(3, if failed { 2 } else { 0 }));
    });
}

const ERROR: &str = "error.type";

/// The login is a span with one for each step in it
fn write_login(scope: &mut Message, login: &Login) {
    let root = &login.trace[..8];
    let time = |milliseconds: u32| login.started_at + u64::from(milliseconds) * 1_000_000;
    let end = login.started_at + login.length.as_nanos() as u64;
    let failed = login.failed.map(|reason| (ERROR, Value::from(reason.name())));

    let mut attributes: Vec<_> = login.client.labels().map(|(name, value)| (name, Value::from(value))).into();
    attributes.extend(failed.clone());
    write_span(scope, &login.trace, (root, &[]), ("login", SERVER), (login.started_at, end), &attributes);

    let mut last = login.started_at;
    let id = |step: LoginStep| {
        // Always the same, as the collector may get it twice
        let mut id = <[u8; 8]>::try_from(&login.trace[8..]).expect("the other half");
        id[7] = id[7].wrapping_add(step as u8);
        id
    };
    for (step, start, end) in login.steps.done() {
        write_span(scope, &login.trace, (&id(step), root), (step.name(), INTERNAL), (time(start), time(end)), &[]);
        last = time(end);
    }
    if let Some(failed) = failed {
        let step = login.steps.current();
        write_span(scope, &login.trace, (&id(step), root), (step.name(), INTERNAL), (last, end.max(last)), &[failed]);
    }
}

fn write_end(scope: &mut Message, end: &End) {
    const INFO: u64 = 9;
    const NAME: &str = "geyserite.session.end";

    let mut attributes: Vec<(&str, Value)> = end.client.labels().map(|(name, value)| (name, Value::from(value))).into();
    attributes.extend([
        ("geyserite.session.duration", Value::Seconds(end.length.as_secs_f64())),
        ("geyserite.session.joined", Value::Flag(end.has_joined)),
        (REASON, end.reason.name().into()),
        ("server.address", end.server.as_str().into()),
        ("server.port", Value::Number(end.port.into())),
    ]);
    attributes
        .extend(COUNTERS.iter().zip(end.counts.0).map(|(counter, count)| (counter.attribute, Value::Number(count))));
    match &end.player {
        Player::Unnamed => {}
        Player::Uuid(uuid) => attributes.push(("geyserite.player.uuid", Value::Text(uuid.to_string()))),
        Player::Name(name) => attributes.push(("geyserite.player.name", name.as_str().into())),
    }
    scope.message(2, |record| {
        record.fixed64(1, end.ended_at);
        record.number(2, INFO);
        record.text(3, "INFO");
        record.message(5, |body| body.text(1, "A session ended"));
        attributes.iter().for_each(|(name, value)| record.attribute(6, name, value));
        record.bytes(9, &end.trace);
        record.bytes(10, &end.trace[..8]);
        record.fixed64(11, end.ended_at);
        record.text(12, NAME);
    });
}
