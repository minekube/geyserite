//! Command source types
//!
//! Ported from: org/geysermc/geyser/command/GeyserCommandSource.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/GeyserCommandSource.java
//!
//! Defines the interface for command sources (players, console, etc.)

use std::sync::Arc;
use uuid::Uuid;

use crate::session::GeyserSession;
use crate::text::GeyserLocale;

/// Base trait for any command source
pub trait CommandSource: Send + Sync {
    /// Get the name of this command source
    fn name(&self) -> String;

    /// Send a message to this source
    fn send_message(&self, message: &str);

    /// Check if this source has a permission
    fn has_permission(&self, permission: &str) -> bool;

    /// Check if this is a console source
    fn is_console(&self) -> bool {
        self.player_uuid().is_none()
    }

    /// Get the player UUID if this is a player source
    fn player_uuid(&self) -> Option<Uuid> {
        None
    }

    /// Get the player's locale
    fn locale(&self) -> String {
        GeyserLocale::get_default_locale()
    }
}

/// Extended command source for Geyser with additional utilities
pub trait GeyserCommandSource: CommandSource {
    /// Get the GeyserSession if this is a player source
    fn connection(&self) -> Option<Arc<GeyserSession>>;

    /// Send a localized message
    fn send_locale_string(&self, key: &str) {
        let message = GeyserLocale::get_player_locale_string(key, &self.locale(), &[]);
        self.send_message(&message);
    }

    /// Send a localized message with arguments
    fn send_locale_string_args(&self, key: &str, args: &[&str]) {
        let message = GeyserLocale::get_player_locale_string(key, &self.locale(), args);
        self.send_message(&message);
    }
}

/// Console command source (for standalone or server console)
pub struct ConsoleCommandSource;

impl CommandSource for ConsoleCommandSource {
    fn name(&self) -> String {
        "CONSOLE".to_string()
    }

    fn send_message(&self, message: &str) {
        tracing::info!("[Console] {}", message);
    }

    fn has_permission(&self, _: &str) -> bool {
        // Intentionally always true: the console source has every permission, matching
        // every command-source implementation across Minecraft server software (and
        // Java Geyser's own architecture, which delegates permission checks to the
        // Cloud command framework's PermissionChecker rather than a simple per-source
        // boolean method - our simplified CommandSource trait is an intentional
        // architecture simplification, not a structural 1:1 port of that abstraction).
        true
    }

    fn is_console(&self) -> bool {
        true
    }
}

impl GeyserCommandSource for ConsoleCommandSource {
    fn connection(&self) -> Option<Arc<GeyserSession>> {
        None
    }
}

/// Player command source (for Bedrock players)
pub struct PlayerCommandSource {
    session: Arc<GeyserSession>,
}

impl PlayerCommandSource {
    pub fn new(session: Arc<GeyserSession>) -> Self {
        Self { session }
    }
}

impl CommandSource for PlayerCommandSource {
    fn name(&self) -> String {
        self.session.player_name()
    }

    fn send_message(&self, message: &str) {
        self.session.send_message(message);
    }

    fn has_permission(&self, permission: &str) -> bool {
        // Allow Geyser commands for Bedrock players
        // Full permission system would use session.hasPermission() with backend check
        permission.is_empty() || permission.starts_with("geyser.command")
    }

    fn is_console(&self) -> bool {
        false
    }

    fn player_uuid(&self) -> Option<Uuid> {
        Some(self.session.player_uuid())
    }

    fn locale(&self) -> String {
        self.session.locale().to_string()
    }
}

impl GeyserCommandSource for PlayerCommandSource {
    fn connection(&self) -> Option<Arc<GeyserSession>> {
        Some(Arc::clone(&self.session))
    }
}
