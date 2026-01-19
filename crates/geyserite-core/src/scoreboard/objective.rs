//! Scoreboard objective implementation
//!
//! Ported from: org/geysermc/geyser/scoreboard/Objective.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/Objective.java

use std::collections::HashMap;

use super::ScoreReference;
use geyserite_protocol_java::packets::clientbound::NumberFormat;

/// Score type enum
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/scoreboard/ScoreType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreType {
    Integer,
    Hearts,
}

/// Scoreboard objective
///
/// Ported from: org/geysermc/geyser/scoreboard/Objective.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/Objective.java
#[derive(Debug, Clone)]
pub struct Objective {
    /// The objective name (internal ID)
    objective_name: String,
    /// Scores registered to this objective
    scores: HashMap<String, ScoreReference>,
    /// Display name (shown to players)
    display_name: String,
    /// Number format for scores
    number_format: Option<NumberFormat>,
    /// Score type
    score_type: Option<ScoreType>,
    /// Active display slot indices
    active_slots: Vec<usize>,
}

impl Objective {
    /// Create a new objective
    pub fn new(objective_name: impl Into<String>) -> Self {
        Self {
            objective_name: objective_name.into(),
            scores: HashMap::new(),
            display_name: String::new(),
            number_format: None,
            score_type: None,
            active_slots: Vec::new(),
        }
    }

    /// Get the objective name
    pub fn objective_name(&self) -> &str {
        &self.objective_name
    }

    /// Get the display name
    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    /// Get the number format
    pub fn number_format(&self) -> Option<&NumberFormat> {
        self.number_format.as_ref()
    }

    /// Get the score type
    pub fn score_type(&self) -> Option<ScoreType> {
        self.score_type
    }

    /// Get all scores
    pub fn scores(&self) -> &HashMap<String, ScoreReference> {
        &self.scores
    }

    /// Register a new score
    pub fn register_score(
        &mut self,
        id: impl Into<String>,
        score: i32,
    ) {
        let id = id.into();
        if self.scores.contains_key(&id) {
            return;
        }
        let reference = ScoreReference::new(id.clone(), score, None, None);
        self.scores.insert(id, reference);
    }

    /// Set a score value
    pub fn set_score(
        &mut self,
        id: &str,
        score: i32,
    ) {
        if let Some(stored) = self.scores.get_mut(id) {
            stored.update_properties(score, None, None);
        } else {
            self.register_score(id, score);
        }
    }

    /// Remove a score
    pub fn remove_score(&mut self, id: &str) {
        self.scores.remove(id);
    }

    /// Update objective properties
    pub fn update_properties(
        &mut self,
        display_name: impl Into<String>,
        score_type: ScoreType,
        format: Option<NumberFormat>,
    ) {
        let new_display_name = display_name.into();
        let _changed = self.display_name != new_display_name || self.score_type != Some(score_type);

        self.display_name = new_display_name;
        self.score_type = Some(score_type);
        self.number_format = format;
    }

    /// Check if objective has any display slot
    pub fn has_display_slot(&self) -> bool {
        !self.active_slots.is_empty()
    }

    /// Add a display slot
    pub fn add_display_slot(&mut self, slot_index: usize) {
        if !self.active_slots.contains(&slot_index) {
            self.active_slots.push(slot_index);
        }
    }

    /// Remove a display slot
    pub fn remove_display_slot(&mut self, slot_index: usize) {
        self.active_slots.retain(|&s| s != slot_index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_objective() {
        let mut obj = Objective::new("kills");
        obj.update_properties("Kills", ScoreType::Integer, None);

        assert_eq!(obj.objective_name(), "kills");
        assert_eq!(obj.display_name(), "Kills");
        assert_eq!(obj.score_type(), Some(ScoreType::Integer));
    }

    #[test]
    fn test_scores() {
        let mut obj = Objective::new("test");
        obj.register_score("player1", 10);
        obj.register_score("player2", 20);

        assert_eq!(obj.scores().len(), 2);
        assert!(obj.scores().contains_key("player1"));

        obj.set_score("player1", 15);
        assert_eq!(obj.scores().get("player1").unwrap().score(), 15);

        obj.remove_score("player1");
        assert!(!obj.scores().contains_key("player1"));
    }
}
