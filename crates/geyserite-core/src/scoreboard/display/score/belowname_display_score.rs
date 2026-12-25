//! Ported from: org/geysermc/geyser/scoreboard/display/score/BelownameDisplayScore.java
//! Ported from: org/geysermc/geyser/scoreboard/display/score/DisplayScore.java

use std::sync::Arc;

use crate::entity::PlayerEntity;
use crate::scoreboard::ScoreReference;

/// The score below the name of a player
pub struct BelownameDisplayScore {
    pub player: Arc<PlayerEntity>,
    pub reference: Arc<ScoreReference>,
    /// The state of the reference that the player shows, if any
    last_update: Option<i64>,
}

impl BelownameDisplayScore {
    pub fn new(player: Arc<PlayerEntity>, reference: Arc<ScoreReference>) -> Self {
        Self { player, reference, last_update: None }
    }

    pub fn should_update(&self) -> bool {
        self.last_update != Some(self.reference.last_update())
    }

    pub fn mark_updated(&mut self) {
        self.last_update = Some(self.reference.last_update());
    }
}
