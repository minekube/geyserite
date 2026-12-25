//! Gamerule command
//!
//! Ported from: org/geysermc/geyser/command/defaults/GameruleCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/GameruleCommand.java

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;

/// Gamerule command - opens the gamerule settings menu
pub struct GameruleCommand;

impl GameruleCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Default for GameruleCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl GeyserCommand for GameruleCommand {
    fn name(&self) -> &str {
        "gamerule"
    }

    fn description(&self) -> &str {
        "geyser.commands.gamerule.desc"
    }

    fn permission(&self) -> &str {
        "geyser.command.gamerule"
    }

    fn permission_default(&self) -> Option<TriState> {
        Some(TriState::NotSet)
    }

    fn is_player_only(&self) -> bool {
        true
    }

    fn is_bedrock_only(&self) -> bool {
        true
    }

    fn execute(&self, source: &dyn GeyserCommandSource, _: &[&str]) {
        if let Some(session) = source.connection() {
            session.game_rule_handler().request_gamerules(&session);
        }
    }
}
