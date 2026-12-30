//! Geyserite Core - Main implementation of the Bedrock-to-Java protocol translator
//!
//! Ported from: org/geysermc/geyser/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser

// The test extension is an example, which knows this crate by its name
#[cfg(test)]
extern crate self as geyserite_core;

mod api;
pub mod auth;
pub mod bootstrap;
pub mod command;
pub mod config;
pub mod constants;
pub mod downstream_lifecycle_diagnostic;
pub mod dump;
pub mod entity;
pub mod erosion;
pub mod event;
pub mod extension;
pub mod extras;
pub mod geyser;
pub mod geyser_impl;
pub mod geyser_logger;
pub mod impl_types;
pub mod input;
pub mod inventory;
pub mod item;
pub mod level;
pub mod memory;
#[cfg(test)]
mod memory_tests;
pub mod network;
#[cfg(test)]
mod oracle;
pub mod origin;
pub mod pack;
mod panic_output;
pub mod permissions;
pub mod ping;
pub(crate) mod privacy;
pub mod registry;
pub mod resources;
pub mod scoreboard;
pub mod session;
pub mod skin;
pub mod statistics;
pub mod tables;
pub(crate) mod telemetry;
#[cfg(test)]
mod test_allocator;
#[cfg(test)]
mod test_time;
pub mod text;
pub mod translator;
pub mod util;

pub use bootstrap::GeyserBootstrap;
pub use constants::*;
pub use downstream_lifecycle_diagnostic::{
    configure_downstream_lifecycle_diagnostic, validate_downstream_lifecycle_diagnostic_filename,
};
pub use geyser::Geyser;
pub use geyser_impl::GeyserImpl;
pub use geyser_logger::GeyserLogger;
pub use permissions::Permissions;
