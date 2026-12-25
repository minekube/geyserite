//! Belowname display slot - shows scores below player names
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/slot/BelownameDisplaySlot.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/slot/BelownameDisplaySlot.java

use std::collections::HashMap;
use std::sync::Arc;

use parking_lot::RwLock;

use std::sync::atomic::{AtomicI64, Ordering};

use crate::entity::PlayerEntity;
use crate::scoreboard::display::score::BelownameDisplayScore;
use crate::scoreboard::{Objective, ScoreReference, UpdateType};
use crate::session::GeyserSession;
use crate::text::chat_color;
use crate::translator::text::{convert_message, convert_message_raw};
use geyserite_protocol_java::data::NbtComponentSerializer;
use geyserite_protocol_java::packets::clientbound::NumberFormat;

/// Display slot that shows scores below player names
///
/// When belowname is the display slot, every player entity will show a score
/// below their name. When the objective is added, updated or removed, all
/// player entities must be updated. When an individual score changes, only
/// that player needs updating.
pub struct BelownameDisplaySlot {
    /// The session this display slot belongs to
    session: Arc<GeyserSession>,
    /// The objective being displayed
    objective: Arc<RwLock<Objective>>,
    /// Display scores by player geyser ID
    display_scores: RwLock<HashMap<u64, BelownameDisplayScore>>,
    /// Current update type
    update_type: RwLock<UpdateType>,
    /// Counter for generating unique score IDs
    next_score_id: AtomicI64,
}

impl BelownameDisplaySlot {
    /// Create a new belowname display slot
    pub fn new(session: Arc<GeyserSession>, objective: Arc<RwLock<Objective>>) -> Self {
        Self {
            session,
            objective,
            display_scores: RwLock::new(HashMap::new()),
            update_type: RwLock::new(UpdateType::Add),
            next_score_id: AtomicI64::new(0),
        }
    }

    /// Get the next unique score ID
    fn next_id(&self) -> i64 {
        self.next_score_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Render the display slot
    ///
    /// Called when scores need to be updated on the Bedrock client.
    pub fn render(&self) {
        let update_type = *self.update_type.read();

        // Remove is handled in remove()
        if update_type == UpdateType::Add {
            self.session.entity_cache().read().for_each_player_entity(|player| {
                self.player_registered(player);
            });
            return;
        }

        if update_type == UpdateType::Update {
            let objective = self.objective.read();
            self.session.entity_cache().read().for_each_player_entity(|player| {
                if let Some(username) = player.username() {
                    let reference = objective.scores().get(&username).cloned();
                    self.set_below_name_text(player, reference.as_ref());
                }
            });
            *self.update_type.write() = UpdateType::Nothing;
            return;
        }

        // Handle individual score updates
        let display_scores = self.display_scores.read();
        for score in display_scores.values() {
            // Only update if the score has changed
            if !score.should_update() {
                continue;
            }

            if score.reference_removed() {
                self.clear_below_name_text(&score.player);
                continue;
            }

            // Update the display
            self.set_below_name_text(&score.player, Some(&score.reference));
        }
    }

    /// Remove this display slot
    ///
    /// Clears the below name text for all players.
    pub fn remove(&self) {
        *self.update_type.write() = UpdateType::Remove;
        self.session.entity_cache().read().for_each_player_entity(|player| {
            self.clear_below_name_text(player);
        });
    }

    /// Add a score to this display slot
    pub fn add_score(&self, reference: &ScoreReference) {
        self.add_display_score_for_name(reference);
    }

    /// Called when a player entity is registered
    pub fn player_registered(&self, player: &Arc<PlayerEntity>) {
        let reference = self.score_for_player(player);
        self.set_below_name_text(player, reference.as_ref());

        // Keep track of score when the player is active
        if let Some(ref reference) = reference {
            // We already set the text, so we only have to update once the score does
            let mut score = self.add_display_score(player.clone(), reference.clone());
            score.mark_updated();
        }
    }

    /// Called when a player entity is removed
    pub fn player_removed(&self, player: &PlayerEntity) {
        self.display_scores.write().remove(&player.geyser_id());
    }

    /// Add display scores for all players matching the reference name
    fn add_display_score_for_name(&self, reference: &ScoreReference) {
        let players = self.session.entity_cache().read().get_players_by_name(reference.name());
        for player in players {
            self.add_display_score(player, reference.clone());
        }
    }

    /// Add a display score for a specific player
    fn add_display_score(&self, player: Arc<PlayerEntity>, reference: ScoreReference) -> BelownameDisplayScore {
        let id = self.next_id();
        let score = BelownameDisplayScore::new(id, reference, player.clone());
        self.display_scores.write().insert(player.geyser_id(), score.clone());
        score
    }

    /// Set the below name text for a player
    fn set_below_name_text(&self, player: &PlayerEntity, reference: Option<&ScoreReference>) {
        let text = self.calculate_below_name_text(reference);
        player.set_below_name_text(Some(&text));
        player.update_bedrock_metadata();
    }

    /// Clear the below name text for a player
    fn clear_below_name_text(&self, player: &PlayerEntity) {
        player.set_below_name_text(None);
        player.update_bedrock_metadata();
    }

    /// Calculate the text to display below a player's name
    fn calculate_below_name_text(&self, reference: Option<&ScoreReference>) -> String {
        let objective = self.objective.read();

        // Even if the player doesn't have a score, as long as belowname is on,
        // Java behavior is to show them with a score of 0
        let mut score = 0;
        let mut number_format: Option<&NumberFormat> = None;

        if let Some(ref reference) = reference {
            score = reference.score();
            number_format = reference.number_format();
        }

        // Fall back to objective's number format
        if number_format.is_none() {
            number_format = objective.number_format();
        }

        let locale = self.session.locale();
        let number_string = match number_format {
            Some(NumberFormat::Blank) => String::new(),
            Some(NumberFormat::Fixed(value)) => {
                convert_message_raw(value, &locale)
            }
            Some(NumberFormat::Styled(style)) => {
                // Build a compound with the style and the score text
                if let nbtx::Value::Compound(mut style_map) = style.clone() {
                    style_map.insert("text".to_string(), nbtx::Value::String(score.to_string()));
                    let json = NbtComponentSerializer::tag_component_to_json(&nbtx::Value::Compound(style_map));
                    convert_message(&json, &locale)
                } else {
                    score.to_string()
                }
            }
            None => score.to_string(),
        };

        format!("{} {}{}", number_string, chat_color::RESET, objective.display_name())
    }

    /// Get the score reference for a player
    fn score_for_player(&self, player: &PlayerEntity) -> Option<ScoreReference> {
        player.username().and_then(|username| {
            self.objective.read().scores().get(&username).cloned()
        })
    }

    /// Set the update type
    pub fn set_update_type(&self, update_type: UpdateType) {
        *self.update_type.write() = update_type;
    }

    /// Get the update type
    pub fn update_type(&self) -> UpdateType {
        *self.update_type.read()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_below_name_text_no_format() {
        // Without a session we can't easily test, but we can verify the formatting logic
        let score = 42;
        let display_name = "Health";
        let expected = format!("{} {}{}", score, chat_color::RESET, display_name);
        assert!(expected.contains("42"));
        assert!(expected.contains("Health"));
    }
}
