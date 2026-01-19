//! Extension system for Geyserite
//!
//! Ported from: org/geysermc/geyser/api/extension/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/extension

pub mod command;
pub mod container;
pub mod description;
pub mod event;
pub mod event_bus;
pub mod geyser_extension_loader;
pub mod geyser_extension_manager;
pub mod loader;
pub mod logger;
pub mod manager;
pub mod traits;

pub use container::GeyserExtensionContainer;
pub use description::{Dependency, ExtensionDescription, InvalidDescriptionError, LoadOrder};
pub use event_bus::ExtensionEventBus;
pub use geyser_extension_loader::GeyserExtensionLoader;
pub use geyser_extension_manager::GeyserExtensionManager;
pub use loader::ExtensionLoader;
pub use logger::ExtensionLogger;
pub use manager::ExtensionManager;
pub use traits::Extension;
