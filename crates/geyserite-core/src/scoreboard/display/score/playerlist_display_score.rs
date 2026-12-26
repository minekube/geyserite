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
    /// The score that was sent last. The rest of the packet is always the same.
    sent: Option<i32>,
}

impl PlayerlistDisplayScore {
    pub fn new(id: i64, player_id: u64, reference: Arc<ScoreReference>) -> Self {
        Self { id, player_id, reference, sent: None }
    }

    pub fn should_update(&self) -> bool {
        self.sent != Some(self.reference.score())
    }

    pub fn update(&mut self) {
        self.sent = Some(self.reference.score());
    }

    pub fn reference_removed(&self) -> bool {
        self.reference.is_removed()
    }

    pub fn is_sent(&self) -> bool {
        self.sent.is_some()
    }

    /// What adds the score as it was sent last
    pub fn addition(&self, objective_id: &str) -> Option<ScoreInfo> {
        let player = self.player_id as i64;
        Some(ScoreInfo::for_entity(self.id, objective_id.to_string(), self.sent?, ScorerType::Player, player))
    }

    /// What removes the score, if it was sent
    pub fn removal(&self, objective_id: &str) -> Option<ScoreInfo> {
        self.is_sent().then(|| ScoreInfo::for_removal(self.id, objective_id.to_string(), 0))
    }
}
