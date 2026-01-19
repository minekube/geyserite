//! Scoreboard update throttling system
//!
//! Ported from: org/geysermc/geyser/scoreboard/ScoreboardUpdater.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/ScoreboardUpdater.java
//!
//! This module implements scoreboard update rate limiting to prevent
//! overwhelming Bedrock clients with scoreboard packets. When servers
//! send many scoreboard updates (e.g., fast-updating sidebar), this
//! throttles updates to 4/second or 1/second based on packet rate.

use crate::geyser::Geyser;
use crate::session::GeyserSession;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// Second threshold for scoreboard packets per second (fixed at 250)
pub const SECOND_SCORE_PACKETS_PER_SECOND_THRESHOLD: i32 = 250;

/// First millis between updates (4 updates per second)
const FIRST_MILLIS_BETWEEN_UPDATES: u64 = 250;

/// Second millis between updates (1 update per second)
const SECOND_MILLIS_BETWEEN_UPDATES: u64 = 1000;

/// Global shutdown flag for scoreboard updater
static SHUTDOWN: AtomicBool = AtomicBool::new(false);

/// Scoreboard update throttling thread
///
/// Manages scoreboard update rate limiting based on packet load
pub struct ScoreboardUpdater;

impl ScoreboardUpdater {
    /// Get the first threshold from config (capped at SECOND threshold)
    pub fn first_score_packets_per_second_threshold() -> i32 {
        let config = Geyser::instance().config();
        config
            .advanced
            .scoreboard_packet_threshold
            .min(SECOND_SCORE_PACKETS_PER_SECOND_THRESHOLD as u32) as i32
    }

    /// Initialize and start the scoreboard updater thread
    pub fn init() {
        SHUTDOWN.store(false, Ordering::SeqCst);
        thread::spawn(|| {
            Self::run();
        });
    }

    /// Signal shutdown to the updater thread
    pub fn shutdown() {
        SHUTDOWN.store(true, Ordering::SeqCst);
    }

    /// Main update loop
    ///
    /// This loop runs continuously, performing two main tasks:
    /// 1. Every second: Reset packets-per-second counters and push updates if rate dropped
    /// 2. Every 250ms: Check packet rate and trigger throttled updates for high-rate sessions
    fn run() {
        let geyser = Geyser::instance();
        let debug_enabled = geyser.config().debug_mode;
        let first_threshold = Self::first_score_packets_per_second_threshold();

        let mut last_update = Instant::now();
        let mut last_packets_per_second_update = Instant::now();

        while !SHUTDOWN.load(Ordering::SeqCst) {
            // Check for time till next action first - sleep if we're ahead
            let time_till_next_action = Self::get_time_till_next_action(
                last_update,
                last_packets_per_second_update,
            );
            if time_till_next_action > 0 {
                thread::sleep(Duration::from_millis(time_till_next_action as u64));
                continue;
            }

            let current_time = Instant::now();

            // Reset score-packets per second every second
            if current_time.duration_since(last_packets_per_second_update).as_millis() >= 1000 {
                last_packets_per_second_update = current_time;

                let sessions = geyser.session_manager().all_sessions();
                for session in sessions.iter() {
                    // Get scoreboard session from the session's world cache
                    // The scoreboard_session tracks packet rate for throttling
                    // TODO: Connect WorldCache.scoreboard_session to ScoreboardSession
                    // For now, skip throttling checks until integration is complete
                    let world_cache = session.world_cache();
                    if let Some(scoreboard_session) = world_cache.scoreboard_session() {
                        let old_pps = scoreboard_session.packets_per_second();
                        let new_pps = scoreboard_session
                            .pending_packets_per_second()
                            .swap(0, Ordering::SeqCst);
                        scoreboard_session.set_packets_per_second(new_pps);

                        // If rate dropped below threshold, push any pending updates
                        if old_pps >= first_threshold && new_pps < first_threshold {
                            session.scoreboard().on_update(session);
                        }
                    }
                }
            }

            // Throttled update check every FIRST_MILLIS_BETWEEN_UPDATES
            if current_time.duration_since(last_update).as_millis()
                >= FIRST_MILLIS_BETWEEN_UPDATES as u128
            {
                last_update = current_time;

                let sessions = geyser.session_manager().all_sessions();
                for session in sessions.iter() {
                    let world_cache = session.world_cache();
                    if let Some(scoreboard_session) = world_cache.scoreboard_session() {
                        let pps = scoreboard_session.packets_per_second();

                        // Only throttle sessions that exceeded first threshold
                        if pps >= first_threshold {
                            let reached_second_threshold =
                                pps >= SECOND_SCORE_PACKETS_PER_SECOND_THRESHOLD;

                            let millis_between_updates = if reached_second_threshold {
                                SECOND_MILLIS_BETWEEN_UPDATES
                            } else {
                                FIRST_MILLIS_BETWEEN_UPDATES
                            };

                            let now_millis = current_time
                                .duration_since(Instant::now())
                                .as_millis() as u64;

                            if now_millis.saturating_sub(scoreboard_session.last_update_millis())
                                >= millis_between_updates
                            {
                                session.scoreboard().on_update(session);
                                scoreboard_session.set_last_update_now();

                                // Debug logging every minute
                                if debug_enabled
                                    && now_millis.saturating_sub(scoreboard_session.last_log_millis())
                                        >= 60000
                                {
                                    let threshold = if reached_second_threshold {
                                        SECOND_SCORE_PACKETS_PER_SECOND_THRESHOLD
                                    } else {
                                        first_threshold
                                    };

                                    tracing::info!(
                                        "Scoreboard throttling for {}: threshold={}, pps={}, interval={}s",
                                        session.bedrock_username(),
                                        threshold,
                                        pps,
                                        millis_between_updates as f64 / 1000.0
                                    );

                                    scoreboard_session.set_last_log_now();
                                }
                            }
                        }
                    }
                }
            }

            if debug_enabled {
                let time_spent = current_time.elapsed();
                if time_spent.as_millis() > 0 {
                    let sessions = geyser.session_manager().all_sessions();
                    tracing::info!(
                        "Scoreboard updater: took {} ms. Updated {} players",
                        time_spent.as_millis(),
                        sessions.len()
                    );
                }
            }
        }
    }

