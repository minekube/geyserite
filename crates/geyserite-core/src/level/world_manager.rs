//! World manager for accessing world/block data
//!
//! Ported from: org/geysermc/geyser/level/WorldManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/WorldManager.java

use crate::level::block::BlockState;
use crate::level::game_rule::GameRule;
use crate::session::GeyserSession;
use std::future::Future;
use std::pin::Pin;

/// Manages or retrieves various information from the world
///
/// Everything in this trait should be safe to return empty values in the event
/// that chunk caching or similar functionality is disabled on the standalone
/// version of Geyser.
pub trait WorldManager: Send + Sync {
    /// Gets the Java block state at the specified location
    ///
    /// # Arguments
    /// * `session` - The session
    /// * `x` - The x coordinate to get the block at
    /// * `y` - The y coordinate to get the block at
    /// * `z` - The z coordinate to get the block at
    ///
    /// # Returns
    /// The block state at the specified location
    fn get_block_at(&self, session: &GeyserSession, x: i32, y: i32, z: i32) -> i32;

    /// Gets the Java block state at the specified location asynchronously
    ///
    /// Default implementation returns a completed future with the synchronous result.
    ///
    /// # Arguments
    /// * `session` - The session
    /// * `x` - The x coordinate
    /// * `y` - The y coordinate
    /// * `z` - The z coordinate
    ///
    /// # Returns
    /// Future resolving to the block state
    fn get_block_at_async(
        &self,
        session: &GeyserSession,
        x: i32,
        y: i32,
        z: i32,
    ) -> Pin<Box<dyn Future<Output = i32> + Send + 'static>> {
        let block = self.get_block_at(session, x, y, z);
        Box::pin(async move { block })
    }

    /// Checks whether or not this world manager requires a separate chunk cache/has access
    /// to more block data than the chunk cache
    ///
    /// Some world managers (e.g. Spigot) can provide access to block data outside of the
    /// chunk cache, and even with chunk caching disabled. This method provides a means to
    /// check if this manager has this capability.
    ///
    /// # Returns
    /// Whether or not this world manager has access to more block data than the chunk cache
    fn has_own_chunk_cache(&self) -> bool;

    /// Updates a gamerule value on the Java server
    ///
    /// Default implementation sends a command packet to the server.
    ///
    /// # Arguments
    /// * `session` - The session of the user that requested the change
    /// * `name` - The gamerule to change
    /// * `value` - The new value for the gamerule
    fn set_game_rule(&self, session: &mut GeyserSession, name: &str, value: &str) {
        let command = format!("gamerule {} {}", name, value);
        session.send_command(&command);
    }

    /// Gets a gamerule value as a boolean
    ///
    /// # Arguments
    /// * `session` - The session of the user that requested the value
    /// * `game_rule` - The gamerule to fetch the value of
    ///
    /// # Returns
    /// The boolean representation of the value
    fn get_game_rule_bool(&self, session: &GeyserSession, game_rule: GameRule) -> bool;

    /// Gets a gamerule value as an integer
    ///
    /// # Arguments
    /// * `session` - The session of the user that requested the value
    /// * `game_rule` - The gamerule to fetch the value of
    ///
    /// # Returns
    /// The integer representation of the value
    fn get_game_rule_int(&self, session: &GeyserSession, game_rule: GameRule) -> i32;

    /// Gets the default game mode of the server
    ///
    /// # Arguments
    /// * `session` - The player requesting the default game mode
    ///
    /// # Returns
    /// The default game mode of the server, or Survival if unknown
    fn get_default_game_mode(&self, session: &GeyserSession) -> GameMode;

    /// Changes the default game mode of the session's server
    ///
    /// Default implementation sends a command packet to the server.
    ///
    /// # Arguments
    /// * `session` - The player making the change
    /// * `game_mode` - The new default game mode
    fn set_default_game_mode(&self, session: &mut GeyserSession, game_mode: GameMode) {
        let command = format!("defaultgamemode {}", game_mode.to_command_string());
        session.send_command(&command);
    }

    /// Changes the difficulty of the Java server
    ///
    /// Default implementation sends a command packet to the server.
    ///
    /// # Arguments
    /// * `session` - The session of the user that requested the change
    /// * `difficulty` - The difficulty to change to
    fn set_difficulty(&self, session: &mut GeyserSession, difficulty: Difficulty) {
        let command = format!("difficulty {}", difficulty.to_command_string());
        session.send_command(&command);
    }

    /// Returns a list of biome identifiers available on the server
    ///
    /// # Arguments
    /// * `with_tags` - Whether to include biome tags
    ///
    /// # Returns
    /// List of biome identifiers, or None if not available
    /// Default returns None - platform-specific implementations provide biome data.
    fn get_biome_identifiers(&self, _with_tags: bool) -> Option<Vec<String>> {
        None
    }

    /// Retrieves decorated pot sherds from the server
    ///
    /// Used to ensure the data is not erased on animation sent through BlockEntityDataPacket.
    ///
    /// # Arguments
    /// * `session` - The session
    /// * `pos` - The position of the decorated pot
    /// * `apply` - Callback to apply the sherd data
    fn get_decorated_pot_data(
        &self,
        _session: &GeyserSession,
        _pos: (i32, i32, i32),
        _apply: Box<dyn FnOnce(Vec<String>) + Send>,
    ) {
        // Default: no-op
    }
}

/// Helper methods for WorldManager
pub trait WorldManagerExt: WorldManager {
    /// Gets the BlockState at the specified location
    ///
    /// # Arguments
    /// * `session` - The session
    /// * `x` - The x coordinate
    /// * `y` - The y coordinate
    /// * `z` - The z coordinate
    ///
    /// # Returns
    /// The BlockState at the specified location
    fn block_at(&self, session: &GeyserSession, x: i32, y: i32, z: i32) -> BlockState {
        BlockState::from_java_id(self.get_block_at(session, x, y, z))
    }
}

impl<T: WorldManager + ?Sized> WorldManagerExt for T {}

/// Game mode enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    Survival,
    Creative,
    Adventure,
    Spectator,
}

impl GameMode {
    fn to_command_string(&self) -> &'static str {
        match self {
            GameMode::Survival => "survival",
            GameMode::Creative => "creative",
            GameMode::Adventure => "adventure",
            GameMode::Spectator => "spectator",
        }
    }
}

/// Difficulty enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difficulty {
    Peaceful,
    Easy,
    Normal,
    Hard,
}

impl Difficulty {
    fn to_command_string(&self) -> &'static str {
        match self {
            Difficulty::Peaceful => "peaceful",
            Difficulty::Easy => "easy",
            Difficulty::Normal => "normal",
            Difficulty::Hard => "hard",
        }
    }
}
