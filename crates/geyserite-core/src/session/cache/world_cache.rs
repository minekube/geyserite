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

    /// Active Java item cooldown groups mapped to their expiration session tick.
    active_cooldowns: RwLock<HashMap<String, u64>>,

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

    /// The game ticks counter according to the server (Java's renamed `gameTicks`, formerly
    /// `worldTicks`). Set from `ClientboundSetTimePacket.getGameTime()`; no longer incremented
    /// locally every session tick as of upstream commit ee8e3d5c0 (26.1) - see `GeyserSession
    /// .tick()`'s diff, which replaced the old unconditional `worldTicks++` with the
    /// `day_time_ticks`/`partial_time_tick`/`clock_rate` simulation below.
    game_ticks: AtomicI64,

    /// The day time in ticks according to the server, for the current dimension's default
    /// clock. Based on Java's `GeyserSession.dayTimeTicks` (`long`), added in upstream commit
    /// ee8e3d5c0 (26.1) replacing the old single `dayTime`/`tickDayTime` pair.
    day_time_ticks: AtomicI64,

    /// The partial day time tick according to the server, for the current dimension's default
    /// clock. Based on Java's `GeyserSession.partialTimeTick` (`double`).
    partial_time_tick: RwLock<f64>,

    /// How fast the day-time clock should pass according to the server. Starts at 0 (frozen);
    /// the server tells us the real rate via the first `ClientboundSetTimePacket` clock update
    /// for the current dimension's default clock. Based on Java's `GeyserSession.clockRate`
    /// (`float`).
    clock_rate: RwLock<f32>,

    /// Whether the client should tick its own daylight cycle clock locally (the
    /// `dodaylightcycle` gamerule, as last sent to the client). True whenever `clock_rate ==
    /// 1.0` (normal speed); false otherwise, in which case Geyser keeps the client's displayed
    /// time in sync itself via periodic `SetTimePacket`s (see `tick_clock`).
    /// Based on Java's `GeyserSession.shouldClientTickClock` (renamed from `daylightCycle` in
    /// upstream commit ee8e3d5c0 / 26.1 - same boolean semantics, clarified name).
    should_client_tick_clock: AtomicBool,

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
            active_cooldowns: RwLock::new(HashMap::new()),
            prediction_sequence: AtomicI64::new(0),
            unverified_predictions: RwLock::new(HashMap::new()),
            game_ticks: AtomicI64::new(0),
            day_time_ticks: AtomicI64::new(0),
            partial_time_tick: RwLock::new(0.0),
            clock_rate: RwLock::new(0.0),
            should_client_tick_clock: AtomicBool::new(true),
            game_rules_bool: RwLock::new(game_rules_bool),
            game_rules_int: RwLock::new(game_rules_int),
            scoreboard_session: RwLock::new(None),
        }
    }

    /// Set or clear an active Java item cooldown group.
    pub fn set_cooldown(&self, cooldown_group: String, ticks: i32, current_tick: u64) {
        let mut cooldowns = self.active_cooldowns.write();
        if ticks == 0 {
            cooldowns.remove(&cooldown_group);
        } else {
            cooldowns.insert(
                cooldown_group,
                current_tick.saturating_add(ticks.max(0) as u64),
            );
        }
    }

    /// Whether this stack's Java cooldown group is currently active.
    pub fn has_cooldown(
        &self,
        session: &GeyserSession,
        item: &crate::inventory::GeyserItemStack,
    ) -> bool {
        use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};

        let Some(identifier) = session
            .item_mappings()
            .get_mapping(item.java_id())
            .map(|mapping| mapping.java_identifier.as_str())
        else {
            return false;
        };
        let cooldown_group = match item.get_component(
            identifier,
            &session.component_cache().read(),
            DataComponentType::UseCooldown,
        ) {
            Some(DataComponentValue::UseCooldown(cooldown)) => {
                cooldown
                    .cooldown_group
                    .unwrap_or_else(|| identifier.to_string())
            }
            _ => identifier.to_string(),
        };
        self.active_cooldowns.read().contains_key(&cooldown_group)
    }

    /// Remove cooldowns that have expired at `current_tick`.
    pub fn tick_cooldowns(&self, current_tick: u64) {
        self.active_cooldowns
            .write()
            .retain(|_, expiration_tick| *expiration_tick > current_tick);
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

    /// Get the current world age in ticks (Java's `gameTicks`, formerly `worldTicks`)
    pub fn game_ticks(&self) -> i64 {
        self.game_ticks.load(Ordering::Acquire)
    }

    /// Set the current world age in ticks (Java's `setGameTicks`, formerly `setWorldTicks`)
    pub fn set_game_ticks(&self, ticks: i64) {
        self.game_ticks.store(ticks, Ordering::Release);
    }

    // ==================== Day-time clock ====================
    //
    // Ported from: the clock-related fields/methods added to `GeyserSession` in upstream
    // commit ee8e3d5c0 (26.1) - `dayTimeTicks`, `partialTimeTick`, `clockRate`,
    // `shouldClientTickClock`, `synchronizeTime()`, `setTimeTicks()`, `setClockRate()`,
    // `setShouldClientTickClock()`, `resetTimeParameters()`, and the day-time simulation tail
    // of `GeyserSession.tick()`. Kept on `WorldCache` (rather than directly on `GeyserSession`
    // as in Java) to match this port's existing placement of `game_ticks`/`daylight_cycle`
    // here (see this struct's Java source link) and because
    // `crate::translator::protocol::java::set_time::JavaSetTimeTranslator` and
    // `crate::util::login_encryption` already reach these fields via
    // `session.world_cache()`.

    /// Get the current day time ticks (for the dimension's default clock)
    pub fn day_time_ticks(&self) -> i64 {
        self.day_time_ticks.load(Ordering::Acquire)
    }

    /// Get the current partial day time tick
    pub fn partial_time_tick(&self) -> f64 {
        *self.partial_time_tick.read()
    }

    /// Get the current day-time clock rate (day-time ticks progressed per game tick)
    pub fn clock_rate(&self) -> f32 {
        *self.clock_rate.read()
    }

    /// Check whether the client is currently ticking its own daylight cycle clock (i.e. the
    /// `dodaylightcycle` gamerule, as last sent to the client).
    ///
    /// Ported from: `GeyserSession.isShouldClientTickClock()` (Lombok-generated).
    pub fn is_should_client_tick_clock(&self) -> bool {
        self.should_client_tick_clock.load(Ordering::Acquire)
    }

    /// Changes the daylight cycle gamerule on the client.
    ///
    /// The gamerule is true whenever the clock rate is normal (1.0), and false otherwise
    /// (because then we keep track of time ourselves and resync the client via `tick_clock`).
    ///
    /// Ported from: `GeyserSession.setShouldClientTickClock(boolean)`:
    /// ```java
    /// public void setShouldClientTickClock(boolean shouldTick) {
    ///     if (this.shouldClientTickClock == shouldTick) {
    ///         return;
    ///     }
    ///     sendGameRule("dodaylightcycle", shouldTick);
    ///     this.shouldClientTickClock = shouldTick;
    /// }
    /// ```
    pub fn set_should_client_tick_clock(&self, session: &GeyserSession, should_tick: bool) {
        if self.should_client_tick_clock.load(Ordering::Acquire) == should_tick {
            return;
        }
        session.send_bedrock_game_rule("dodaylightcycle", should_tick);
        // Save the value so we don't have to constantly send a daylight cycle gamerule update
        self.should_client_tick_clock.store(should_tick, Ordering::Release);
    }

    /// Sets the current Java day-time tick counters and immediately resyncs the Bedrock
    /// client's displayed time.
    ///
    /// Ported from: `GeyserSession.setTimeTicks(long, float)`.
    ///
    /// # Parameters
    /// * `time_ticks` - the current day time ticks according to the server (the dimension's
    ///   default clock)
    /// * `partial_tick` - the current partial day time tick according to the server
    pub fn set_time_ticks(&self, session: &GeyserSession, time_ticks: i64, partial_tick: f64) {
        self.day_time_ticks.store(time_ticks, Ordering::Release);
        *self.partial_time_tick.write() = partial_tick;
        self.synchronize_time(session);
    }

    /// Sets the rate at which the day-time clock advances, updating the `dodaylightcycle`
    /// gamerule to match (true only when the rate is exactly normal speed).
    ///
    /// Ported from: `GeyserSession.setClockRate(float)`:
    /// ```java
    /// public void setClockRate(float rate) {
    ///     this.clockRate = rate;
    ///     setShouldClientTickClock(this.clockRate == 1.0f);
    /// }
    /// ```
    pub fn set_clock_rate(&self, session: &GeyserSession, rate: f32) {
        *self.clock_rate.write() = rate;
        self.set_should_client_tick_clock(session, rate == 1.0);
    }

    /// Sends a `SetTimePacket` to the Bedrock client with the current day time ticks.
    ///
    /// Ported from: `GeyserSession.synchronizeTime()`.
    pub fn synchronize_time(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::SetTimePacket;

        let time = self.day_time_ticks.load(Ordering::Acquire);
        let packet = SetTimePacket::new(bedrock_time_from_day_time_ticks(time));
        session.send_packet(&packet);
    }

    /// Advances the local day-time clock simulation by one game tick, and (when the client
    /// isn't ticking its own clock) resyncs the Bedrock client's displayed time every time a
    /// whole day-time tick has accumulated.
    ///
    /// Ported from the tail of `GeyserSession.tick()`:
    /// ```java
    /// partialTimeTick += clockRate;
    /// if (partialTimeTick >= 1.0F) {
    ///     long flooredPartialTick = (long) Math.floor(partialTimeTick);
    ///     dayTimeTicks += flooredPartialTick;
    ///     partialTimeTick -= flooredPartialTick;
    ///
    ///     if (!isShouldClientTickClock()) {
    ///         synchronizeTime();
    ///     }
    /// }
    /// ```
    pub fn tick_clock(&self, session: &GeyserSession) {
        let rate = *self.clock_rate.read() as f64;
        let (new_partial, floored_ticks) = {
            let partial = *self.partial_time_tick.read();
            accumulate_clock_tick(partial, rate)
        };
        *self.partial_time_tick.write() = new_partial;

        if floored_ticks == 0 {
            return;
        }
        self.day_time_ticks.fetch_add(floored_ticks, Ordering::AcqRel);

        if !self.is_should_client_tick_clock() {
            self.synchronize_time(session);
        }
    }

    /// Resets the Java game tick and day-time tick (time tick, partial tick, clock rate)
    /// counters to their initial values.
    ///
    /// Please note that this also freezes time, as the initial clock rate value is 0 - the
    /// client won't see the clock advance again until a `ClientboundSetTimePacket` clock update
    /// for the current dimension's default clock arrives.
    ///
    /// Ported from: `GeyserSession.resetTimeParameters()`:
    /// ```java
    /// public void resetTimeParameters() {
    ///     setGameTicks(0L);
    ///     setTimeTicks(0L, 0.0F);
    ///     setClockRate(0.0F);
    /// }
    /// ```
    pub fn reset_time_parameters(&self, session: &GeyserSession) {
        self.set_game_ticks(0);
        self.set_time_ticks(session, 0, 0.0);
        self.set_clock_rate(session, 0.0);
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

/// Pure day-time clock accumulation step for [`WorldCache::tick_clock`]: given the current
/// partial-tick accumulator and clock rate, returns the new partial-tick accumulator and how
/// many whole day-time ticks should be added to `day_time_ticks` this call (0 if less than a
/// full tick has accumulated yet).
///
/// Ported from the accumulation math in `GeyserSession.tick()`:
/// ```java
/// partialTimeTick += clockRate;
/// if (partialTimeTick >= 1.0F) {
///     long flooredPartialTick = (long) Math.floor(partialTimeTick);
///     dayTimeTicks += flooredPartialTick;
///     partialTimeTick -= flooredPartialTick;
///     ...
/// }
/// ```
/// Split out (matching the pattern used for [`block_break_hack_matches`] above and
/// [`positions_to_roll_back`] below) so the floor/subtract math is directly testable without a
/// `GeyserSession`.
fn accumulate_clock_tick(partial_time_tick: f64, clock_rate: f64) -> (f64, i64) {
    let partial = partial_time_tick + clock_rate;
    if partial < 1.0 {
        (partial, 0)
    } else {
        let floored = partial.floor();
        (partial - floored, floored as i64)
    }
}

/// Pure conversion from Java day-time ticks to the Bedrock `SetTimePacket` time value.
///
/// Ported from: `GeyserSession.synchronizeTime()`:
/// ```java
/// // https://minecraft.wiki/w/Day-night_cycle#24-hour_Minecraft_day
/// // We use modulus to prevent an integer overflow
/// // 24000 is the range of ticks that a Minecraft day can be; we times by 8 so all moon
/// // phases are visible (Last verified behavior: Bedrock 1.18.12 / Java 1.18.2)
/// setTimePacket.setTime((int) (Math.abs(dayTimeTicks) % (24000 * 8)));
/// ```
/// Split out for testability - see [`WorldCache::synchronize_time`].
fn bedrock_time_from_day_time_ticks(day_time_ticks: i64) -> i32 {
    (day_time_ticks.abs() % (24000 * 8)) as i32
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
    fn test_cooldown_expires_on_its_target_session_tick() {
        let cache = WorldCache::new();
        cache.set_cooldown("minecraft:shield".to_string(), 5, 10);

        assert_eq!(
            cache.active_cooldowns.read().get("minecraft:shield"),
            Some(&15)
        );
        cache.tick_cooldowns(14);
        assert!(cache.active_cooldowns.read().contains_key("minecraft:shield"));
        cache.tick_cooldowns(15);
        assert!(!cache.active_cooldowns.read().contains_key("minecraft:shield"));
    }

    #[test]
    fn test_zero_tick_cooldown_clears_existing_group() {
        let cache = WorldCache::new();
        cache.set_cooldown("example:shared".to_string(), 20, 3);
        cache.set_cooldown("example:shared".to_string(), 0, 4);
        assert!(!cache.active_cooldowns.read().contains_key("example:shared"));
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

    // ==================== Day-time clock ====================

    #[test]
    fn test_accumulate_clock_tick_below_one_tick_no_carry() {
        // Normal speed (rate 1.0), starting from 0: after one call, less than a whole tick
        // hasn't happened here (1.0 total *is* >= 1.0) - use a fractional rate to check the
        // "hasn't accumulated a whole tick yet" branch.
        let (partial, floored) = accumulate_clock_tick(0.25, 0.5);
        assert_eq!(floored, 0);
        assert!((partial - 0.75).abs() < f64::EPSILON);
    }

    #[test]
    fn test_accumulate_clock_tick_normal_rate_advances_one_tick_per_call() {
        // Matches Java: at clockRate == 1.0F, partialTimeTick reaches exactly 1.0 every call,
        // carrying exactly one day-time tick and resetting the partial accumulator to 0.
        let (partial, floored) = accumulate_clock_tick(0.0, 1.0);
        assert_eq!(floored, 1);
        assert_eq!(partial, 0.0);
    }

    #[test]
    fn test_accumulate_clock_tick_fast_rate_carries_multiple_ticks() {
        let (partial, floored) = accumulate_clock_tick(0.5, 3.0);
        assert_eq!(floored, 3);
        assert!((partial - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn test_accumulate_clock_tick_frozen_rate_never_carries() {
        // clock_rate == 0.0 (the `resetTimeParameters()` default) - partial accumulator never
        // grows, so a whole tick never carries and the client-visible clock stays frozen.
        let (partial, floored) = accumulate_clock_tick(0.0, 0.0);
        assert_eq!(floored, 0);
        assert_eq!(partial, 0.0);
    }

    #[test]
    fn test_bedrock_time_from_day_time_ticks_matches_java_formula() {
        assert_eq!(bedrock_time_from_day_time_ticks(0), 0);
        assert_eq!(bedrock_time_from_day_time_ticks(6000), 6000);
        // Wraps via modulus at 24000 * 8 to avoid overflow while keeping all moon phases visible.
        assert_eq!(bedrock_time_from_day_time_ticks(24000 * 8), 0);
        assert_eq!(bedrock_time_from_day_time_ticks(24000 * 8 + 100), 100);
    }

    #[test]
    fn test_bedrock_time_from_day_time_ticks_takes_absolute_value() {
        // Matches Java's `Math.abs(dayTimeTicks)` - negative day time ticks (e.g. immediately
        // after a `resetTimeParameters()` underflow edge case) must not produce a negative
        // Bedrock time.
        assert_eq!(bedrock_time_from_day_time_ticks(-500), 500);
    }

    #[test]
    fn test_world_cache_clock_defaults_match_reset_state() {
        // A fresh WorldCache should start in the same state `resetTimeParameters()` produces:
        // frozen clock (rate 0), zeroed ticks, and the client ticking its own clock by default
        // (Java's `shouldClientTickClock` starts `true`).
        let cache = WorldCache::new();
        assert_eq!(cache.day_time_ticks(), 0);
        assert_eq!(cache.partial_time_tick(), 0.0);
        assert_eq!(cache.clock_rate(), 0.0);
        assert!(cache.is_should_client_tick_clock());
    }
}
