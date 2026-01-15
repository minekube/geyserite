//! Player list display score
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/score/PlayerlistDisplayScore.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/score/PlayerlistDisplayScore.java

/// Display score for player list slot
pub struct PlayerlistDisplayScore {
    score: i32,
    owner: String,
}

impl PlayerlistDisplayScore {
    pub fn new(owner: impl Into<String>, score: i32) -> Self {
        Self {
            owner: owner.into(),
            score,
        }
    }

    pub fn update(&mut self, new_score: i32) {
        self.score = new_score;
        // TODO: Send score update packet to client
    }

    pub fn remove(&self) {
        // TODO: Remove score from player list display
    }

    pub fn get_score(&self) -> i32 {
        self.score
    }

    pub fn get_owner(&self) -> &str {
        &self.owner
    }
}
