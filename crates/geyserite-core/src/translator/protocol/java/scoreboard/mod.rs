//! Java scoreboard translators
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/scoreboard/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/scoreboard
//!
//! These translators handle scoreboard-related packets:
//! - Objectives (create/update/remove)
//! - Display slots (sidebar, player list, below name)
//! - Scores (set/reset)
//! - Teams (create/update/remove members)

pub mod reset_score;
pub mod set_display_objective;
pub mod set_objective;
pub mod set_player_team;
pub mod set_score;

pub use reset_score::{ClientboundResetScorePacket, JavaResetScoreTranslator};
pub use set_display_objective::{ClientboundSetDisplayObjectivePacket, JavaSetDisplayObjectiveTranslator};
pub use set_objective::{ClientboundSetObjectivePacket, JavaSetObjectiveTranslator, ObjectiveAction};
pub use set_player_team::{
    ClientboundSetPlayerTeamPacket, CollisionRule, JavaSetPlayerTeamTranslator,
    NameTagVisibility, TeamAction, TeamColor,
};
pub use set_score::{ClientboundSetScorePacket, JavaSetScoreTranslator};
