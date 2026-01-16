//! Command system for Geyser
//!
//! Ported from: org/geysermc/geyser/command/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/command
//!
//! Provides the command infrastructure for Geyser's internal commands like
//! /geyser help, /geyser ping, /geyser settings, etc.

pub mod api;
pub mod defaults;
pub mod geyser_command;
pub mod registry;
pub mod source;
pub mod standalone;

pub use api::{Command, CommandExecutor, SimpleCommand, TriState};
pub use geyser_command::{GeyserCommand, CommandInfo};
pub use registry::CommandRegistry;
pub use source::{CommandSource, GeyserCommandSource};
pub use standalone::StandaloneCloudCommandManager;
