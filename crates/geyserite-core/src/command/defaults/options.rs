//! Command for what the server adds to the pause menu
//!
//! Ported from: org/geysermc/geyser/command/defaults/CustomOptionsCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/CustomOptionsCommand.java

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;
use crate::text::GeyserLocale;

pub struct CustomOptionsCommand;

impl CustomOptionsCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Default for CustomOptionsCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl GeyserCommand for CustomOptionsCommand {
    fn name(&self) -> &str {
        "options"
    }

    fn description(&self) -> &str {
        "geyser.commands.options.desc"
    }

    fn permission(&self) -> &str {
        "geyser.command.options"
    }

    fn permission_default(&self) -> Option<TriState> {
        Some(TriState::True)
    }

    fn is_bedrock_only(&self) -> bool {
        true
    }

    fn is_player_only(&self) -> bool {
        true
    }

    fn execute(&self, source: &dyn GeyserCommandSource, _: &[&str]) {
        if let Some(session) = source.connection() {
            session.open_pause_screen_additions();
            // The server may not have any
            if !session.has_form_open() {
                let locale = session.locale();
                let message = GeyserLocale::get_player_locale_string(
                    "geyser.commands.options.fail",
                    &locale,
                    &[],
                );
                source.send_message(&message);
            }
        }
    }
}
