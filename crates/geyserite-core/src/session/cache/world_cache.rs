//! World cache
//!
//! Ported from: org/geysermc/geyser/session/cache/WorldCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/WorldCache.java
//!
//! Caches world-related state including title timing, difficulty, scoreboard, and the
//! client-side block prediction rollback map.

use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, Ordering};
use std::sync::Arc;

use crate::level::{GameRule, GameRuleType, GeyserWorldManager};
use crate::scoreboard::scoreboard_updater::ScoreboardSession;
use crate::session::cache::block_break::BlockPos;
use crate::session::GeyserSession;
use crate::translator::protocol::java::block_update::{self, BlockPosition};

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

    /// Positions with a client-side predicted block change that hasn't yet been confirmed by
    /// the server, mapped to the prediction sequence number that produced them.
    ///
    /// Based on Java's `WorldCache.unverifiedPredictions` (`Object2IntMap<Vector3i>`). Entries
    /// are added by `mark_position_in_sequence()`, removed as soon as a real block update for
    /// that position arrives (`remove_prediction()` / `update_server_correct_block_state()`),
    /// and rolled back client-side once their sequence is acknowledged without a real update
    /// having arrived (`end_predictions_up_to()`).
    unverified_predictions: RwLock<HashMap<BlockPos, i32>>,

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
            unverified_predictions: RwLock::new(HashMap::new()),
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
    /// Used for block placement and interaction packets. This does not need to be called for
    /// all player action packets (as of 1.19.2) and can be set to 0 if blocks aren't changed
    /// in the action.
    ///
    /// Based on Java's `WorldCache.nextPredictionSequence()`: `return ++currentSequence;`
    /// (pre-increment - the returned value is the *new*, post-increment counter value, and
    /// `mark_position_in_sequence()` below relies on `prediction_sequence`'s stored value
    /// always equalling the last sequence number handed out here).
    pub fn next_prediction_sequence(&self) -> i32 {
        (self.prediction_sequence.fetch_add(1, Ordering::Relaxed) + 1) as i32
    }

    /// Reset the prediction sequence counter
    ///
    /// Called when rejoining or changing dimensions
    pub fn reset_prediction_sequence(&self) {
        self.prediction_sequence.store(0, Ordering::Release);
    }

    /// Stores a note that this position may need to be rolled back at a future point in time.
    ///
    /// Based on Java's `WorldCache.markPositionInSequence()`. Java gates this behind
    /// `session.isEmulatePost1_18Logic()`:
    /// ```java
    /// // Cheap hack
    /// // On non-Bukkit platforms, ViaVersion will always confirm the sequence before the block
    /// // is updated, meaning we'd send two block updates after (ChunkUtils.updateBlockClientSide
    /// // in endPredictionsUpTo and the packet updating from the client)
    /// this.unverifiedPredictions.put(position, currentSequence);
    /// ```
    /// `emulate_post_1_18_logic` is tracked on [`crate::session::cache::TagCache`] in this port
    /// (see that struct's field of the same name) rather than directly on `GeyserSession`, since
    /// that's where it's derived from server tag data.
    pub fn mark_position_in_sequence(&self, session: &GeyserSession, position: BlockPos) {
        if session.tag_cache().emulate_post_1_18_logic() {
            let sequence = self.prediction_sequence.load(Ordering::Acquire) as i32;
            self.unverified_predictions.write().insert(position, sequence);
        }
    }

    /// Applies a confirmed server block state to `position`, clearing any unverified prediction
    /// for it and updating the client.
    ///
    /// Based on Java's `WorldCache.updateServerCorrectBlockState()`:
    /// ```java
    /// public void updateServerCorrectBlockState(Vector3i position, int blockState) {
    ///     this.unverifiedPredictions.removeInt(position);
    ///
    ///     // Hack to avoid looking up blockstates for the currently broken position each tick
    ///     Vector3i clientBreakPos = session.getBlockBreakHandler().getCurrentBlockPos();
    ///     if (clientBreakPos != null && Objects.equals(clientBreakPos, position)) {
    ///         session.getBlockBreakHandler().setUpdatedServerBlockStateId(blockState);
    ///     }
    ///
    ///     ChunkUtils.updateBlock(session, blockState, position);
    /// }
    /// ```
    pub fn update_server_correct_block_state(
        &self,
        session: &GeyserSession,
        position: BlockPos,
        block_state: i32,
    ) {
        self.unverified_predictions.write().remove(&position);

        // Hack to avoid looking up blockstates for the currently broken position each tick.
        if block_break_hack_matches(session.block_break_handler().current_block_pos(), position) {
            session
                .block_break_handler()
                .set_updated_server_block_state_id(Some(block_state));
        }

        let (x, y, z) = position;
        block_update::update_block(session, &BlockPosition::new(x, y, z), block_state);
    }

    /// Removes any unverified prediction for `position` without applying a block update.
    ///
    /// Based on Java's `WorldCache.removePrediction()`:
    /// ```java
    /// public void removePrediction(Vector3i position) {
    ///     this.unverifiedPredictions.removeInt(position);
    /// }
    /// ```
    pub fn remove_prediction(&self, position: BlockPos) {
        self.unverified_predictions.write().remove(&position);
    }

    /// End block predictions up to the given sequence number
    ///
    /// Called when the server acknowledges block changes with BlockChangedAckPacket.
    /// This allows us to discard stored predictions up to and including the given sequence,
    /// rolling back any that were never confirmed by a real block update from the server
    /// (e.g. spawn protection or other server-rejected block breaks/placements).
    ///
    /// Based on Java's `WorldCache.endPredictionsUpTo()`:
    /// ```java
    /// public void endPredictionsUpTo(int sequence) {
    ///     if (this.unverifiedPredictions.isEmpty()) {
    ///         return;
    ///     }
    ///     Iterator<Object2IntMap.Entry<Vector3i>> it = Object2IntMaps.fastIterator(this.unverifiedPredictions);
    ///     while (it.hasNext()) {
    ///         Object2IntMap.Entry<Vector3i> entry = it.next();
    ///         if (entry.getIntValue() <= sequence) {
    ///             Vector3i position = entry.getKey();
    ///             ChunkUtils.updateBlockClientSide(session, session.getGeyser().getWorldManager().blockAt(session, position), position);
    ///             it.remove();
    ///         }
    ///     }
    /// }
    /// ```
    /// The lookup+rollback loop is split into two passes here (collect positions to roll back
    /// under the map lock, then release it before touching the chunk cache / sending packets)
    /// rather than mutating the map while iterating like Java's fastutil iterator does, to avoid
    /// holding `unverified_predictions`'s lock across network sends.
    pub fn end_predictions_up_to(&self, session: &GeyserSession, sequence: i32) {
        let to_roll_back: Vec<BlockPos> = {
            let predictions = self.unverified_predictions.read();
            if predictions.is_empty() {
                return;
            }
            positions_to_roll_back(&predictions, sequence)
        };

        if to_roll_back.is_empty() {
            return;
        }

        {
            let mut predictions = self.unverified_predictions.write();
            for pos in &to_roll_back {
                predictions.remove(pos);
            }
        }

        // This block may be out of sync with the server. In 1.19.0 Java, you can verify this
        // by trying to mine in spawn protection.
        let world_manager = GeyserWorldManager::new();
        for (x, y, z) in to_roll_back {
            let java_block_state = world_manager.get_block_at(session, x, y, z);
            block_update::update_block(session, &BlockPosition::new(x, y, z), java_block_state);
        }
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

/// Pure decision logic for the "hack to avoid looking up blockstates for the currently broken
/// position each tick" (Java's `BlockBreakHandler#getCurrentBlockPos` /
/// `#setUpdatedServerBlockStateId`). Java inlines this exact check
/// (`clientBreakPos != null && Objects.equals(clientBreakPos, position)`) independently in both
/// `WorldCache.updateServerCorrectBlockState()` and
/// `JavaSectionBlocksUpdateTranslator#translate()`; this port shares one implementation between
/// [`WorldCache::update_server_correct_block_state`] and
/// `crate::translator::protocol::java::section_blocks_update::JavaSectionBlocksUpdateTranslator`.
/// Split out (matching the pattern already used for
/// `crate::translator::protocol::java::block_update::lectern_guard_matches`) so it's testable
/// without a full `GeyserSession`/`BlockBreakHandler`.
pub(crate) fn block_break_hack_matches(client_break_pos: Option<BlockPos>, position: BlockPos) -> bool {
    client_break_pos == Some(position)
}

/// Pure decision logic for [`WorldCache::end_predictions_up_to`]: which positions have a
/// prediction sequence number at or below `sequence` and should therefore be rolled back. Split
/// out so the off-by-one-prone `<=` comparison against Java's
/// `entry.getIntValue() <= sequence` is directly testable without a `GeyserSession`.
fn positions_to_roll_back(predictions: &HashMap<BlockPos, i32>, sequence: i32) -> Vec<BlockPos> {
    predictions
        .iter()
        .filter(|&(_, &seq)| seq <= sequence)
        .map(|(&pos, _)| pos)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_next_prediction_sequence_starts_at_one() {
        // Matches Java's `return ++currentSequence;` (pre-increment): the first call must
        // return 1, not 0 - 0 is the Minecraft protocol's "no sequence" sentinel value (see
        // e.g. `BlockBreakHandler#handleAbortBreaking`, which sends a literal `0`).
        let cache = WorldCache::new();
        assert_eq!(cache.next_prediction_sequence(), 1);
        assert_eq!(cache.next_prediction_sequence(), 2);
        assert_eq!(cache.next_prediction_sequence(), 3);
    }

    #[test]
    fn test_reset_prediction_sequence() {
        let cache = WorldCache::new();
        cache.next_prediction_sequence();
        cache.next_prediction_sequence();
        cache.reset_prediction_sequence();
        assert_eq!(cache.next_prediction_sequence(), 1);
    }

    #[test]
    fn test_remove_prediction() {
        let cache = WorldCache::new();
        let pos: BlockPos = (10, 64, -20);
        cache.unverified_predictions.write().insert(pos, 5);
        assert!(cache.unverified_predictions.read().contains_key(&pos));

        cache.remove_prediction(pos);
        assert!(!cache.unverified_predictions.read().contains_key(&pos));
    }

    #[test]
    fn test_remove_prediction_missing_position_is_noop() {
        let cache = WorldCache::new();
        // Removing a position that was never predicted must not panic.
        cache.remove_prediction((1, 2, 3));
        assert!(cache.unverified_predictions.read().is_empty());
    }

    #[test]
    fn test_block_break_hack_matches_same_position() {
        let pos: BlockPos = (10, 64, -20);
        assert!(block_break_hack_matches(Some(pos), pos));
    }

    #[test]
    fn test_block_break_hack_matches_no_current_break() {
        assert!(!block_break_hack_matches(None, (10, 64, -20)));
    }

    #[test]
    fn test_block_break_hack_matches_different_position() {
        assert!(!block_break_hack_matches(
            Some((10, 64, -20)),
            (11, 64, -20)
        ));
    }

    #[test]
    fn test_positions_to_roll_back_includes_at_or_below_sequence() {
        let mut predictions = HashMap::new();
        predictions.insert((0, 0, 0), 1);
        predictions.insert((1, 0, 0), 5);
        predictions.insert((2, 0, 0), 5);
        predictions.insert((3, 0, 0), 10);

        let mut rolled_back = positions_to_roll_back(&predictions, 5);
        rolled_back.sort();

        assert_eq!(rolled_back, vec![(0, 0, 0), (1, 0, 0), (2, 0, 0)]);
    }

    #[test]
    fn test_positions_to_roll_back_empty_map() {
        let predictions: HashMap<BlockPos, i32> = HashMap::new();
        assert!(positions_to_roll_back(&predictions, 100).is_empty());
    }

    #[test]
    fn test_positions_to_roll_back_none_due_yet() {
        let mut predictions = HashMap::new();
        predictions.insert((0, 0, 0), 100);
        assert!(positions_to_roll_back(&predictions, 5).is_empty());
    }
}
