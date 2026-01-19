//! World cache
//!
//! Ported from: org/geysermc/geyser/session/cache/WorldCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/WorldCache.java
//!
//! Caches world-related state including title timing, difficulty, and scoreboard.

use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, Ordering};
use std::sync::Arc;

use crate::level::{GameRule, GameRuleType};
use crate::scoreboard::scoreboard_updater::ScoreboardSession;

/// World cache for a session
///
/// Stores world-related state that needs to persist across packets.
pub struct WorldCache {
    /// Whether title times need to be reset due to cooldown changes
    title_times_need_reset: AtomicBool,

    /// True title fade in time (in ticks)
    true_title_fade_in_time: AtomicI32,

    /// True title stay time (in ticks)
    true_title_stay_time: AtomicI32,

    /// True title fade out time (in ticks)
    true_title_fade_out_time: AtomicI32,

    /// Current difficulty
    difficulty: RwLock<Difficulty>,

    /// Whether currently editing the front of a sign
    editing_sign_on_front: AtomicBool,

    /// Active jukebox records (position -> sound name)
    /// Used to track playing records so they can be stopped later
    active_records: RwLock<HashMap<(i32, i32, i32), String>>,

    /// Prediction sequence counter for block placement/interaction
    /// Used to track which actions the server has acknowledged
    prediction_sequence: AtomicI64,

    /// Current world age in ticks (total ticks since world creation)
    world_ticks: AtomicI64,

    /// Whether the daylight cycle gamerule is enabled
    /// Derived from whether time_of_day is negative
    daylight_cycle: AtomicBool,

    /// Game rule values (boolean rules)
    game_rules_bool: RwLock<HashMap<GameRule, bool>>,

    /// Game rule values (integer rules)
    game_rules_int: RwLock<HashMap<GameRule, i32>>,

    /// Scoreboard session for packet rate throttling
    /// Initialized lazily when first scoreboard packet is processed
    scoreboard_session: RwLock<Option<Arc<ScoreboardSession>>>,
}

/// Minecraft difficulty levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Difficulty {
    Peaceful = 0,
    #[default]
    Easy = 1,
    Normal = 2,
    Hard = 3,
}

impl Difficulty {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Difficulty::Peaceful,
            1 => Difficulty::Easy,
            2 => Difficulty::Normal,
            3 => Difficulty::Hard,
            _ => Difficulty::Easy,
        }
    }

    pub fn to_id(self) -> i32 {
        self as i32
    }
}

impl WorldCache {
    /// Create a new world cache with default values
    pub fn new() -> Self {
        // Initialize game rules with defaults
        let mut game_rules_bool = HashMap::new();
        let mut game_rules_int = HashMap::new();

        for rule in GameRule::VALUES {
            match rule.rule_type() {
                GameRuleType::Boolean => {
                    game_rules_bool.insert(*rule, rule.default_bool());
                }
                GameRuleType::Integer => {
                    game_rules_int.insert(*rule, rule.default_int());
                }
            }
        }

        Self {
            title_times_need_reset: AtomicBool::new(false),
            // Default title times from Java Edition 1.18.2
            true_title_fade_in_time: AtomicI32::new(10),
            true_title_stay_time: AtomicI32::new(70),
            true_title_fade_out_time: AtomicI32::new(20),
            difficulty: RwLock::new(Difficulty::Easy),
            editing_sign_on_front: AtomicBool::new(false),
            active_records: RwLock::new(HashMap::new()),
            prediction_sequence: AtomicI64::new(0),
            world_ticks: AtomicI64::new(0),
            daylight_cycle: AtomicBool::new(true),
            game_rules_bool: RwLock::new(game_rules_bool),
            game_rules_int: RwLock::new(game_rules_int),
            scoreboard_session: RwLock::new(None),
        }
    }

    /// Mark that title times are incorrect and need to be reset
    pub fn mark_title_times_as_incorrect(&self) {
        self.title_times_need_reset.store(true, Ordering::Release);
    }

    /// Check if title times need reset
    pub fn title_times_need_reset(&self) -> bool {
        self.title_times_need_reset.load(Ordering::Acquire)
    }

    /// Clear the title times need reset flag
    pub fn clear_title_times_need_reset(&self) {
        self.title_times_need_reset.store(false, Ordering::Release);
    }

    /// Store the true active title times
    pub fn set_title_times(&self, fade_in_time: i32, stay_time: i32, fade_out_time: i32) {
        self.true_title_fade_in_time.store(fade_in_time, Ordering::Release);
        self.true_title_stay_time.store(stay_time, Ordering::Release);
        self.true_title_fade_out_time.store(fade_out_time, Ordering::Release);
        // The translator will sync this for us
        self.title_times_need_reset.store(false, Ordering::Release);
    }

    /// Get the true title fade in time
    pub fn true_title_fade_in_time(&self) -> i32 {
        self.true_title_fade_in_time.load(Ordering::Acquire)
    }

    /// Get the true title stay time
    pub fn true_title_stay_time(&self) -> i32 {
        self.true_title_stay_time.load(Ordering::Acquire)
    }

    /// Get the true title fade out time
    pub fn true_title_fade_out_time(&self) -> i32 {
        self.true_title_fade_out_time.load(Ordering::Acquire)
    }

    /// Reset the true active title times to the (Java Edition 1.18.2) defaults
    ///
    /// Returns the default times if client sync is needed
    pub fn reset_title_times(&self) -> (i32, i32, i32) {
        let fade_in = 10;
        let stay = 70;
        let fade_out = 20;
        self.true_title_fade_in_time.store(fade_in, Ordering::Release);
        self.true_title_stay_time.store(stay, Ordering::Release);
        self.true_title_fade_out_time.store(fade_out, Ordering::Release);
        (fade_in, stay, fade_out)
    }

