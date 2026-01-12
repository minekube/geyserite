//! Scoreboard system
//!
//! Ported from: org/geysermc/geyser/scoreboard/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/scoreboard

pub mod display;
pub mod objective;
pub mod scoreboard;
pub mod scoreboard_updater;
pub mod team;

pub use display::score::{
    BelownameDisplayScore, DisplayScore, NumberFormat, ScoreReference, UpdateType,
};
pub use display::slot::{BelownameDisplaySlot, DisplaySlotBase, DisplaySlotTrait, ScoreboardPosition};
pub use objective::{Objective, ScoreType};
pub use scoreboard::Scoreboard;
pub use scoreboard_updater::{ScoreboardSession, ScoreboardUpdater, SECOND_SCORE_PACKETS_PER_SECOND_THRESHOLD};
pub use team::{NameTagVisibility, Team, TeamColor};
