//! Quick Actions command
//!
//! Ported from: org/geysermc/geyser/command/defaults/QuickActionsCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/QuickActionsCommand.java

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;
use crate::text::GeyserLocale;

/// Quick Actions command - opens the quick actions menu for players
///
/// Ported from: org/geysermc/geyser/command/defaults/QuickActionsCommand.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/QuickActionsCommand.java
pub struct QuickActionsCommand;

impl QuickActionsCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Default for QuickActionsCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl GeyserCommand for QuickActionsCommand {
    fn name(&self) -> &str {
        "quickactions"
    }

    fn description(&self) -> &str {
        "geyser.commands.quickactions.desc"
    }

    fn permission(&self) -> &str {
        "geyser.command.quickactions"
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

    fn execute(&self, source: &dyn GeyserCommandSource, _args: &[&str]) {
        if let Some(_session) = source.connection() {
            // TODO: Implement GeyserSession::open_quick_actions()
            // TODO: Implement GeyserSession::has_form_open()
            // session.open_quick_actions();
            // if !session.has_form_open() {
            //     let locale = session.locale();
            //     let message = GeyserLocale::get_player_locale_string(
            //         "geyser.commands.quickactions.fail",
            //         &locale,
            //         &[],
            //     );
            //     source.send_message(&message);
            // }
            source.send_message("Quick Actions menu not yet implemented");
        }
    }
}
