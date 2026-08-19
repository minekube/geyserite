//! Geyser world manager with erosion support
//!
//! Ported from: org/geysermc/geyser/level/GeyserWorldManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/GeyserWorldManager.java
//!
//! This world manager fetches block data from the session's chunk cache.
//! Erosion handler support (for plugin integration) can be added when erosion
//! infrastructure is implemented.

use crate::level::GameRule;
use crate::session::GeyserSession;
use geyserite_protocol_java::packets::common::GameMode;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

/// World manager implementation using chunk cache for block lookups
///
/// This is the default world manager implementation that reads block data
/// from the session's chunk cache. When erosion handler support is needed
/// (for plugin-based world access), the erosion path can be added.
pub struct GeyserWorldManager {
    /// Cache of gamerule values (key: gamerule java ID, value: string representation)
    gamerule_cache: HashMap<String, String>,
}

impl GeyserWorldManager {
    /// Creates a new Geyser world manager
    pub fn new() -> Self {
        Self {
            gamerule_cache: HashMap::new(),
        }
    }

    /// Gets the block at the given position
    ///
    /// Uses the session's chunk cache to look up the block state.
    /// Returns 0 (air) if the chunk is not loaded or lookup fails.
    pub fn get_block_at(&self, session: &GeyserSession, x: i32, y: i32, z: i32) -> i32 {
        // Note: Erosion handler support can be added here when available:
        // if let Some(erosion) = session.erosion_handler().as_active() {
        //     return erosion.get_block_at(x, y, z);
        // }

        // Use chunk cache for block lookup
        session.chunk_cache().read().get_block_at(x, y, z)
    }

    /// Gets the block at the given position asynchronously
    ///
    /// Returns a future that resolves to the block state at the position.
    pub fn get_block_at_async(
        &self,
        session: &GeyserSession,
        x: i32,
        y: i32,
        z: i32,
    ) -> Pin<Box<dyn Future<Output = Result<i32, String>> + Send>> {
        // Get block synchronously from chunk cache and wrap in future
        let block = self.get_block_at(session, x, y, z);
        Box::pin(async move { Ok(block) })
    }

    /// Gets multiple blocks in a batch
    ///
    /// Collects blocks at all positions provided by the iterator.
    pub fn get_blocks_at(
        &self,
        session: &GeyserSession,
        positions: Vec<(i32, i32, i32)>,
    ) -> Vec<i32> {
        positions
            .into_iter()
            .map(|(x, y, z)| self.get_block_at(session, x, y, z))
            .collect()
    }

    /// Checks if this manager has its own chunk cache
    ///
    /// Matches Java: `GeyserWorldManager.hasOwnChunkCache()` also unconditionally
    /// returns `false`, since this implementation can only fetch data from the
    /// session's chunk cache.
    pub fn has_own_chunk_cache(&self) -> bool {
        false
    }

    /// Sets a gamerule value
    ///
    /// Caches the value for later retrieval.
    pub fn set_game_rule(&mut self, _: &mut GeyserSession, name: String, value: String) {
        self.gamerule_cache.insert(name, value);
    }

    /// Gets a boolean gamerule value
    ///
    /// Returns the cached value if present, otherwise the default.
    pub fn get_game_rule_bool(&self, game_rule: &GameRule) -> bool {
        if let Some(value) = self.gamerule_cache.get(game_rule.java_id()) {
            value.parse().unwrap_or(game_rule.default_bool())
        } else {
            game_rule.default_bool()
        }
    }

    /// Gets an integer gamerule value
    ///
    /// Returns the cached value if present, otherwise the default.
    pub fn get_game_rule_int(&self, game_rule: &GameRule) -> i32 {
        if let Some(value) = self.gamerule_cache.get(game_rule.java_id()) {
            value.parse().unwrap_or(game_rule.default_int())
        } else {
            game_rule.default_int()
        }
    }

    /// Gets the default game mode
    ///
    /// Returns Survival as the default game mode (matching Java behavior).
    pub fn get_default_game_mode(&self) -> GameMode {
        GameMode::Survival
    }
}

impl Default for GeyserWorldManager {
    fn default() -> Self {
        Self::new()
    }
}
