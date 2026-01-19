//! Extensions command - lists loaded extensions
//!
//! Ported from: org/geysermc/geyser/command/defaults/ExtensionsCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/ExtensionsCommand.java

use std::sync::Arc;

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;
use crate::extension::manager::ExtensionManager;
use crate::extension::GeyserExtensionManager;
use crate::text::{GeyserLocale, GREEN, RESET};

/// Extensions command - displays a list of loaded Geyser extensions
pub struct ExtensionsCommand {
    extension_manager: Arc<parking_lot::RwLock<GeyserExtensionManager>>,
}

impl ExtensionsCommand {
    pub fn new(extension_manager: Arc<parking_lot::RwLock<GeyserExtensionManager>>) -> Self {
        Self { extension_manager }
    }

    fn format_authors(authors: &[String]) -> String {
        if authors.is_empty() {
            String::new()
        } else {
            format!(" by: {}", authors.join(", "))
        }
    }
}

impl GeyserCommand for ExtensionsCommand {
    fn name(&self) -> &str {
        "extensions"
    }

    fn description(&self) -> &str {
        "geyser.commands.extensions.desc"
    }

    fn permission(&self) -> &str {
        "geyser.command.extensions"
    }

    fn permission_default(&self) -> Option<TriState> {
        Some(TriState::True)
    }

    fn execute(&self, source: &dyn GeyserCommandSource, _args: &[&str]) {
        let locale = source.locale();

        let manager = self.extension_manager.read();

        // Pagination not yet implemented - matches Java upstream
        // See: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/ExtensionsCommand.java
        // Java also has: // TODO: Pagination
        let page = 1;
        let max_page = 1;

        let header = GeyserLocale::get_player_locale_string(
            "geyser.commands.extensions.header",
            &locale,
            &[&page.to_string(), &max_page.to_string()],
        );
        source.send_message(&header);

        // Get extensions and collect info
        let extensions = manager.extensions();
        let mut extension_info: Vec<_> = extensions
            .iter()
            .map(|desc| {
                (
                    desc.name().to_string(),
                    desc.version().to_string(),
                    desc.authors().to_vec(),
                )
            })
            .collect();

        // Sort by name
        extension_info.sort_by(|a, b| a.0.cmp(&b.0));

        for info in extension_info {
            let (name, version, authors) = info;
            // All loaded extensions are enabled
            let extension_name = format!("{}{}", GREEN, name);
            let authors_str = Self::format_authors(&authors);

            source.send_message(&format!(
                "- {}{} v{}{}",
                extension_name, RESET, version, authors_str
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_authors_empty() {
        assert_eq!(ExtensionsCommand::format_authors(&[]), "");
    }

    #[test]
    fn test_format_authors_single() {
        assert_eq!(
            ExtensionsCommand::format_authors(&["Author1".to_string()]),
            " by: Author1"
        );
    }

    #[test]
    fn test_format_authors_multiple() {
        assert_eq!(
            ExtensionsCommand::format_authors(&["Author1".to_string(), "Author2".to_string()]),
            " by: Author1, Author2"
        );
    }
}
