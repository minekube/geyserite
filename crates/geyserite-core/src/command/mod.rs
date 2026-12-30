//! The commands of Geyser itself, such as `/geyser help`.

mod defaults;
mod geyser_command;
mod permission;
mod registry;
mod source;

pub use defaults::connection_test_motd;
pub(crate) use defaults::{show_statistics, tell_about_newer_version, toggle_tooltips};
pub use geyser_command::{Argument, ArgumentKind, Arguments, CommandContext, GeyserCommand, DEFAULT_ROOT_COMMAND};
pub use registry::CommandRegistry;
pub use source::{console, GeyserCommandSource};
