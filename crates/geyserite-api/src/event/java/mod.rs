//! Java-specific events
//!
//! Ported from: org/geysermc/geyser/api/event/java/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/event/java

pub mod server_attach_parrots_event;
pub mod server_code_of_conduct_event;
pub mod server_define_commands_event;
pub mod server_spawn_entity_event;
pub mod server_transfer_event;
pub mod server_update_entity_passengers_event;

pub use server_attach_parrots_event::*;
pub use server_code_of_conduct_event::*;
pub use server_define_commands_event::*;
pub use server_spawn_entity_event::*;
pub use server_transfer_event::*;
pub use server_update_entity_passengers_event::*;
