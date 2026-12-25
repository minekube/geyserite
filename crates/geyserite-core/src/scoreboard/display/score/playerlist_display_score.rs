//! Ported from: org/geysermc/geyser/scoreboard/display/score/PlayerlistDisplayScore.java
//! Ported from: org/geysermc/geyser/scoreboard/display/score/DisplayScore.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{ScoreInfo, ScorerType};

use crate::scoreboard::ScoreReference;

/// The score of a player in the player list. Bedrock shows it next to the player's own name.
pub struct PlayerlistDisplayScore {
    id: i64,
    player_id: u64,
    reference: Arc<ScoreReference>,
    /// What was sent last
    sent: Option<ScoreInfo>,
}

impl PlayerlistDisplayScore {
    pub fn new(id: i64, player_id: u64, reference: Arc<ScoreReference>) -> Self {
        Self { id, player_id, reference, sent: None }
    }

    pub fn should_update(&self) -> bool {
        self.sent.as_ref().is_none_or(|sent| sent.score != self.reference.score())
    }

    pub fn update(&mut self, objective_id: &str) {
        self.sent = Some(ScoreInfo::for_entity(
            self.id,
            objective_id.to_string(),
            self.reference.score(),
            ScorerType::Player,
            self.player_id as i64,
        ));
    }

    pub fn reference_removed(&self) -> bool {
        self.reference.is_removed()
    }

    pub fn sent(&self) -> Option<&ScoreInfo> {
        self.sent.as_ref()
    }
}