    /// Calculate time until next action (either update or packet reset)
    fn get_time_till_next_action(
        last_update: Instant,
        last_packets_per_second_update: Instant,
    ) -> i64 {
        let time_until_next_update =
            FIRST_MILLIS_BETWEEN_UPDATES as i64 - last_update.elapsed().as_millis() as i64;
        let time_until_packet_reset =
            1000i64 - last_packets_per_second_update.elapsed().as_millis() as i64;

        time_until_next_update.min(time_until_packet_reset)
    }
}

/// Per-session scoreboard update state
///
/// Tracks packet rate and throttling state for a single session
pub struct ScoreboardSession {
    session: Arc<GeyserSession>,
    pending_packets_per_second: AtomicI32,
    packets_per_second: AtomicI32,
    last_update: AtomicU64,
    last_log: AtomicU64,
}

impl ScoreboardSession {
    /// Create a new scoreboard session tracker
    pub fn new(session: Arc<GeyserSession>) -> Self {
        let now_millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        Self {
            session,
            pending_packets_per_second: AtomicI32::new(0),
            packets_per_second: AtomicI32::new(0),
            last_update: AtomicU64::new(now_millis),
            last_log: AtomicU64::new(now_millis),
        }
    }

    /// Get the associated session
    pub fn session(&self) -> &Arc<GeyserSession> {
        &self.session
    }

    /// Get the pending packets per second counter
    pub fn pending_packets_per_second(&self) -> &AtomicI32 {
        &self.pending_packets_per_second
    }

    /// Get current packets per second
    pub fn packets_per_second(&self) -> i32 {
        self.packets_per_second.load(Ordering::SeqCst)
    }

    /// Set packets per second
    pub fn set_packets_per_second(&self, value: i32) {
        self.packets_per_second.store(value, Ordering::SeqCst);
    }

    /// Get last update time (as Unix timestamp in milliseconds)
    pub fn last_update_millis(&self) -> u64 {
        self.last_update.load(Ordering::SeqCst)
    }

    /// Set last update time to current time
    pub fn set_last_update_now(&self) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        self.last_update.store(now, Ordering::SeqCst);
    }

    /// Get last log time (as Unix timestamp in milliseconds)
    pub fn last_log_millis(&self) -> u64 {
        self.last_log.load(Ordering::SeqCst)
    }

    /// Set last log time to current time
    pub fn set_last_log_now(&self) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        self.last_log.store(now, Ordering::SeqCst);
    }
}
