//! Java-specific events
//!
//! Ported from: org/geysermc/geyser/api/event/java/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/event/java

pub mod server_code_of_conduct_event;
pub mod server_transfer_event;

pub use server_code_of_conduct_event::*;
pub use server_transfer_event::*;
