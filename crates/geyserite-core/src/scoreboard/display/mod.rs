//! Scoreboard display types
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/scoreboard/display

pub mod score;
pub mod slot;

pub use score::{BelownameDisplayScore, DisplayScore, NumberFormat, ScoreReference, UpdateType};
pub use slot::{BelownameDisplaySlot, DisplaySlotBase, DisplaySlotTrait, ScoreboardPosition};
