//! Block break handler
//!
//! Ported from: org/geysermc/geyser/session/cache/BlockBreakHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/BlockBreakHandler.java
//!
//! Handles block breaking logic including progress tracking, custom blocks/items,
//! and synchronization with the Java server.
//!
//! # Not yet wired to real input
//!
//! Only the state container below is ported (`BlockBreakStage`, `Direction`,
//! `DestructionStageEntry`, and this struct's fields/accessors). Java's actual entry points -
//! `handlePlayerAuthInputPacket`, `handleBlockBreakActions`, `handleStartBreak`,
//! `handleContinueDestroy`, `handlePredictDestroy`, `handleAbortBreaking`,
//! `testForItemFrameEntity`, `testForLectern`, `canBreak`, `canDestroyBlock`, `destroyBlock`,
//! `calculateBreakProgress` - are not ported, and nothing calls into this struct from Bedrock
//! input, so `current_block_pos()` is always `None` in practice. See
//! `crate::translator::inventory::lectern`'s module doc for the itemized list of missing
//! Rust-side dependencies (confirmed, as of a 2026-08 investigation, not tractable to port in
//! one pass) before attempting to wire this up.
//!
//! The `destruction_stage_cache` field is the one exception: it backs
//! `crate::translator::protocol::java::block_destruction::JavaBlockDestructionTranslator`,
//! which *is* fully wired (mirroring `JavaBlockDestructionTranslator.java`'s own narrow use of
//! `BlockBreakHandler`'s `destructionStageCache` field only - it never calls any of the
//! unported methods listed above).

use std::collections::HashSet;
use std::sync::RwLock;
use std::time::{Duration, Instant};

use parking_lot::Mutex;

/// Block position type
pub type BlockPos = (i32, i32, i32);

/// Block break stage from Java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum BlockBreakStage {
    Stage0 = 0,
    Stage1 = 1,
    Stage2 = 2,
    Stage3 = 3,
    Stage4 = 4,
    Stage5 = 5,
    Stage6 = 6,
    Stage7 = 7,
    Stage8 = 8,
    Stage9 = 9,
    Reset = 10,
}

impl BlockBreakStage {
    /// Get from ordinal value
    pub fn from_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::Stage0),
            1 => Some(Self::Stage1),
            2 => Some(Self::Stage2),
            3 => Some(Self::Stage3),
            4 => Some(Self::Stage4),
            5 => Some(Self::Stage5),
            6 => Some(Self::Stage6),
            7 => Some(Self::Stage7),
            8 => Some(Self::Stage8),
            9 => Some(Self::Stage9),
            10 => Some(Self::Reset),
            _ => None,
        }
    }

    /// Get ordinal value
    pub fn ordinal(&self) -> i32 {
        *self as i32
    }
}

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

/// Cached destruction stage entry
#[derive(Debug, Clone)]
pub struct DestructionStageEntry {
    /// Entity ID that caused this stage
    pub entity_id: i64,
    /// The break stage
    pub stage: BlockBreakStage,
    /// The session's client-tick counter (`GeyserSession::client_ticks()`) when this entry was
    /// recorded. Matches Java's `Pair<Long, BlockBreakStage>` first element - used by
    /// `JavaBlockDestructionTranslator` to estimate a Bedrock break-time from the ticks elapsed
    /// between successive stage updates, not wall-clock time.
    pub client_tick: u64,
    /// When this entry was created
    pub timestamp: Instant,
}

impl DestructionStageEntry {
    /// Create a new entry
    pub fn new(entity_id: i64, stage: BlockBreakStage, client_tick: u64) -> Self {
        Self {
            entity_id,
            stage,
            client_tick,
            timestamp: Instant::now(),
        }
    }

    /// Check if this entry is expired (3 minutes)
    pub fn is_expired(&self) -> bool {
        self.timestamp.elapsed() > Duration::from_secs(180)
    }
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
    /// Destruction stage cache for other players
    destruction_stage_cache: Mutex<Vec<(BlockPos, DestructionStageEntry)>>,
}

impl BlockBreakHandler {
    /// Maximum cache size for destruction stages
    const MAX_CACHE_SIZE: usize = 200;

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
            destruction_stage_cache: Mutex::new(Vec::new()),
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

