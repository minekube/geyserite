//! Advancements command
//!
//! Ported from: org/geysermc/geyser/command/defaults/AdvancementsCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/AdvancementsCommand.java

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;

/// Advancements command - opens the advancements menu
pub struct AdvancementsCommand;

impl AdvancementsCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Default for AdvancementsCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl GeyserCommand for AdvancementsCommand {
    fn name(&self) -> &str {
        "advancements"
    }

    fn description(&self) -> &str {
        "geyser.commands.advancements.desc"
    }

    fn permission(&self) -> &str {
        "geyser.command.advancements"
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

    fn execute(&self, source: &dyn GeyserCommandSource, _: &[&str]) {
        if let Some(session) = source.connection() {
            // Open the advancements form
            session.advancements_cache().show_form(&session);
        }
    }
}
