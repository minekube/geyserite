//! Block break handler
//!
//! Ported from: org/geysermc/geyser/session/cache/BlockBreakHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/BlockBreakHandler.java
//!
//! Handles block breaking logic including progress tracking, custom blocks/items,
//! and synchronization with the Java server.
//!
//! Wired to real Bedrock input via `NetworkHandler::handle_player_auth_input` ->
//! [`BlockBreakHandler::handle_player_auth_input_packet`], matching
//! `BedrockPlayerAuthInputTranslator.translate()`'s
//! `session.getBlockBreakHandler().handlePlayerAuthInputPacket(packet)` call (placed after the
//! spectating early-return, before all other `PlayerAuthInputPacket` handling).
//!
//! [`BlockBreakHandler::test_for_lectern`] is also the single, unified trigger point for lectern
//! book retrieval (matching current upstream), replacing the older, narrower mechanisms this
//! port previously used (`BedrockLevelSoundEventTranslator`'s `HIT` sound,
//! `PlayerActionType::DimensionChangeRequestOrCreativeDestroyBlock`) - both removed since current
//! upstream no longer has lectern handling in either translator.

use std::collections::HashSet;
use std::sync::RwLock;
use std::time::{Duration, Instant};

use bedrock_protocol_rs::packet::{
    level_events, LevelEventPacket, PlayerActionType, PlayerAuthInputData, PlayerAuthInputPacket,
};
use bedrock_protocol_rs::types::Vector3f;
use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};
use geyserite_protocol_java::packets::BlockBreakStage;
use geyserite_protocol_java::packets::serverbound::{
    Direction as JavaDirection, Hand, PlayerActionStatus,
};
use parking_lot::Mutex;

use crate::entity::class::item_frame_at;
use crate::inventory::GeyserItemStack;
use crate::level::block::BlockState;
use crate::registry::populator::CustomBlockRegistryPopulator;
use crate::session::GeyserSession;
use crate::translator::item::ItemTranslator;
use crate::util::block_utils;

/// Block position type
pub type BlockPos = (i32, i32, i32);