    /// Get cached destruction stage for a position
    pub fn get_destruction_stage(&self, pos: &BlockPos) -> Option<DestructionStageEntry> {
        let cache = self.destruction_stage_cache.lock();
        cache
            .iter()
            .find(|(p, entry)| p == pos && !entry.is_expired())
            .map(|(_, entry)| entry.clone())
    }

    /// Cache a destruction stage
    pub fn cache_destruction_stage(
        &self,
        pos: BlockPos,
        entity_id: i64,
        stage: BlockBreakStage,
        client_tick: u64,
    ) {
        let mut cache = self.destruction_stage_cache.lock();

        // Remove expired entries and limit size
        cache.retain(|(_, entry)| !entry.is_expired());
        if cache.len() >= Self::MAX_CACHE_SIZE {
            cache.remove(0);
        }

        // Update existing or add new
        if let Some((_, entry)) = cache.iter_mut().find(|(p, _)| *p == pos) {
            entry.entity_id = entity_id;
            entry.stage = stage;
            entry.client_tick = client_tick;
            entry.timestamp = Instant::now();
        } else {
            cache.push((pos, DestructionStageEntry::new(entity_id, stage, client_tick)));
        }
    }

    /// Invalidate (remove) a cached destruction stage for a position.
    ///
    /// Ported from: `session.getBlockBreakHandler().getDestructionStageCache().invalidate(pos)`
    /// (`JavaBlockDestructionTranslator`'s `RESET` branch).
    pub fn invalidate_destruction_stage(&self, pos: &BlockPos) {
        self.destruction_stage_cache
            .lock()
            .retain(|(p, _)| p != pos);
    }

    /// Check if break may proceed based on progress
    pub fn may_break(&self, progress: f32, bedrock_destroyed: bool) -> bool {
        let server_side = self.is_server_side_block_breaking();
        // Be tolerant for obsidian-like blocks
        (server_side && progress >= 1.0) || (bedrock_destroyed && progress >= 0.65)
    }

    /// Clear current breaking variables
    pub fn clear_current(&self) {
        self.set_current_block_pos(None);
        self.set_current_block_state_id(None);
        self.set_current_block_face(None);
        self.set_current_progress(0.0);
        self.set_server_side_block_breaking(false);
        self.set_updated_server_block_state_id(None);
    }

    /// Full reset including last mined position
    pub fn reset(&self) {
        self.clear_current();
        self.set_last_mined_position(None);
        self.destruction_stage_cache.lock().clear();
    }
}

impl Default for BlockBreakHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_block_break_stage() {
        assert_eq!(BlockBreakStage::from_ordinal(5), Some(BlockBreakStage::Stage5));
        assert_eq!(BlockBreakStage::Stage5.ordinal(), 5);
        assert_eq!(BlockBreakStage::Reset.ordinal(), 10);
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

    #[test]
    fn test_destruction_stage_cache_roundtrip() {
        let handler = BlockBreakHandler::new();
        let pos = (1, 2, 3);
        assert!(handler.get_destruction_stage(&pos).is_none());

        handler.cache_destruction_stage(pos, 42, BlockBreakStage::Stage3, 100);
        let entry = handler.get_destruction_stage(&pos).unwrap();
        assert_eq!(entry.entity_id, 42);
        assert_eq!(entry.stage, BlockBreakStage::Stage3);
        assert_eq!(entry.client_tick, 100);

        // Updating the same position overwrites in place.
        handler.cache_destruction_stage(pos, 42, BlockBreakStage::Stage5, 108);
        let entry = handler.get_destruction_stage(&pos).unwrap();
        assert_eq!(entry.stage, BlockBreakStage::Stage5);
        assert_eq!(entry.client_tick, 108);
    }

    #[test]
    fn test_invalidate_destruction_stage() {
        let handler = BlockBreakHandler::new();
        let pos = (5, 5, 5);
        handler.cache_destruction_stage(pos, 1, BlockBreakStage::Stage1, 10);
        assert!(handler.get_destruction_stage(&pos).is_some());

        handler.invalidate_destruction_stage(&pos);
        assert!(handler.get_destruction_stage(&pos).is_none());
    }
}
