//! Version command
//!
//! Ported from: org/geysermc/geyser/command/defaults/VersionCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/VersionCommand.java

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;
use crate::text::GeyserLocale;

/// Version command - displays Geyser version information
pub struct VersionCommand;

impl VersionCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Default for VersionCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl GeyserCommand for VersionCommand {
    fn name(&self) -> &str {
        "version"
    }

    fn description(&self) -> &str {
        "geyser.commands.version.desc"
    }

    fn permission(&self) -> &str {
        "geyser.command.version"
    }

    fn permission_default(&self) -> Option<TriState> {
        Some(TriState::True)
    }

    fn execute(&self, source: &dyn GeyserCommandSource, _args: &[&str]) {
        let locale = source.locale();

        // Get version from cargo
        let version = env!("CARGO_PKG_VERSION");

        let message = GeyserLocale::get_player_locale_string(
            "geyser.commands.version.version",
            &locale,
            &[version],
        );
        source.send_message(&message);

        // Additional info
        source.send_message(&format!(
            "\u{00a7}7Geyserite - Rust port of GeyserMC\u{00a7}f"
        ));
    }
}
