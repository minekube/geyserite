//! Scoreboards, teams and the names above entities that depend on them.

pub mod display;
mod name;
mod objective;
mod score_reference;
#[allow(clippy::module_inception)]
mod scoreboard;
mod scoreboard_updater;
mod team;
mod update_type;

pub use name::Name;
pub use objective::Objective;
pub use score_reference::ScoreReference;
pub use scoreboard::Scoreboard;
pub(crate) use scoreboard::Ids;
pub use scoreboard_updater::{ScoreboardSession, ScoreboardUpdater};
pub use team::Team;
pub use update_type::UpdateType;

/// Something that hasn't changed since it was created.
const LAST_UPDATE_DEFAULT: i64 = -1;
const LAST_UPDATE_REMOVE: i64 = -2;

#[cfg(test)]
mod tests;
