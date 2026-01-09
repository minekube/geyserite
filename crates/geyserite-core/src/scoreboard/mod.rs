//! Scoreboard system
//!
//! Ported from: org/geysermc/geyser/scoreboard/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/scoreboard

pub mod display;
pub mod team;

pub use display::score::{
    BelownameDisplayScore, DisplayScore, NumberFormat, ScoreReference, UpdateType,
};
pub use display::slot::{BelownameDisplaySlot, DisplaySlotBase, DisplaySlotTrait, ScoreboardPosition};
pub use team::{NameTagVisibility, Team, TeamColor};