/// Direction for block breaking
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Direction {
    #[default]
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Direction {
    /// Get from face ID
    pub fn from_face(face: i32) -> Self {
        match face {
            0 => Direction::Down,
            1 => Direction::Up,
            2 => Direction::North,
            3 => Direction::South,
            4 => Direction::West,
            5 => Direction::East,
            _ => Direction::Down,
        }
    }
}

/// How far another player is with breaking a block, and what we told the client about it
///
/// Ported from: `BlockBreakHandler.DestructionProgress`
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DestructionProgress {
    /// The client tick of the update
    pub tick: u64,
    pub stage: BlockBreakStage,
    /// How broken the block looked for the client at that time, from 0 to 1
    pub displayed_progress: f64,
    /// By how much of 65535 it goes on in each tick
    pub rate: i32,
}

/// Block break handler for managing block breaking state
///
/// Handles:
/// - Current block being broken
/// - Break progress tracking
/// - Custom block/item break speed handling
/// - Caching destruction stages from other players
#[derive(Debug)]
pub struct BlockBreakHandler {
    /// Current block position being broken
    current_block_pos: RwLock<Option<BlockPos>>,
    /// Current block state ID
    current_block_state_id: RwLock<Option<i32>>,
    /// Updated server block state ID (for sync)
    updated_server_block_state_id: RwLock<Option<i32>>,
    /// Whether server-side block breaking is required
    server_side_block_breaking: RwLock<bool>,
    /// Current break progress (0.0 to 1.0+)
    current_progress: RwLock<f32>,
    /// Current block face being broken
    current_block_face: RwLock<Option<Direction>>,
    /// Last mined position (to ignore subsequent actions)
    last_mined_position: RwLock<Option<BlockPos>>,
    /// Blocks that have been restored (to avoid duplicates)
    restored_blocks: Mutex<HashSet<BlockPos>>,
    /// Item frame position (to ignore interactions)
    item_frame_pos: RwLock<Option<BlockPos>>,
    /// The blocks other players break, the oldest one first
    destruction_progress: Mutex<Vec<(BlockPos, Instant, DestructionProgress)>>,
    /// The last item used to break blocks. Used to track whether block breaking should be
    /// re-started as the held item changed.
    current_item_stack: RwLock<Option<GeyserItemStack>>,
    /// Caches adventure-mode `CAN_BREAK` predicate lookups.
    ///
    /// Ported from: `BlockBreakHandler.BlockPredicateCache`.
    block_predicate_cache: Mutex<BlockPredicateCacheState>,
}

/// Cached adventure-mode `CAN_BREAK` predicate result, keyed on the last-checked block state and
/// item stack. Ported from: `BlockBreakHandler.BlockPredicateCache`.
#[derive(Debug, Default)]
struct BlockPredicateCacheState {
    last_block_state: Option<i32>,
    last_item_stack: Option<GeyserItemStack>,
    last_result: Option<bool>,
}

/// Whether two item stacks are equal for [`BlockPredicateCacheState`] purposes - Java's
/// `GeyserItemStack` is a Lombok `@Data` class, so its `equals()` covers `javaId`, `amount`, and
/// `components` (the per-stack patch - `component_patch()` in this port). `GeyserItemStack`'s own
/// derived `PartialEq` only covers `java_id`/`amount`/`net_id`, so `component_patch()` is checked
/// separately here.
fn full_item_stack_eq(a: &GeyserItemStack, b: &GeyserItemStack) -> bool {
    a == b && a.component_patch() == b.component_patch()
}

/// Converts a Bedrock `PlayerBlockActionData::face` (validated to `[0, 6)`, matching Java's
/// `Direction.getUntrusted`) into a [`block_utils::Direction`].
fn to_bu_direction(direction: Direction) -> block_utils::Direction {
    match direction {
        Direction::Down => block_utils::Direction::Down,
        Direction::Up => block_utils::Direction::Up,
        Direction::North => block_utils::Direction::North,
        Direction::South => block_utils::Direction::South,
        Direction::West => block_utils::Direction::West,
        Direction::East => block_utils::Direction::East,
    }
}

/// Converts a local [`Direction`] into the MCProtocolLib wire `Direction` used by serverbound
/// packets. Ported from: `Direction.mcpl()`.
fn to_java_direction(direction: Direction) -> JavaDirection {
    match direction {
        Direction::Down => JavaDirection::Down,
        Direction::Up => JavaDirection::Up,
        Direction::North => JavaDirection::North,
        Direction::South => JavaDirection::South,
        Direction::West => JavaDirection::West,
        Direction::East => JavaDirection::East,
    }
}

/// Converts this module's local tuple `BlockPos` into [`block_utils::BlockPos`].
fn bu_pos(position: BlockPos) -> block_utils::BlockPos {
    block_utils::BlockPos::new(position.0, position.1, position.2)
}

impl BlockBreakHandler {
    const MAX_DESTRUCTION_PROGRESS: usize = 200;
    const DESTRUCTION_PROGRESS_LIFETIME: Duration = Duration::from_secs(3 * 60);

    /// Create a new block break handler
    pub fn new() -> Self {
        Self {
            current_block_pos: RwLock::new(None),
            current_block_state_id: RwLock::new(None),
            updated_server_block_state_id: RwLock::new(None),
            server_side_block_breaking: RwLock::new(false),
            current_progress: RwLock::new(0.0),
            current_block_face: RwLock::new(None),
            last_mined_position: RwLock::new(None),
            restored_blocks: Mutex::new(HashSet::new()),
            item_frame_pos: RwLock::new(None),
            destruction_progress: Mutex::new(Vec::new()),
            current_item_stack: RwLock::new(None),
            block_predicate_cache: Mutex::new(BlockPredicateCacheState::default()),
        }
    }

    /// Get the current block position being broken
    pub fn current_block_pos(&self) -> Option<BlockPos> {
        *self.current_block_pos.read().unwrap()
    }

    /// Set the current block position
    pub fn set_current_block_pos(&self, pos: Option<BlockPos>) {
        *self.current_block_pos.write().unwrap() = pos;
    }

    /// Get current block state ID
    pub fn current_block_state_id(&self) -> Option<i32> {
        *self.current_block_state_id.read().unwrap()
    }

    /// Set current block state ID
    pub fn set_current_block_state_id(&self, state_id: Option<i32>) {
        *self.current_block_state_id.write().unwrap() = state_id;
    }

    /// Set updated server block state ID
    pub fn set_updated_server_block_state_id(&self, state_id: Option<i32>) {
        *self.updated_server_block_state_id.write().unwrap() = state_id;
    }

    /// Get current break progress
    pub fn current_progress(&self) -> f32 {
        *self.current_progress.read().unwrap()
    }

    /// Set current break progress
    pub fn set_current_progress(&self, progress: f32) {
        *self.current_progress.write().unwrap() = progress;
    }

    /// Add progress to current
    pub fn add_progress(&self, progress: f32) {
        let mut guard = self.current_progress.write().unwrap();
        *guard += progress;
    }

    /// Get current block face
    pub fn current_block_face(&self) -> Option<Direction> {
        *self.current_block_face.read().unwrap()
    }

    /// Set current block face
    pub fn set_current_block_face(&self, face: Option<Direction>) {
        *self.current_block_face.write().unwrap() = face;
    }

    /// Check if server-side block breaking is enabled
    pub fn is_server_side_block_breaking(&self) -> bool {
        *self.server_side_block_breaking.read().unwrap()
    }

    /// Set server-side block breaking flag
    pub fn set_server_side_block_breaking(&self, enabled: bool) {
        *self.server_side_block_breaking.write().unwrap() = enabled;
    }

    /// Get last mined position
    pub fn last_mined_position(&self) -> Option<BlockPos> {
        *self.last_mined_position.read().unwrap()
    }

    /// Set last mined position
    pub fn set_last_mined_position(&self, pos: Option<BlockPos>) {
        *self.last_mined_position.write().unwrap() = pos;
    }

    /// Check if a position was restored
    pub fn is_restored(&self, pos: &BlockPos) -> bool {
        self.restored_blocks.lock().contains(pos)
    }

    /// Add a restored position
    pub fn add_restored(&self, pos: BlockPos) {
        self.restored_blocks.lock().insert(pos);
    }

    /// Clear restored blocks
    pub fn clear_restored(&self) {
        self.restored_blocks.lock().clear();
    }

    /// Get item frame position
    pub fn item_frame_pos(&self) -> Option<BlockPos> {
        *self.item_frame_pos.read().unwrap()
    }

    /// Set item frame position
    pub fn set_item_frame_pos(&self, pos: Option<BlockPos>) {
        *self.item_frame_pos.write().unwrap() = pos;
    }

    pub fn destruction_progress(&self, position: BlockPos) -> Option<DestructionProgress> {
        let mut entries = self.destruction_progress.lock();
        entries.retain(|(_, written, _)| written.elapsed() < Self::DESTRUCTION_PROGRESS_LIFETIME);
        entries.iter().find(|(at, ..)| *at == position).map(|(.., progress)| *progress)
    }

    pub fn put_destruction_progress(&self, position: BlockPos, progress: DestructionProgress) {
        let mut entries = self.destruction_progress.lock();
        entries.retain(|(at, ..)| *at != position);
        if entries.len() >= Self::MAX_DESTRUCTION_PROGRESS {
            entries.remove(0);
        }
        entries.push((position, Instant::now(), progress));
    }

    pub fn remove_destruction_progress(&self, position: BlockPos) {
        self.destruction_progress.lock().retain(|(at, ..)| *at != position);
    }

    /// Check if break may proceed based on progress
    pub fn may_break(&self, progress: f32, bedrock_destroyed: bool) -> bool {
        let server_side = self.is_server_side_block_breaking();
        // Be tolerant for obsidian-like blocks
        (server_side && progress >= 1.0) || (bedrock_destroyed && progress >= 0.65)
    }

    /// Clear current breaking variables.
    ///
    /// Ported from: `BlockBreakHandler.clearCurrentVariables`. Note Java does *not* reset
    /// `serverSideBlockBreaking` here - it's only ever reassigned at the top of
    /// [`Self::handle_start_break`], so its stale value between breaks is never read.
    pub fn clear_current(&self) {
        self.set_current_block_pos(None);
        self.set_current_block_state_id(None);
        self.set_current_block_face(None);
        self.set_current_progress(0.0);
        self.set_updated_server_block_state_id(None);
        *self.current_item_stack.write().unwrap() = None;
    }

    /// Full reset including last mined position
    pub fn reset(&self) {
        self.clear_current();
        self.set_last_mined_position(None);
        self.destruction_progress.lock().clear();
    }

    /// Main entrypoint that handles block breaking actions, if present. Ticks the handler if no
    /// breaking actions were performed.
    ///
    /// Ported from: `BlockBreakHandler.handlePlayerAuthInputPacket`.
    pub fn handle_player_auth_input_packet(&self, session: &GeyserSession, packet: &PlayerAuthInputPacket) {
        if packet
            .input_data
            .contains(&PlayerAuthInputData::PerformBlockActions)
        {
            self.handle_block_break_actions(session, packet);
            self.restored_blocks.lock().clear();
            self.set_item_frame_pos(None);
        } else {
            self.tick(session);
        }
    }

    /// Ported from: `BlockBreakHandler.tick`.
    fn tick(&self, session: &GeyserSession) {
        if let (Some(face), Some(pos), Some(_)) = (
            self.current_block_face(),
            self.current_block_pos(),
            self.current_block_state_id(),
        ) {
            let state = self.get_current_block_state(session, pos);
            self.handle_continue_destroy(session, pos, state, face, false, false, session.client_ticks());
        }
    }

    /// Ported from: `BlockBreakHandler.handleBlockBreakActions`.
    fn handle_block_break_actions(&self, session: &GeyserSession, packet: &PlayerAuthInputPacket) {
        let actions = &packet.player_actions;
        for i in 0..actions.len() {
            let action_data = &actions[i];
            let position: BlockPos = action_data.block_position;
            // Worth noting: as of Bedrock 1.21.101, the client sends weird values for the face,
            // outside the [0;6) range, when sending ABORT_BREAK - face isn't used for
            // ABORT_BREAK, so it's fine; each other branch converts its own face individually.
            match action_data.action {
                PlayerActionType::DropItem => {
                    session.send_player_action(
                        PlayerActionStatus::DropItem,
                        position.0,
                        position.1,
                        position.2,
                        to_java_direction(Direction::from_face(action_data.face)),
                        0,
                    );
                }
                PlayerActionType::StartBreak => {
                    // New block being broken - ignore previously mined position since that's no
                    // longer relevant.
                    self.set_last_mined_position(None);

                    if self.test_for_item_frame_entity(session, position)
                        || self.abort_due_to_block_restoring(session, position)
                    {
                        continue;
                    }

                    let state = self.get_current_block_state(session, position);
                    if self.test_for_lectern(session, position, state) {
                        continue;
                    }

                    if !self.can_break(session, position, state) {
                        block_utils::send_bedrock_stop_block_break(session, bu_pos(position));
                        self.restored_blocks.lock().insert(position);
                        continue;
                    }

                    self.handle_start_break(
                        session,
                        position,
                        state,
                        Direction::from_face(action_data.face),
                        packet.tick,
                    );
                }
                PlayerActionType::BlockContinueDestroy => {
                    if self.test_for_item_frame_entity(session, position)
                        || self.test_for_last_break_pos_or_reset(position)
                        || self.abort_due_to_block_restoring(session, position)
                    {
                        continue;
                    }

                    // The client loves to send this block action alongside BLOCK_PREDICT_DESTROY
                    // in the same packet; we can skip handling this action about the current
                    // position if the next action is also about it.
                    if self.current_block_pos() == Some(position) && i < actions.len() - 1 {
                        let next_action = &actions[i + 1];
                        if next_action.block_position == position {
                            continue;
                        }
                    }

                    let state = self.get_current_block_state(session, position);
                    if !self.can_break(session, position, state) {
                        block_utils::send_bedrock_stop_block_break(session, bu_pos(position));
                        self.restored_blocks.lock().insert(position);

                        // Also abort old / "current" block breaking, if there is one in progress.
                        if self.current_block_pos() != Some(position) {
                            self.handle_abort_breaking(session, position);
                        }
                        continue;
                    }

                    self.handle_continue_destroy(
                        session,
                        position,
                        state,
                        Direction::from_face(action_data.face),
                        false,
                        true,
                        packet.tick,
                    );
                }
                PlayerActionType::BlockPredictDestroy => {
                    if self.test_for_item_frame_entity(session, position) {
                        continue;
                    }

                    // At this point it's safe to assume that we won't get subsequent block
                    // actions on this position, so reset it and return since we've already
                    // broken the block.
                    if self.last_mined_position() == Some(position) {
                        self.set_last_mined_position(None);
                        // The server's answer to our break corrects this prediction. But a client
                        // that mines slower than we calculated only predicts after the answer.
                        // Nothing else would bring the block back if the server kept it.
                        if session.emulate_post_1_18_logic()
                            && !session.world_cache().has_unverified_prediction(position)
                        {
                            let (x, y, z) = position;
                            block_utils::restore_correct_block_and_item(
                                session,
                                bu_pos(position),
                                session.get_block_at(x, y, z),
                                session.held_item_slot(),
                            );
                        }
                        continue;
                    }

                    // Not using abort_due_to_block_restoring here as we're fully restoring the
                    // block, to counteract Bedrock's own client-side prediction.
                    if !self.restored_blocks.lock().is_empty() {
                        let (x, y, z) = position;
                        let fresh_state = session.get_block_at(x, y, z);
                        block_utils::restore_correct_block_and_item(
                            session,
                            bu_pos(position),
                            fresh_state,
                            session.held_item_slot(),
                        );
                        continue;
                    }

                    let state = self.get_current_block_state(session, position);
                    let valid = self.current_block_pos() == Some(position);
                    if !self.can_break(session, position, state) || !valid {
                        if !valid {
                            tracing::warn!(
                                "Player {} tried to break block at {:?} ({:?}), without starting to destroy it!",
                                session.bedrock_username(),
                                position,
                                self.current_block_pos()
                            );
                            // Java calls `handleAbortBreaking(currentBlockPos)` unconditionally
                            // here, which would NPE if `currentBlockPos` is null (matches
                            // `!valid`'s only other cause). Skip the call in that case instead of
                            // replicating the crash - still falls through to the restore below.
                            if let Some(cur) = self.current_block_pos() {
                                self.handle_abort_breaking(session, cur);
                            }
                        }
                        block_utils::stop_break_and_restore_block(session, bu_pos(position), state);
                        self.restored_blocks.lock().insert(position);
                        continue;
                    }

                    self.handle_predict_destroy(
                        session,
                        position,
                        state,
                        Direction::from_face(action_data.face),
                        packet.tick,
                    );
                }
                PlayerActionType::AbortBreak => {
                    // Also handles item frame interactions in adventure mode.
                    if self.test_for_item_frame_entity(session, position) {
                        continue;
                    }

                    let state = self.get_current_block_state(session, position);
                    if self.test_for_lectern(session, position, state) {
                        continue;
                    }

                    self.handle_abort_breaking(session, position);
                }
                other => {
                    tracing::warn!(
                        "Unknown block break action ({:?}) received! (origin: {})",
                        other,
                        session.bedrock_username()
                    );
                    session.disconnect("Invalid block breaking action received!");
                }
            }
        }
    }

    /// Ported from: `BlockBreakHandler.handleStartBreak`.
    fn handle_start_break(&self, session: &GeyserSession, position: BlockPos, state: i32, face: Direction, _tick: u64) {
        let item = session.player_inventory().read().item_in_hand().clone();

        // Account for fire - the client likes to hit the block behind.
        let fire_pos = block_utils::get_block_position_on_face(bu_pos(position), to_bu_direction(face));
        let fire_state = session
            .chunk_cache()
            .read()
            .get_block_at(fire_pos.x, fire_pos.y, fire_pos.z);
        let fire_state = BlockState::from_java_id(fire_state);
        if fire_state.is("fire") || fire_state.is("soul_fire") {
            let sequence = session.world_cache().next_prediction_sequence();
            session.send_player_action(
                PlayerActionStatus::StartedDigging,
                fire_pos.x,
                fire_pos.y,
                fire_pos.z,
                to_java_direction(face),
                sequence,
            );
        }

        // % block breaking progress in this tick.
        let break_progress = self.calculate_break_progress(session, state, &item);

        // Insta-breaking should be treated differently; don't send STOP_BREAK for these.
        if session.instabuild() || break_progress >= 1.0 {
            self.destroy_block(session, state, position, face, true);
            self.set_last_mined_position(Some(position));
        } else {
            // If the block is custom or the breaking item is custom, we must keep track of
            // break time ourselves.
            let custom_item_matches = ItemTranslator::has_custom_tool(session, &item);
            let is_non_vanilla_block = BlockState::from_java_id(state).is_non_vanilla();
            let block_state_override =
                CustomBlockRegistryPopulator::has_vanilla_state_override(state);
            let non_vanilla_custom_item = session.item_mappings().is_non_vanilla(item.java_id());
            let skull_block_override =
                session.skull_cache().read().defined_block(position).is_some();

            self.set_server_side_block_breaking(
                is_non_vanilla_block
                    || block_state_override
                    || custom_item_matches
                    || non_vanilla_custom_item
                    || skull_block_override,
            );

            let data = (65535.0 / block_utils::reciprocal(break_progress as f64)) as i32;
            let start_break = LevelEventPacket::new(
                level_events::BLOCK_START_BREAK,
                Vector3f::new(position.0 as f32, position.1 as f32, position.2 as f32),
                data,
            );
            session.send_packet(&start_break);

            block_utils::spawn_block_break_particles(session, to_bu_direction(face), bu_pos(position), state);

            self.set_current_block_face(Some(face));
            self.set_current_block_pos(Some(position));
            self.set_current_block_state_id(Some(state));
            *self.current_item_stack.write().unwrap() = Some(item);
            // The Java client calls MultiPlayerGameMode#startDestroyBlock which would set this
            // to zero, but also #continueDestroyBlock in the same tick to advance the break
            // progress.
            self.set_current_progress(break_progress);

            let sequence = session.world_cache().next_prediction_sequence();
            session.send_player_action(
                PlayerActionStatus::StartedDigging,
                position.0,
                position.1,
                position.2,
                to_java_direction(face),
                sequence,
            );
        }
    }

    /// Ported from: `BlockBreakHandler.handleContinueDestroy`.
    #[allow(clippy::too_many_arguments)]
    fn handle_continue_destroy(
        &self,
        session: &GeyserSession,
        position: BlockPos,
        state: i32,
        face: Direction,
        bedrock_destroyed: bool,
        send_particles: bool,
        tick: u64,
    ) {
        // Position mismatch == we break a new block! Bedrock won't send START_BREAK when
        // continuously mining. That applies in creative mode too! Further: we should also
        // "start" breaking the block anew if the held item changes.
        if self.current_block_state_id().is_some()
            && self.current_block_pos() == Some(position)
            && self.same_item_stack(session)
        {
            self.set_current_block_face(Some(face));

            let item = session.player_inventory().read().item_in_hand().clone();
            let new_progress = self.calculate_break_progress(session, state, &item);
            self.add_progress(new_progress);
            let current_progress = self.current_progress();
            let total_break_time = block_utils::reciprocal(new_progress as f64);

            if send_particles || (self.is_server_side_block_breaking() && current_progress % 4.0 == 0.0) {
                block_utils::spawn_block_break_particles(session, to_bu_direction(face), bu_pos(position), state);
            }

            // Let's be a bit lenient here; the Vanilla server is as well.
            if self.may_break(current_progress, bedrock_destroyed) {
                self.destroy_block(session, state, position, face, false);
                if !bedrock_destroyed {
                    // Only store it if we need to ignore subsequent Bedrock block actions.
                    self.set_last_mined_position(Some(position));
                }
                return;
            } else if bedrock_destroyed {
                block_utils::restore_correct_block(session, bu_pos(position), state);
            }

            // Update the break time in the event that player conditions changed (jumping,
            // effects applied).
            let data = (65535.0 / total_break_time) as i32;
            let update_break = LevelEventPacket::new(
                level_events::BLOCK_UPDATE_BREAK,
                Vector3f::new(position.0 as f32, position.1 as f32, position.2 as f32),
                data,
            );
            session.send_packet(&update_break);
        } else {
            // Don't store last mined position; we don't want to ignore any actions now that
            // we've switched!
            self.set_last_mined_position(None);
            // We have switched - either between blocks, or the stack we're using to break the
            // block.
            if let Some(cur_pos) = self.current_block_pos() {
                let update_break = LevelEventPacket::new(
                    level_events::BLOCK_UPDATE_BREAK,
                    Vector3f::new(position.0 as f32, position.1 as f32, position.2 as f32),
                    0,
                );
                session.send_packet_immediately(&update_break);

                // Prevent ghost blocks when Bedrock thinks it destroyed a block and wants to
                // "move on", while it wasn't actually destroyed on our end.
                if bedrock_destroyed {
                    let cur_state = self.current_block_state_id().unwrap_or(state);
                    block_utils::restore_correct_block(session, bu_pos(cur_pos), cur_state);
                }

                self.handle_abort_breaking(session, cur_pos);
            }

            self.handle_start_break(session, position, state, face, tick);
        }
    }

    /// Ported from: `BlockBreakHandler.handlePredictDestroy`.
    fn handle_predict_destroy(&self, session: &GeyserSession, position: BlockPos, state: i32, face: Direction, tick: u64) {
        self.handle_continue_destroy(session, position, state, face, true, true, tick);
    }

    /// Ported from: `BlockBreakHandler.handleAbortBreaking`.
    fn handle_abort_breaking(&self, session: &GeyserSession, position: BlockPos) {
        // Bedrock edition "confirms" it stopped breaking blocks by sending an abort packet - we
        // don't forward those, as a Java client wouldn't send those either.
        if let Some(cur_pos) = self.current_block_pos() {
            session.send_player_action(
                PlayerActionStatus::CancelledDigging,
                cur_pos.0,
                cur_pos.1,
                cur_pos.2,
                to_java_direction(Direction::Down),
                0,
            );
        }

        block_utils::send_bedrock_stop_block_break(session, bu_pos(position));
        self.clear_current();
    }

    /// Tests for a previous item frame block interaction, or the presence of an item frame at
    /// the position.
    ///
    /// Ported from: `BlockBreakHandler.testForItemFrameEntity`. Returns whether block breaking
    /// must stop due to an item frame interaction.
    fn test_for_item_frame_entity(&self, session: &GeyserSession, position: BlockPos) -> bool {
        // Already interacted with item frame or lectern, skip.
        if self.item_frame_pos() == Some(position) {
            return true;
        }

        if let Some(item_frame) = item_frame_at(session, position) {
            session.send_entity_attack(item_frame.entity_id());
            self.set_item_frame_pos(Some(position));
            return true;
        }
        false
    }

    /// Ported from: `BlockBreakHandler.testForLectern`.
    fn test_for_lectern(&self, session: &GeyserSession, position: BlockPos, state: i32) -> bool {
        // Already interacted with item frame or lectern, skip.
        if self.item_frame_pos() == Some(position) {
            return true;
        }

        // Cannot take out lectern books in adventure mode.
        if session.game_mode() == 2 {
            return false;
        }

        // Client wants to take out books
        if BlockState::from_java_id(state).is_true("has_book") {
            session.set_dropping_lectern_book(true);

            session.use_item_on(
                Hand::MainHand,
                position.0,
                position.1,
                position.2,
                JavaDirection::Down,
                0.0,
                0.0,
                0.0,
            );
            self.set_item_frame_pos(Some(position));
            return true;
        }

        false
    }

    /// Tests whether the block action should be processed by testing whether this action (or any
    /// other block action in this tick) was already rejected before.
    ///
    /// Ported from: `BlockBreakHandler.abortDueToBlockRestoring`.
    fn abort_due_to_block_restoring(&self, session: &GeyserSession, position: BlockPos) -> bool {
        // If it already contains our position, we can assume that a stop / restore was already
        // sent.
        if self.restored_blocks.lock().contains(&position) {
            return true;
        }

        // We don't want to continue handling even new blocks as those could be e.g. behind a
        // block which is not broken.
        if !self.restored_blocks.lock().is_empty() {
            block_utils::send_bedrock_stop_block_break(session, bu_pos(position));
            self.restored_blocks.lock().insert(position);

            if let Some(cur_pos) = self.current_block_pos() {
                if cur_pos != position {
                    self.restored_blocks.lock().insert(cur_pos);
                    self.handle_abort_breaking(session, cur_pos);
                }
            }

            return true;
        }
        false
    }

    /// Checks whether a block interaction may proceed, or whether it must be interrupted. This
    /// includes world border, "hands busy" (boat steering), and game mode checks.
    ///
    /// Ported from: `BlockBreakHandler.canBreak`.
    fn can_break(&self, session: &GeyserSession, position: BlockPos, state: i32) -> bool {
        if session.is_hands_busy() || !session.world_border().is_inside_border_boundaries(session) {
            return false;
        }

        // `session.game_mode()`: 0=survival, 1=creative, 2=adventure, 3=spectator.
        match session.game_mode() {
            3 => return false,
            2 => {
                let item = session.player_inventory().read().item_in_hand().clone();
                if !self.calculate_predicate(session, state, &item) {
                    return false;
                }
            }
            _ => {}
        }

        let player_pos = session.player_entity().position();
        let eye_pos = crate::entity::Vec3f {
            x: player_pos.x,
            y: player_pos.y + session.eye_height(),
            z: player_pos.z,
        };
        crate::translator::protocol::bedrock::inventory_transaction::can_interact_with_block(session, eye_pos, position)
    }

    /// Ported from: `BlockBreakHandler.canDestroyBlock`.
    fn can_destroy_block(&self, session: &GeyserSession, state: i32) -> bool {
        let instabuild = session.instabuild();
        if instabuild {
            let item = session.player_inventory().read().item_in_hand().clone();
            if let Some(java_identifier) = session
                .item_mappings()
                .get_mapping(item.java_id())
                .map(|mapping| mapping.java_identifier.clone())
            {
                let component_cache = session.component_cache().read();
                if let Some(DataComponentValue::Tool(tool)) =
                    item.get_component(&java_identifier, &component_cache, DataComponentType::Tool)
                {
                    if !tool.can_destroy_blocks_in_creative {
                        return false;
                    }
                }
            }
        }

        if let Some(block) = BlockState::from_java_id(state).block() {
            let block = block.identifier();
            let is_game_master_block = crate::registry::r#type::UtilMappings::get()
                .game_master_blocks()
                .iter()
                .any(|identifier| identifier.as_string() == block);
            if is_game_master_block && (!instabuild || session.op_permission_level() < 2) {
                return false;
            }
        }

        state != block_utils::JAVA_AIR_STATE_ID
    }

    /// Ported from: `BlockBreakHandler.destroyBlock`.
    fn destroy_block(&self, session: &GeyserSession, state: i32, position: BlockPos, direction: Direction, instamine: bool) {
        let status = if instamine {
            PlayerActionStatus::StartedDigging
        } else {
            PlayerActionStatus::FinishedDigging
        };
        let sequence = session.world_cache().next_prediction_sequence();
        session.send_player_action(status, position.0, position.1, position.2, to_java_direction(direction), sequence);
        session.world_cache().mark_position_in_sequence(session, position);

        if self.can_destroy_block(session, state) {
            block_utils::spawn_block_break_particles(session, to_bu_direction(direction), bu_pos(position), state);
            block_utils::send_bedrock_block_destroy(session, bu_pos(position), state);
        } else {
            block_utils::restore_correct_block(session, bu_pos(position), state);
        }
        self.clear_current();
    }

    /// Ported from: `BlockBreakHandler.calculateBreakProgress`.
    fn calculate_break_progress(&self, session: &GeyserSession, state: i32, stack: &GeyserItemStack) -> f32 {
        match BlockState::from_java_id(state).block() {
            Some(block) => block_utils::calculate_block_mining_progress_per_tick(session, block, stack),
            None => 0.0,
        }
    }

    /// Helper method to ignore all insta-break actions that were already sent to the Java
    /// server. This ensures that Geyserite does not send a FINISH_DIGGING player action for
    /// instantly mined blocks, or those mined while in creative mode.
    ///
    /// Ported from: `BlockBreakHandler.testForLastBreakPosOrReset`.
    fn test_for_last_break_pos_or_reset(&self, position: BlockPos) -> bool {
        if self.last_mined_position() == Some(position) {
            return true;
        }
        self.set_last_mined_position(None);
        false
    }

    /// Ported from: `BlockBreakHandler.sameItemStack`.
    fn same_item_stack(&self, session: &GeyserSession) -> bool {
        let Some(current) = self.current_item_stack.read().unwrap().clone() else {
            return false;
        };
        let stack = session.player_inventory().read().item_in_hand().clone();
        if current.is_empty() && stack.is_empty() {
            return true;
        }
        if current.java_id() != stack.java_id() {
            return false;
        }

        current.component_patch() == stack.component_patch()
    }

    /// Ported from: `BlockBreakHandler.getCurrentBlockState`.
    fn get_current_block_state(&self, session: &GeyserSession, position: BlockPos) -> i32 {
        if self.current_block_pos() == Some(position) {
            if let Some(updated) = self.updated_server_block_state_id.write().unwrap().take() {
                return updated;
            }
            if let Some(state) = self.current_block_state_id() {
                return state;
            }
        }

        *self.updated_server_block_state_id.write().unwrap() = None;
        let (x, y, z) = position;
        session.get_block_at(x, y, z)
    }

    /// Ported from: `BlockBreakHandler.BlockPredicateCache.calculatePredicate`.
    fn calculate_predicate(&self, session: &GeyserSession, state: i32, stack: &GeyserItemStack) -> bool {
        // An empty stack will never pass.
        if stack.is_empty() {
            return false;
        }

        let Some(java_identifier) = session
            .item_mappings()
            .get_mapping(stack.java_id())
            .map(|mapping| mapping.java_identifier.clone())
        else {
            return false;
        };

        let can_break = {
            let component_cache = session.component_cache().read();
            match stack.get_component(&java_identifier, &component_cache, DataComponentType::CanBreak) {
                // Neither will a stack without CAN_BREAK.
                Some(DataComponentValue::AdventureModePredicate(predicate)) => predicate,
                _ => return false,
            }
        };

        let mut cache = self.block_predicate_cache.lock();
        if cache.last_block_state == Some(state)
            && cache.last_result.is_some()
            && cache
                .last_item_stack
                .as_ref()
                .is_some_and(|last| full_item_stack_eq(last, stack))
        {
            return cache.last_result.expect("checked above");
        }

        cache.last_block_state = Some(state);
        cache.last_item_stack = Some(stack.clone());

        // Any of the predicates have to match for the stack to match.
        for predicate in &can_break.predicates {
            if block_utils::block_matches_predicate(session, state, predicate) {
                cache.last_result = Some(true);
                return true;
            }
        }
        cache.last_result = Some(false);
        false
    }
}

impl Default for BlockBreakHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{PlayerBlockActionData, UpdateBlockPacket};

    use super::*;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{place, standing_player};

    /// The client doesn't know how long blocks and items of mods take, so it is told and Geyserite
    /// decides when the block is broken
    #[tokio::test]
    async fn the_server_decides_when_blocks_of_mods_break() {
        crate::registry::Registries::load();
        let first = crate::level::block::java_block::register_mod_blocks();
        let session = GeyserSession::for_test().await;
        session.set_upstream_initialized(true);
        session.player_entity().base().set_on_ground(true);
        // Its data is the progress in one tick and 65535
        let start = |state: i32| {
            let handler = BlockBreakHandler::new();
            handler.handle_start_break(&session, (0, 64, 0), state, Direction::Up, 0);
            let started = session.take_sent::<LevelEventPacket>();
            let started = started.iter().find(|it| it.event_type == level_events::BLOCK_START_BREAK);
            (handler.is_server_side_block_breaking(), started.unwrap().data)
        };
        // By hand: 100 ticks for every point of hardness if it needs a tool, or else 30. Java also
        // rounds the first one up.
        assert_eq!(start(first), (true, 65535 / 201));
        assert_eq!(start(first + 1), (true, 65535 / 120));
        // Can't be broken
        assert_eq!(start(first + 4), (true, 0));
        let stone = BlockState::by_identifier("minecraft:stone").unwrap();
        assert_eq!(start(stone.java_id()), (false, 65535 / 150));
    }

    #[test]
    fn test_direction() {
        assert_eq!(Direction::from_face(0), Direction::Down);
        assert_eq!(Direction::from_face(1), Direction::Up);
        assert_eq!(Direction::from_face(5), Direction::East);
    }

    #[test]
    fn test_handler_progress() {
        let handler = BlockBreakHandler::new();
        assert_eq!(handler.current_progress(), 0.0);
        
        handler.add_progress(0.5);
        assert!((handler.current_progress() - 0.5).abs() < 0.001);
        
        handler.add_progress(0.3);
        assert!((handler.current_progress() - 0.8).abs() < 0.001);
    }

    #[test]
    fn test_may_break() {
        let handler = BlockBreakHandler::new();
        
        // Server-side: needs 100%
        handler.set_server_side_block_breaking(true);
        assert!(!handler.may_break(0.99, false));
        assert!(handler.may_break(1.0, false));
        
        // Bedrock destroyed: needs 65%
        handler.set_server_side_block_breaking(false);
        assert!(!handler.may_break(0.5, true));
        assert!(handler.may_break(0.65, true));
    }

    #[test]
    fn test_reset() {
        let handler = BlockBreakHandler::new();
        handler.set_current_block_pos(Some((10, 64, -20)));
        handler.set_current_progress(0.5);

        handler.reset();
        assert!(handler.current_block_pos().is_none());
        assert_eq!(handler.current_progress(), 0.0);
    }

    /// A client that breaks slower than we do tells us about it when the block is already gone
    #[tokio::test]
    async fn a_late_prediction_is_corrected_if_the_server_already_answered() {
        let session = standing_player().await;
        session.set_emulate_post_1_18_logic(true);
        let position = (9, 64, 8);
        let predict = || {
            let handler = session.block_break_handler();
            handler.set_last_mined_position(Some(position));
            let mut packet = PlayerAuthInputPacket::default();
            packet.input_data.insert(PlayerAuthInputData::PerformBlockActions);
            packet.player_actions.push(PlayerBlockActionData {
                action: PlayerActionType::BlockPredictDestroy,
                block_position: position,
                face: 1,
            });
            session.take_sent::<UpdateBlockPacket>();
            handler.handle_player_auth_input_packet(&session, &packet);
            assert_eq!(handler.last_mined_position(), None);
            session.take_sent::<UpdateBlockPacket>()
        };

        // The answer to our own break comes later and corrects it
        place(&session, position, "minecraft:stone");
        session.world_cache().next_prediction_sequence();
        session.world_cache().mark_position_in_sequence(&session, position);
        assert!(predict().is_empty());

        // The server kept the block
        session.world_cache().end_predictions_up_to(&session, 1);
        let sent = predict();
        let stone = session.bedrock_block_id(session.get_block_at(9, 64, 8));
        assert_eq!(sent.len(), 2, "the block and its water");
        assert_eq!(sent[0].definition_runtime_id, stone);

        session.set_emulate_post_1_18_logic(false);
        assert!(predict().is_empty());
    }

    #[test]
    fn only_the_last_200_blocks_others_break_are_known() {
        let handler = BlockBreakHandler::new();
        let progress = |tick| DestructionProgress {
            tick,
            stage: BlockBreakStage::Stage1,
            displayed_progress: 0.0,
            rate: 10,
        };
        for x in 0..200 {
            handler.put_destruction_progress((x, 0, 0), progress(1));
        }
        // An update doesn't take the place of another block, but makes it the newest one
        handler.put_destruction_progress((0, 0, 0), progress(2));
        assert_eq!(handler.destruction_progress((1, 0, 0)), Some(progress(1)));
        handler.put_destruction_progress((200, 0, 0), progress(3));
        assert_eq!(handler.destruction_progress((1, 0, 0)), None);
        assert_eq!(handler.destruction_progress((0, 0, 0)), Some(progress(2)));

        handler.remove_destruction_progress((0, 0, 0));
        assert_eq!(handler.destruction_progress((0, 0, 0)), None);
        handler.reset();
        assert_eq!(handler.destruction_progress((200, 0, 0)), None);
    }

    #[test]
    fn test_direction_conversions_round_trip() {
        for face in 0..6 {
            let local = Direction::from_face(face);
            let bu = to_bu_direction(local);
            let java = to_java_direction(local);
            assert_eq!(bu.ordinal(), face);
            assert_eq!(java as i32, face);
        }
    }

    #[test]
    fn test_full_item_stack_eq() {
        let a = GeyserItemStack::new(1, 1);
        let b = GeyserItemStack::new(1, 1);
        let different_id = GeyserItemStack::new(2, 1);
        let different_amount = GeyserItemStack::new(1, 2);

        assert!(full_item_stack_eq(&a, &b));
        assert!(!full_item_stack_eq(&a, &different_id));
        assert!(!full_item_stack_eq(&a, &different_amount));
    }

    #[test]
    fn test_bu_pos_conversion() {
        let converted = bu_pos((1, -2, 3));
        assert_eq!(converted, block_utils::BlockPos::new(1, -2, 3));
    }
}
