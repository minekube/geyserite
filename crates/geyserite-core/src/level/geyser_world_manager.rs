//! Geyser world manager with erosion support
//!
//! Ported from: org/geysermc/geyser/level/GeyserWorldManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/GeyserWorldManager.java

use crate::level::GameRule;
use crate::session::GeyserSession;
use geyserite_protocol_java::protocol::data::game::entity::player::GameMode;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

// Placeholder for WorldManager base
struct WorldManager;

impl WorldManager {
    fn new() -> Self {
        Self
    }

    fn set_game_rule(&self, _session: &mut GeyserSession, _name: &str, _value: &str) {}

    fn get_block_at_async(
        &self,
        _session: &GeyserSession,
        _x: i32,
        _y: i32,
        _z: i32,
    ) -> Pin<Box<dyn Future<Output = Result<i32, String>> + Send>> {
        Box::pin(async move { Ok(0) })
    }

    fn get_blocks_at(&self, _session: &GeyserSession, _iter: &dyn Iterator<Item = (i32, i32, i32)>) -> Vec<i32> {
        Vec::new()
    }
}

/// World manager implementation using erosion for block lookups
pub struct GeyserWorldManager {
    base: WorldManager,
    /// Cache of gamerule values
    gamerule_cache: HashMap<String, String>,
}

impl GeyserWorldManager {
    /// Creates a new Geyser world manager
    pub fn new() -> Self {
        Self {
            base: WorldManager::new(),
            gamerule_cache: HashMap::new(),
        }
    }

    /// Gets the block at the given position
    pub fn get_block_at(&self, _session: &GeyserSession, _x: i32, _y: i32, _z: i32) -> i32 {
        // TODO: implement erosion handler check
        // let erosion_handler = session.erosion_handler().as_active();
        // if let Some(erosion_handler) = erosion_handler {
        //     if session.is_closed() { return 0; }
        //     // send packet, await future
        // } else {
        //     session.chunk_cache().get_block_at(x, y, z)
        // }
        0
    }

    /// Gets the block at the given position asynchronously
    pub fn get_block_at_async(
        &self,
        session: &GeyserSession,
        _x: i32,
        _y: i32,
        _z: i32,
    ) -> Pin<Box<dyn Future<Output = Result<i32, String>> + Send>> {
        // TODO: implement erosion handler check
        self.base.get_block_at_async(session, _x, _y, _z)
    }

    /// Gets multiple blocks in a batch
    pub fn get_blocks_at(
        &self,
        session: &GeyserSession,
        iter: &dyn Iterator<Item = (i32, i32, i32)>,
    ) -> Vec<i32> {
        // TODO: implement erosion handler check
        self.base.get_blocks_at(session, iter)
    }

    /// Checks if this manager has its own chunk cache
    pub fn has_own_chunk_cache(&self) -> bool {
        // This implementation can only fetch data from the session chunk cache
        false
    }

    /// Sets a gamerule value
    pub fn set_game_rule(&mut self, session: &mut GeyserSession, name: String, value: String) {
        self.base.set_game_rule(session, &name, &value);
        self.gamerule_cache.insert(name, value);
    }

    /// Gets a boolean gamerule value
    pub fn get_game_rule_bool(&self, _session: &GeyserSession, game_rule: &GameRule) -> bool {
        if let Some(value) = self.gamerule_cache.get(game_rule.java_id()) {
            value.parse().unwrap_or(game_rule.default_boolean_value())
        } else {
            game_rule.default_boolean_value()
        }
    }

    /// Gets an integer gamerule value
    pub fn get_game_rule_int(&self, _session: &GeyserSession, game_rule: &GameRule) -> i32 {
        if let Some(value) = self.gamerule_cache.get(game_rule.java_id()) {
            value.parse().unwrap_or(game_rule.default_int_value())
        } else {
            game_rule.default_int_value()
        }
    }

    /// Gets the default game mode
    pub fn get_default_game_mode(&self, _session: &GeyserSession) -> GameMode {
        GameMode::Survival
    }
}

impl Default for GeyserWorldManager {
    fn default() -> Self {
        Self::new()
    }
}
