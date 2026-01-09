//! Extension system for Geyserite
//!
//! Ported from: org/geysermc/geyser/api/extension/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/extension

pub mod description;
pub mod event_bus;
pub mod loader;
pub mod logger;
pub mod manager;
pub mod traits;

pub use description::ExtensionDescription;
pub use event_bus::ExtensionEventBus;
pub use loader::ExtensionLoader;
pub use logger::ExtensionLogger;
pub use manager::ExtensionManager;
pub use traits::Extension;
