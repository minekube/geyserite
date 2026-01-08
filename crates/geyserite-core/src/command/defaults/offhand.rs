//! Offhand command
//!
//! Ported from: org/geysermc/geyser/command/defaults/OffhandCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/OffhandCommand.java

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;

/// Offhand command - swaps item between main hand and offhand
pub struct OffhandCommand;

impl OffhandCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Default for OffhandCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl GeyserCommand for OffhandCommand {
    fn name(&self) -> &str {
        "offhand"
    }

    fn description(&self) -> &str {
        "geyser.commands.offhand.desc"
    }

    fn permission(&self) -> &str {
        "geyser.command.offhand"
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
            session.request_offhand_swap();
        }
    }
}
