//! Session management
//!
//! Ported from: org/geysermc/geyser/session/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session

pub mod cache;
mod manager;
mod session;

pub use manager::SessionManager;
pub use session::{GeyserSession, InventoryHolderRef};