    /// Get the current difficulty
    pub fn difficulty(&self) -> Difficulty {
        *self.difficulty.read()
    }

    /// Set the current difficulty
    pub fn set_difficulty(&self, difficulty: Difficulty) {
        *self.difficulty.write() = difficulty;
    }

    /// Whether currently editing the front of a sign
    pub fn is_editing_sign_on_front(&self) -> bool {
        self.editing_sign_on_front.load(Ordering::Acquire)
    }

    /// Set whether editing the front of a sign
    pub fn set_editing_sign_on_front(&self, value: bool) {
        self.editing_sign_on_front.store(value, Ordering::Release);
    }

    /// Add an active jukebox record at a position
    ///
    /// Used to track playing records so we can stop them later
    pub fn add_active_record(&self, x: i32, y: i32, z: i32, sound_name: String) {
        self.active_records.write().insert((x, y, z), sound_name);
    }

    /// Remove and return the active record at a position
    ///
    /// Returns the sound name if there was an active record, None otherwise
    pub fn remove_active_record(&self, x: i32, y: i32, z: i32) -> Option<String> {
        self.active_records.write().remove(&(x, y, z))
    }

    /// Clear all active records
    ///
    /// Called when changing dimensions or disconnecting
    pub fn clear_active_records(&self) {
        self.active_records.write().clear();
    }

    /// Get the next prediction sequence number
    ///
    /// Used for block placement and interaction packets.
    /// Based on Java's WorldCache.nextPredictionSequence().
    pub fn next_prediction_sequence(&self) -> i32 {
        self.prediction_sequence.fetch_add(1, Ordering::Relaxed) as i32
    }

    /// Reset the prediction sequence counter
    ///
    /// Called when rejoining or changing dimensions
    pub fn reset_prediction_sequence(&self) {
        self.prediction_sequence.store(0, Ordering::Release);
    }

    /// End block predictions up to the given sequence number
    ///
    /// Called when the server acknowledges block changes with BlockChangedAckPacket.
    /// This allows us to discard stored predictions up to and including the given sequence.
    ///
    /// Based on Java's WorldCache.endPredictionsUpTo().
    pub fn end_predictions_up_to(&self, sequence: i32) {
        // Note: Java Geyser stores unverifiedPredictions: Map<Vector3i, sequence>.
        // When sequence is confirmed, entries with seq <= sequence are iterated
        // and ChunkUtils.updateBlockClientSide() is called to rollback invalid predictions.
        // This handles spawn protection and other server-rejected block breaks.
        // Requires: unverified_predictions HashMap, ChunkUtils for block updates.
        // See: WorldCache.endPredictionsUpTo() in Java Geyser.
        tracing::trace!("Ending block predictions up to sequence {}", sequence);
    }

    /// Get the current world age in ticks
    pub fn world_ticks(&self) -> i64 {
        self.world_ticks.load(Ordering::Acquire)
    }

    /// Set the current world age in ticks
    pub fn set_world_ticks(&self, ticks: i64) {
        self.world_ticks.store(ticks, Ordering::Release);
    }

    /// Check if the daylight cycle gamerule is enabled
    pub fn is_daylight_cycle(&self) -> bool {
        self.daylight_cycle.load(Ordering::Acquire)
    }

    /// Set whether the daylight cycle gamerule is enabled
    pub fn set_daylight_cycle(&self, enabled: bool) {
        self.daylight_cycle.store(enabled, Ordering::Release);
    }

    // ==================== Game Rules ====================

    /// Get a boolean game rule value
    pub fn get_game_rule_bool(&self, rule: GameRule) -> bool {
        self.game_rules_bool
            .read()
            .get(&rule)
            .copied()
            .unwrap_or_else(|| rule.default_bool())
    }

    /// Set a boolean game rule value
    pub fn set_game_rule_bool(&self, rule: GameRule, value: bool) {
        self.game_rules_bool.write().insert(rule, value);
    }

    /// Get an integer game rule value
    pub fn get_game_rule_int(&self, rule: GameRule) -> i32 {
        self.game_rules_int
            .read()
            .get(&rule)
            .copied()
            .unwrap_or_else(|| rule.default_int())
    }

    /// Set an integer game rule value
    pub fn set_game_rule_int(&self, rule: GameRule, value: i32) {
        self.game_rules_int.write().insert(rule, value);
    }

    /// Set a game rule by Java ID and boolean value
    pub fn set_game_rule_by_id(&self, java_id: &str, value: bool) {
        for rule in GameRule::VALUES {
            if rule.java_id() == java_id {
                if rule.rule_type() == GameRuleType::Boolean {
                    self.set_game_rule_bool(*rule, value);
                }
                return;
            }
        }
    }

    /// Set a game rule by Java ID and integer value
    pub fn set_game_rule_int_by_id(&self, java_id: &str, value: i32) {
        for rule in GameRule::VALUES {
            if rule.java_id() == java_id {
                if rule.rule_type() == GameRuleType::Integer {
                    self.set_game_rule_int(*rule, value);
                }
                return;
            }
        }
    }

    // ==================== Scoreboard ====================

    /// Get the scoreboard session for packet rate throttling
    ///
    /// Returns None if no scoreboard session has been created yet.
    pub fn scoreboard_session(&self) -> Option<Arc<ScoreboardSession>> {
        self.scoreboard_session.read().clone()
    }

    /// Set the scoreboard session
    pub fn set_scoreboard_session(&self, session: Arc<ScoreboardSession>) {
        *self.scoreboard_session.write() = Some(session);
    }
}

impl Default for WorldCache {
    fn default() -> Self {
        Self::new()
    }
}
