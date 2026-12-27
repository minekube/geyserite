//! Commands of extensions, for the [`GeyserDefineCommandsEvent`](crate::event::GeyserDefineCommandsEvent).
//!
//! Ported from: org/geysermc/geyser/extension/command/GeyserExtensionCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/extension/command/GeyserExtensionCommand.java

use geyserite_api::TriState;

use super::Extension;
use crate::command::{Argument, ArgumentKind, Arguments, CommandContext, GeyserCommand};

/// A command below the root command of the extension. Whatever is typed after it is its argument.
///
/// # Panics
/// If the extension has no root command.
pub fn extension_command(
    extension: &dyn Extension,
    name: &str,
    description: &str,
    permission: &str,
    permission_default: Option<TriState>,
    execute: impl Fn(&CommandContext) + Send + Sync + 'static,
) -> GeyserCommand {
    let root = extension.root_command();
    assert!(
        !root.trim().is_empty(),
        "The root command of extension {} may not be blank",
        extension.description().name()
    );
    let mut command = GeyserCommand::new(name, description, permission, permission_default, execute)
        .arguments(Arguments::One(Argument { name: "args", required: false, kind: ArgumentKind::Text }));
    command.root = root.to_owned();
    command.extension = Some(extension.description().id().to_owned());
    command
}
