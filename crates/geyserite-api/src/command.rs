//! Command system traits
//!
//! Ported from: org/geysermc/geyser/api/command/CommandSource.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/command/CommandSource.java

use crate::connection::GeyserConnection;
use uuid::Uuid;

/// Represents an instance capable of sending commands
pub trait CommandSource: Send + Sync {
    /// The name of the command source
    fn name(&self) -> &str;

    /// Sends the given message to the command source
    fn send_message(&self, message: &str);

    /// Sends multiple messages to the command source
    fn send_messages(&self, messages: &[&str]) {
        for message in messages {
            self.send_message(message);
        }
    }

    /// Returns true if this source is the console
    fn is_console(&self) -> bool;

    /// Returns a Java UUID if this source represents a player, otherwise None
    fn player_uuid(&self) -> Option<Uuid>;

    /// Returns a GeyserConnection if this source represents a Bedrock player
    /// that is connected to this Geyser instance, otherwise None
    fn connection(&self) -> Option<&dyn GeyserConnection>;

    /// Returns the locale of the command source
    fn locale(&self) -> &str;

    /// Checks if this command source has the given permission
    ///
    /// # Arguments
    /// * `permission` - The permission node to check
    ///
    /// # Returns
    /// true if this command source has the permission
    fn has_permission(&self, permission: &str) -> bool;
}
