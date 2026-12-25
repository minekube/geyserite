//! Command system traits
//!
//! Ported from: org/geysermc/geyser/api/command/CommandSource.java
//! Ported from: org/geysermc/geyser/api/command/Command.java
//! Ported from: org/geysermc/geyser/api/command/CommandExecutor.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/command/CommandSource.java

use std::sync::Arc;

use uuid::Uuid;

use crate::connection::GeyserConnection;

/// Represents an instance capable of sending commands
pub trait CommandSource: Send + Sync {
    /// The name of the command source
    fn name(&self) -> String;

    /// Sends the given message to the command source
    fn send_message(&self, message: &str);

    /// Returns true if this source is the console
    fn is_console(&self) -> bool;

    /// Returns a Java UUID if this source represents a player, otherwise None
    fn player_uuid(&self) -> Option<Uuid>;

    /// Returns a GeyserConnection if this source represents a Bedrock player
    /// that is connected to this Geyser instance, otherwise None
    fn connection(&self) -> Option<Arc<dyn GeyserConnection>>;

    /// Returns the locale of the command source
    fn locale(&self) -> String;

    /// Checks if this command source has the given permission
    fn has_permission(&self, permission: &str) -> bool;
}
