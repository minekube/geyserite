//! Display slot types
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/slot/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/slot

pub mod belowname_display_slot;
pub mod display_slot;
pub mod playerlist_display_slot;
pub mod sidebar_display_slot;

pub use belowname_display_slot::BelownameDisplaySlot;
pub use display_slot::{DisplaySlot, ScoreboardPosition};
pub use playerlist_display_slot::PlayerlistDisplaySlot;
pub use sidebar_display_slot::SidebarDisplaySlot;
