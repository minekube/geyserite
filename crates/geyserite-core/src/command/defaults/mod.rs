//! The commands that come with Geyser, in the order Java registers them.
//!
//! Ported from: org/geysermc/geyser/command/defaults/HelpCommand.java
//! Ported from: org/geysermc/geyser/command/defaults/ExtensionsCommand.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/command/defaults

mod connection_test;
mod dump;
mod nethernet;
mod player;
mod server;
mod version;

use std::sync::Arc;

use geyserite_api::TriState;

use super::{CommandContext, GeyserCommand, DEFAULT_ROOT_COMMAND};
use crate::extension::{Extension, ExtensionDescription};
use crate::text::{GeyserLocale, GREEN, RESET, WHITE, YELLOW};

pub use connection_test::connection_test_motd;
pub(crate) use player::{show_statistics, toggle_tooltips};
pub(crate) use version::tell_about_newer_version;

/// The help comes first, as the root command shows it too.
pub(super) fn all(extensions: &[Arc<dyn Extension>]) -> Vec<GeyserCommand> {
    let mut commands = vec![
        help("geyser.commands.help.desc", "geyser.command.help"),
        server::list(),
        server::reload(),
        player::offhand(),
        dump::command(),
        version::command(),
        player::settings(),
        player::statistics(),
        player::advancements(),
        player::tooltips(),
        connection_test::command(),
        player::ping(),
        player::options(),
        player::quick_actions(),
        player::gamerules(),
        nethernet::command(),
        server::stop(),
    ];
    if !extensions.is_empty() {
        commands.push(list_extensions(extensions));
    }
    commands
}

/// Lists the commands of the root it is registered at.
pub(super) fn help(description: &str, permission: &str) -> GeyserCommand {
    GeyserCommand::new("help", description, permission, Some(TriState::True), |context| {
        let source = context.source;
        let root = &context.command.root;
        let header = if root == DEFAULT_ROOT_COMMAND {
            "geyser.commands.help.header"
        } else {
            "geyser.commands.extensions.header"
        };
        source.send_locale_string(header, &["1", "1"]);

        let bedrock_player = source.connection().is_some();
        let mut commands: Vec<_> = context
            .registry
            .commands(root)
            .iter()
            .filter(|command| bedrock_player || !command.bedrock_only)
            .filter(|command| context.registry.has_permission(&**source, &command.permission))
            .collect();
        commands.sort_by_key(|command| &command.name);
        for command in commands {
            let description = GeyserLocale::get_player_locale_string(&command.description, &source.locale(), &[]);
            source.send_message(&format!("{YELLOW}/{root} {}{WHITE}: {description}", command.name));
        }
    })
    .alias("?")
}

fn list_extensions(extensions: &[Arc<dyn Extension>]) -> GeyserCommand {
    let mut lines: Vec<(String, String)> = extensions
        .iter()
        .map(|extension| extension.description())
        .map(|description| (description.name().to_owned(), extension_line(description)))
        .collect();
    lines.sort();
    let execute = move |context: &CommandContext| {
        context.source.send_locale_string("geyser.commands.extensions.header", &["1", "1"]);
        for (_, line) in &lines {
            context.source.send_message(line);
        }
    };
    GeyserCommand::new(
        "extensions",
        "geyser.commands.extensions.desc",
        "geyser.command.extensions",
        Some(TriState::True),
        execute,
    )
}

fn extension_line(description: &ExtensionDescription) -> String {
    let mut line = format!("- {GREEN}{}{RESET} v{}", description.name(), description.version());
    if !description.authors().is_empty() {
        line += " by: ";
        line += &description.authors().join(", ");
    }
    line
}
