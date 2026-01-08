//! Advanced tooltips command
//!
//! Ported from: org/geysermc/geyser/command/defaults/AdvancedTooltipsCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/AdvancedTooltipsCommand.java

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;
use crate::text::GeyserLocale;

/// Advanced tooltips command - toggles advanced item tooltips
pub struct AdvancedTooltipsCommand;

impl AdvancedTooltipsCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Default for AdvancedTooltipsCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl GeyserCommand for AdvancedTooltipsCommand {
    fn name(&self) -> &str {
        "tooltips"
    }

    fn description(&self) -> &str {
        "geyser.commands.advancedtooltips.desc"
    }

    fn permission(&self) -> &str {
        "geyser.command.tooltips"
    }

    fn permission_default(&self) -> Option<TriState> {
        Some(TriState::True)
    }

    fn is_player_only(&self) -> bool {
        true
    }

    fn is_bedrock_only(&self) -> bool {
        true
    }

    fn execute(&self, source: &dyn GeyserCommandSource, _args: &[&str]) {
        if let Some(session) = source.connection() {
            // Toggle advanced tooltips
            let new_state = !session.advanced_tooltips();
            session.set_advanced_tooltips(new_state);

            let locale = source.locale();
            let key = if new_state {
                "geyser.commands.advancedtooltips.enabled"
            } else {
                "geyser.commands.advancedtooltips.disabled"
            };
            let message = GeyserLocale::get_player_locale_string(key, &locale, &[]);
            source.send_message(&message);
        }
    }
}
