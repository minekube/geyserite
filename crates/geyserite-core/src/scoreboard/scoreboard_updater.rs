//! Limits how often Bedrock is updated when the Java server sends a lot of scoreboard packets.
//!
//! Every packet updates Bedrock right away, until there are too many of them in a second. Then
//! the packets only change our state, and this sends the result a few times per second.
//!
//! Ported from: org/geysermc/geyser/scoreboard/ScoreboardUpdater.java

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use crate::geyser::Geyser;
use crate::privacy::runtime_detail;
use crate::session::event_loop::panic_message;
use crate::session::{GeyserSession, SessionManager};
use crate::text::GeyserLocale;

const SECOND_SCORE_PACKETS_PER_SECOND_THRESHOLD: u32 = 250;

const FIRST_TIME_BETWEEN_UPDATES: Duration = Duration::from_millis(250);
const SECOND_TIME_BETWEEN_UPDATES: Duration = Duration::from_millis(1000);
const PACKETS_RESET_TIME: Duration = Duration::from_secs(1);
const TIME_BETWEEN_LOGS: Duration = Duration::from_secs(60);

/// With this many packets per second we don't update Bedrock for each of them anymore.
fn first_score_packets_per_second_threshold() -> u32 {
    static THRESHOLD: OnceLock<u32> = OnceLock::new();
    *THRESHOLD.get_or_init(|| {
        let config = Geyser::try_instance().map_or_else(Default::default, Geyser::config);
        // A negative number is reached by any number of packets, like 0
        let threshold = u32::try_from(config.advanced.scoreboard_packet_threshold).unwrap_or(0);
        threshold.min(SECOND_SCORE_PACKETS_PER_SECOND_THRESHOLD)
    })
}

/// Counts the scoreboard packets of a session.
#[derive(Default)]
pub struct ScoreboardSession {
    /// The packets since the last reset
    pending_packets_per_second: AtomicU32,
    /// The packets in the second before that
    packets_per_second: AtomicU32,
    last_update: Mutex<Option<Instant>>,
    last_log: Mutex<Option<Instant>>,
}

impl ScoreboardSession {
    /// Counts a packet. Returns whether it has to update Bedrock, otherwise the
    /// [`ScoreboardUpdater`] does it.
    pub fn count_packet(&self) -> bool {
        let pending = self.pending_packets_per_second.fetch_add(1, Ordering::Relaxed) + 1;
        let packets = pending.max(self.packets_per_second.load(Ordering::Relaxed));
        packets < first_score_packets_per_second_threshold()
    }

    /// Starts a new second. Returns whether packets update Bedrock on their own again.
    pub(super) fn reset_packets_per_second(&self, threshold: u32) -> bool {
        let new = self.pending_packets_per_second.swap(0, Ordering::Relaxed);
        let old = self.packets_per_second.swap(new, Ordering::Relaxed);
        old >= threshold && new < threshold
    }
}

pub struct ScoreboardUpdater {
    shutdown: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl ScoreboardUpdater {
    pub fn start(sessions: Arc<SessionManager>) -> std::io::Result<Self> {
        let shutdown = Arc::new(AtomicBool::new(false));
        let should_stop = shutdown.clone();
        let thread = thread::Builder::new().name("Scoreboard updater".to_string()).spawn(move || {
            let mut schedule = Schedule::new(Instant::now());
            while !should_stop.load(Ordering::Acquire) {
                let time_left = schedule.time_till_next_action(Instant::now());
                if time_left.is_zero() {
                    schedule.run(&sessions.all_sessions(), Instant::now());
                } else {
                    thread::park_timeout(time_left);
                }
            }
        })?;
        Ok(Self { shutdown, thread })
    }

    pub fn shutdown(self) {
        self.shutdown.store(true, Ordering::Release);
        self.thread.thread().unpark();
    }
}

struct Schedule {
    last_update: Instant,
    last_packets_reset: Instant,
    threshold: u32,
}

impl Schedule {
    fn new(now: Instant) -> Self {
        let threshold = first_score_packets_per_second_threshold();
        Self { last_update: now, last_packets_reset: now, threshold }
    }

    fn time_till_next_action(&self, now: Instant) -> Duration {
        let until_update = (self.last_update + FIRST_TIME_BETWEEN_UPDATES).saturating_duration_since(now);
        let until_reset = (self.last_packets_reset + PACKETS_RESET_TIME).saturating_duration_since(now);
        until_update.min(until_reset)
    }

    fn run(&mut self, sessions: &[Arc<GeyserSession>], now: Instant) {
        if now.duration_since(self.last_packets_reset) >= PACKETS_RESET_TIME {
            self.last_packets_reset = now;
            for_each(sessions, |session| {
                // Send what is left before the packets take over
                if session.world_cache().scoreboard_session().reset_packets_per_second(self.threshold) {
                    session.scoreboard().on_update(session);
                }
            });
        }

        if now.duration_since(self.last_update) >= FIRST_TIME_BETWEEN_UPDATES {
            self.last_update = now;
            for_each(sessions, |session| self.update(session, now));
        }
    }

