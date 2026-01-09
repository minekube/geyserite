//! Scoreboard display slot types
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/slot/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/slot

use super::score::{BelownameDisplayScore, ScoreReference, UpdateType};
use parking_lot::RwLock;
use std::collections::HashMap;

/// Scoreboard position enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScoreboardPosition {
    /// Player list (tab)
    List,
    /// Sidebar
    Sidebar,
    /// Below player name
    BelowName,
    /// Team-specific sidebar slots (0-15)
    TeamSidebar(u8),
}

impl ScoreboardPosition {
    /// Get all standard positions
    pub fn all_standard() -> [Self; 3] {
        [Self::List, Self::Sidebar, Self::BelowName]
    }
}

/// Display slot trait
pub trait DisplaySlotTrait: Send + Sync {
    /// Get the position
    fn position(&self) -> ScoreboardPosition;

    /// Get update type
    fn update_type(&self) -> UpdateType;

    /// Set update type
    fn set_update_type(&mut self, update_type: UpdateType);

    /// Add a score
    fn add_score(&mut self, reference: ScoreReference);

    /// Remove the slot
    fn remove(&mut self);
}

/// Base display slot data
#[derive(Debug)]
pub struct DisplaySlotBase {
    /// Position
    pub position: ScoreboardPosition,
    /// Update type
    pub update_type: UpdateType,
    /// Objective name
    pub objective_name: String,
    /// Display name
    pub display_name: String,
}

impl DisplaySlotBase {
    /// Create a new display slot base
    pub fn new(position: ScoreboardPosition, objective_name: impl Into<String>) -> Self {
        Self {
            position,
            update_type: UpdateType::Add,
            objective_name: objective_name.into(),
            display_name: String::new(),
        }
    }

    /// Set display name
    pub fn with_display_name(mut self, name: impl Into<String>) -> Self {
        self.display_name = name.into();
        self
    }
}

/// Belowname display slot
///
/// Ported from: org/geysermc/geyser/scoreboard/display/slot/BelownameDisplaySlot.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/slot/BelownameDisplaySlot.java
///
/// Shows scores below player names in-world.
#[derive(Debug)]
pub struct BelownameDisplaySlot {
    /// Base slot data
    pub base: DisplaySlotBase,
    /// Display scores by player Geyser ID
    display_scores: RwLock<HashMap<i64, BelownameDisplayScore>>,
    /// Next score ID
    next_score_id: std::sync::atomic::AtomicI64,
}

impl BelownameDisplaySlot {
    /// Create a new belowname display slot
    pub fn new(objective_name: impl Into<String>) -> Self {
        Self {
            base: DisplaySlotBase::new(ScoreboardPosition::BelowName, objective_name),
            display_scores: RwLock::new(HashMap::new()),
            next_score_id: std::sync::atomic::AtomicI64::new(0),
        }
    }

    /// Get next score ID
    fn next_id(&self) -> i64 {
        self.next_score_id
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    /// Add display score for a player
    pub fn add_display_score(&self, player_geyser_id: i64, reference: ScoreReference) -> i64 {
        let score_id = self.next_id();
        let score = BelownameDisplayScore::new(score_id, reference, player_geyser_id);
        self.display_scores.write().insert(player_geyser_id, score);
        score_id
    }

    /// Remove display score for a player
    pub fn remove_display_score(&self, player_geyser_id: i64) {
        self.display_scores.write().remove(&player_geyser_id);
    }

    /// Get display score for a player
    pub fn get_display_score(&self, player_geyser_id: i64) -> Option<i64> {
        self.display_scores
            .read()
            .get(&player_geyser_id)
            .map(|s| s.base.score_id)
    }

    /// Iterate over scores that need updating
    pub fn for_each_update<F>(&self, mut f: F)
    where
        F: FnMut(&BelownameDisplayScore),
    {
        for score in self.display_scores.read().values() {
            if score.should_update() {
                f(score);
            }
        }
    }

    /// Clear all scores
    pub fn clear(&self) {
        self.display_scores.write().clear();
    }
}

impl DisplaySlotTrait for BelownameDisplaySlot {
    fn position(&self) -> ScoreboardPosition {
        self.base.position
    }

    fn update_type(&self) -> UpdateType {
        self.base.update_type
    }

    fn set_update_type(&mut self, update_type: UpdateType) {
        self.base.update_type = update_type;
    }

    fn add_score(&mut self, reference: ScoreReference) {
        // For belowname, we need the player entity ID which we don't have here
        // This is typically called through add_display_score instead
        let _ = reference;
    }

    fn remove(&mut self) {
        self.base.update_type = UpdateType::Remove;
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scoreboard_position() {
        assert_eq!(ScoreboardPosition::all_standard().len(), 3);
    }

    #[test]
    fn test_belowname_slot() {
        let slot = BelownameDisplaySlot::new("health");
        
        let reference = ScoreReference::new("player1", 20);
        let score_id = slot.add_display_score(100, reference);
        
        assert!(slot.get_display_score(100).is_some());
        assert_eq!(slot.get_display_score(100), Some(score_id));
        
        slot.remove_display_score(100);
        assert!(slot.get_display_score(100).is_none());
    }

    #[test]
    fn test_display_slot_base() {
        let base = DisplaySlotBase::new(ScoreboardPosition::Sidebar, "objective")
            .with_display_name("Test Objective");
        
        assert_eq!(base.position, ScoreboardPosition::Sidebar);
        assert_eq!(base.objective_name, "objective");
        assert_eq!(base.display_name, "Test Objective");
    }
}
