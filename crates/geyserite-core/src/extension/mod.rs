//! Extensions, which are written in Rust and compiled into the program that starts Geyser. The ones
//! for Java need a JVM and cannot run here.
//!
//! Ported from: org/geysermc/geyser/api/extension/Extension.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/Extension.java

pub mod command;
pub mod description;
mod geyser_extension_manager;
mod load_order;

pub use description::{Dependency, ExtensionDescription, InvalidDescriptionError, LoadOrder};
pub use geyser_extension_manager::GeyserExtensionManager;

use crate::event::GeyserEventBus;

/// Something that extends Geyser. It does its work in handlers of events.
pub trait Extension: Send + Sync {
    fn description(&self) -> &ExtensionDescription;

    /// The command its commands are below.
    fn root_command(&self) -> &str {
        self.description().id()
    }

    /// Subscribes to events. Called once, before the first of them is fired. The handlers belong to
    /// the extension, and leave with it.
    fn enable(&self, events: &GeyserEventBus) -> anyhow::Result<()>;

    /// Called when Geyser stops for good.
    fn disable(&self) {}
}

#[cfg(test)]
mod tests;