    fn update(&self, session: &GeyserSession, now: Instant) {
        let scoreboard_session = session.world_cache().scoreboard_session();
        let packets = scoreboard_session.packets_per_second.load(Ordering::Relaxed);
        if packets < self.threshold {
            return;
        }
        let (threshold, time_between_updates) = if packets >= SECOND_SCORE_PACKETS_PER_SECOND_THRESHOLD {
            (SECOND_SCORE_PACKETS_PER_SECOND_THRESHOLD, SECOND_TIME_BETWEEN_UPDATES)
        } else {
            (self.threshold, FIRST_TIME_BETWEEN_UPDATES)
        };
        if !is_over(&scoreboard_session.last_update, now, time_between_updates) {
            return;
        }
        session.scoreboard().on_update(session);

        let debug_mode = Geyser::try_instance().is_some_and(|geyser| geyser.config().debug_mode);
        if debug_mode && is_over(&scoreboard_session.last_log, now, TIME_BETWEEN_LOGS) {
            let name = crate::privacy::runtime_detail(&session.username()).to_string();
            let reached = GeyserLocale::get_locale_string_log_args(
                "geyser.scoreboard.updater.threshold_reached.log",
                &[&name, &threshold.to_string(), &packets.to_string()],
            );
            let decrease = GeyserLocale::get_locale_string_log_args(
                "geyser.scoreboard.updater.threshold_reached",
                &[&time_between_updates.as_secs_f64().to_string()],
            );
            tracing::info!("{reached}{decrease}");
        }
    }
}

/// There is one thread for all players, so what fails for one of them must not end it.
fn for_each(sessions: &[Arc<GeyserSession>], action: impl Fn(&GeyserSession)) {
    for session in sessions {
        if let Err(panic) = catch_unwind(AssertUnwindSafe(|| action(session))) {
            tracing::error!(
                "Error while translating scoreboard information! {}",
                runtime_detail(panic_message(&*panic))
            );
        }
    }
}

/// Whether the time since the last action has passed. If it did, the action happens now.
fn is_over(last: &Mutex<Option<Instant>>, now: Instant, time: Duration) -> bool {
    let mut last = last.lock();
    let over = last.is_none_or(|last| now.duration_since(last) >= time);
    if over {
        *last = Some(now);
    }
    over
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::packets::clientbound::{ScoreType, ScoreboardPosition};

    use super::*;

    /// The packets that an update of the session causes, for each of the steps of `millis`
    async fn sent_at(packets_per_second: u32, millis: &[u64]) -> Vec<bool> {
        let session = Arc::new(GeyserSession::for_test().await);
        let start = Instant::now();
        let mut schedule = Schedule::new(start);
        session.world_cache().scoreboard_session().packets_per_second.store(packets_per_second, Ordering::Relaxed);
        {
            let mut scoreboard = session.scoreboard();
            scoreboard.register_new_objective("sidebar");
            scoreboard.display_objective(&session, "sidebar", ScoreboardPosition::Sidebar);
            scoreboard.on_update(&session);
        }
        session.sent_packets.lock().clear();

        let mut sent = Vec::new();
        for (index, &millis) in millis.iter().enumerate() {
            let title = format!("\"{index}\"");
            session.scoreboard().update_objective(&session, "sidebar", &title, ScoreType::Integer, None);
            schedule.run(std::slice::from_ref(&session), start + Duration::from_millis(millis));
            sent.push(!std::mem::take(&mut *session.sent_packets.lock()).is_empty());
        }
        sent
    }

    #[tokio::test]
    async fn busy_sessions_are_updated_in_intervals() {
        // Calm sessions update on their own
        assert_eq!(sent_at(19, &[250, 500, 750]).await, [false, false, false]);
        assert_eq!(sent_at(20, &[249, 250, 400, 500, 750]).await, [false, true, false, true, true]);
        // Even more packets, even fewer updates
        assert_eq!(sent_at(250, &[250, 500, 750]).await, [true, false, false]);
    }

    #[tokio::test]
    async fn a_session_that_fails_does_not_stop_the_others() {
        let broken = Arc::new(GeyserSession::for_test().await);
        let other = Arc::new(GeyserSession::for_test().await);
        for_each(&[broken.clone(), other.clone()], |session| {
            session.set_world_name("updated".into());
            assert!(!std::ptr::eq(session, &*broken), "this is meant to happen");
            session.set_world_name("done".into());
        });
        assert_eq!((broken.world_name(), other.world_name()), ("updated".into(), "done".into()));
    }

    #[tokio::test]
    async fn a_session_that_calmed_down_gets_what_is_left() {
        // The second is over, with less packets than before
        assert_eq!(sent_at(20, &[1000]).await, [true]);
        assert_eq!(sent_at(19, &[1000]).await, [false]);
    }
}
