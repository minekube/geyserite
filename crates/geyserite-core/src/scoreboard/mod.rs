//! Scoreboard system
//!
//! Ported from: org/geysermc/geyser/scoreboard/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/scoreboard

pub mod display;
pub mod objective;
pub mod score_reference;
pub mod scoreboard;
pub mod scoreboard_updater;
pub mod team;
pub mod update_type;

pub use display::score::{BelownameDisplayScore, DisplayScore, DisplayScoreBase};
pub use display::slot::{BelownameDisplaySlot, DisplaySlot, PlayerlistDisplaySlot, SidebarDisplaySlot};
pub use objective::{Objective, ScoreType};
pub use score_reference::ScoreReference;
pub use scoreboard::Scoreboard;
pub use scoreboard_updater::{ScoreboardSession, ScoreboardUpdater, SECOND_SCORE_PACKETS_PER_SECOND_THRESHOLD};
pub use team::{NameTagVisibility, Team, TeamColor};
pub use update_type::UpdateType;
