//! Lifecycle events
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle

pub mod load_resource_packs;
pub mod reload;
pub mod shutdown;

#[allow(deprecated)]
pub use load_resource_packs::GeyserLoadResourcePacksEvent;
pub use reload::{GeyserPostReloadEvent, GeyserPreReloadEvent};
pub use shutdown::GeyserShutdownEvent;
