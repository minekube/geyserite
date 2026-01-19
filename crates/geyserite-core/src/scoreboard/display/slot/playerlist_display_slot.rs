//! Player list display slot
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/slot/PlayerlistDisplaySlot.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/slot/PlayerlistDisplaySlot.java

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering as AtomicOrdering};
use std::sync::Arc;

use bedrock_protocol_rs::packet::{RemoveObjectivePacket, ScoreInfo, SetDisplayObjectivePacket, SetScorePacket, ScoreAction, ScorerType};
use parking_lot::RwLock;

use crate::entity::PlayerEntity;
use crate::scoreboard::{Objective, ScoreReference, UpdateType};
use crate::session::GeyserSession;

/// Display slot for player list (tab list) scoreboard.
///
/// Shows scores next to player names in the player list/tab menu.
/// Unlike the sidebar, this displays scores associated with specific players.
pub struct PlayerlistDisplaySlot {
    /// Session this slot belongs to
    session: Arc<GeyserSession>,
    /// The objective being displayed
    objective: Arc<RwLock<Objective>>,
    /// Unique ID for this display slot
    objective_id: String,
    /// Current update type
    update_type: UpdateType,
    /// Counter for generating unique score IDs
    next_score_id: AtomicI64,
    /// Display scores by player geyser ID
    display_scores: RwLock<HashMap<u64, CachedPlayerScore>>,
    /// Scores that have been removed but not yet sent to client
    removed_scores: RwLock<Vec<ScoreInfo>>,
}

/// Cached score for a specific player
struct CachedPlayerScore {
    /// Unique score ID
    id: i64,
    /// Player's geyser entity ID
    geyser_id: u64,
    /// Reference to the actual score
    score_name: String,
    /// Last cached score value
    score: i32,
    /// Whether this has been sent to client
    exists: bool,
}

impl PlayerlistDisplaySlot {
    /// Create a new player list display slot.
    pub fn new(
        session: Arc<GeyserSession>,
        objective: Arc<RwLock<Objective>>,
        next_id: u64,
    ) -> Self {
        let slot = Self {
            session,
            objective,
            objective_id: next_id.to_string(),
            update_type: UpdateType::Add,
            next_score_id: AtomicI64::new(0),
            display_scores: RwLock::new(HashMap::new()),
            removed_scores: RwLock::new(Vec::new()),
        };
        // Register existing players
        slot.register_existing();
        slot
    }

    /// Get the next unique score ID
    fn next_id(&self) -> i64 {
        self.next_score_id.fetch_add(1, AtomicOrdering::Relaxed)
    }

    /// Get the objective ID
    pub fn objective_id(&self) -> &str {
        &self.objective_id
    }

    /// Get the update type
    pub fn update_type(&self) -> UpdateType {
        self.update_type
    }

    /// Set the update type
    pub fn set_update_type(&mut self, update_type: UpdateType) {
        self.update_type = update_type;
    }

    /// Mark as needing update
    pub fn mark_needs_update(&mut self) {
        if self.update_type == UpdateType::Nothing {
            self.update_type = UpdateType::Update;
        }
    }

    /// Register existing players on creation
    fn register_existing(&self) {
        // Register self player using session username and player_entity geyser ID
        let self_username = self.session.username();
        let self_geyser_id = self.session.player_entity().geyser_id();
        self.player_registered_internal(self_geyser_id, &self_username);

        // Register other players from entity cache
        self.session.entity_cache().read().for_each_player_entity(|player| {
            if let Some(username) = player.username() {
                self.player_registered_internal(player.geyser_id(), &username);
            }
        });
    }

    /// Internal player registration
    fn player_registered_internal(&self, geyser_id: u64, username: &str) {
        let objective = self.objective.read();
        let Some(reference) = objective.scores().get(username) else {
            return;
        };

        let id = self.next_id();
        self.display_scores.write().insert(
            geyser_id,
            CachedPlayerScore {
                id,
                geyser_id,
                score_name: username.to_string(),
                score: reference.score(),
                exists: false,
            },
        );
    }

    /// Render the player list scores
    pub fn render(&mut self) {
        if self.update_type == UpdateType::Remove {
            return;
        }

        let mut add_scores = Vec::new();
        let mut remove_scores = Vec::new();

        let is_add = self.update_type == UpdateType::Add;
        let is_update = self.update_type == UpdateType::Update;
        let is_nothing = self.update_type == UpdateType::Nothing;

        // Handle removed scores (only if not doing full update)
        if is_nothing {
            let removed = std::mem::take(&mut *self.removed_scores.write());
            remove_scores.extend(removed);
        } else {
            self.removed_scores.write().clear();
        }

        let objective = self.objective.read();
        let mut display_scores = self.display_scores.write();

        // Track which entries to remove
        let mut to_remove = Vec::new();

        for (geyser_id, cached) in display_scores.iter_mut() {
            // Check if the score reference was removed
            let reference = objective.scores().get(&cached.score_name);
            if reference.map(|r| r.is_removed()).unwrap_or(true) {
                if cached.exists {
                    remove_scores.push(ScoreInfo::for_entity(
                        cached.id,
                        self.objective_id.clone(),
                        cached.score,
                        ScorerType::Player,
                        *geyser_id as i64,
                    ));
                }
                to_remove.push(*geyser_id);
                continue;
            }

            let reference = reference.unwrap();
            let mut needs_add = is_add || is_update;
            let exists = cached.exists;

            // Check if score changed
            if reference.score() != cached.score {
                cached.score = reference.score();
                needs_add = true;
            }

            if needs_add {
                add_scores.push(ScoreInfo::for_entity(
                    cached.id,
                    self.objective_id.clone(),
                    cached.score,
                    ScorerType::Player,
                    *geyser_id as i64,
                ));
                cached.exists = true;
            }

            // MCPE-143063 workaround: remove before re-adding
            if needs_add && exists && is_nothing {
                remove_scores.push(ScoreInfo::for_entity(
                    cached.id,
                    self.objective_id.clone(),
                    cached.score,
                    ScorerType::Player,
                    *geyser_id as i64,
                ));
            }
        }

        // Remove deleted entries
        for geyser_id in to_remove {
            display_scores.remove(&geyser_id);
        }

        drop(display_scores);
        drop(objective);

        // Send packets
        if is_update {
            self.send_remove_objective();
        }

        if is_add || is_update {
            self.send_display_objective();
        }

        if !remove_scores.is_empty() {
            let packet = SetScorePacket::new(ScoreAction::Remove, remove_scores);
            self.session.send_packet(&packet);
        }

        if !add_scores.is_empty() {
            let packet = SetScorePacket::new(ScoreAction::Set, add_scores);
            self.session.send_packet(&packet);
        }

        self.update_type = UpdateType::Nothing;
    }

    /// Remove this display slot
    pub fn remove(&mut self) {
        self.update_type = UpdateType::Remove;
        self.send_remove_objective();
    }

    /// Send SetDisplayObjectivePacket
    fn send_display_objective(&self) {
        let objective = self.objective.read();
        let packet = SetDisplayObjectivePacket::new(
            "list",
            &self.objective_id,
            objective.display_name(),
            "dummy",
            1, // descending sort
        );
        self.session.send_packet(&packet);
    }

    /// Send RemoveObjectivePacket
    fn send_remove_objective(&self) {
        let packet = RemoveObjectivePacket::new(&self.objective_id);
        self.session.send_packet(&packet);
    }

    /// Add a score for matching players
    pub fn add_score(&self, reference: &ScoreReference) {
        // Find players matching this score name
        let players = self.session.entity_cache().read().get_players_by_name(reference.name());

        // Check if self player matches
        let self_username = self.session.username();
        let self_matches = self_username == reference.name();
        let self_geyser_id = self.session.player_entity().geyser_id();

        let mut display_scores = self.display_scores.write();

        for player in players {
            let id = self.next_id();
            display_scores.insert(
                player.geyser_id(),
                CachedPlayerScore {
                    id,
                    geyser_id: player.geyser_id(),
                    score_name: reference.name().to_string(),
                    score: reference.score(),
                    exists: false,
                },
            );
        }

        if self_matches {
            let id = self.next_id();
            display_scores.insert(
                self_geyser_id,
                CachedPlayerScore {
                    id,
                    geyser_id: self_geyser_id,
                    score_name: reference.name().to_string(),
                    score: reference.score(),
                    exists: false,
                },
            );
        }
    }

    /// Player registered - check if they have a score
    pub fn player_registered(&self, player: &PlayerEntity) {
        let Some(username) = player.username() else {
            return;
        };

        let objective = self.objective.read();
        let Some(reference) = objective.scores().get(&username) else {
            return;
        };

        let id = self.next_id();
        self.display_scores.write().insert(
            player.geyser_id(),
            CachedPlayerScore {
                id,
                geyser_id: player.geyser_id(),
                score_name: username,
                score: reference.score(),
                exists: false,
            },
        );
    }

    /// Player removed - queue score for removal
    pub fn player_removed(&self, player: &PlayerEntity) {
        let Some(cached) = self.display_scores.write().remove(&player.geyser_id()) else {
            return;
        };

        if cached.exists {
            self.removed_scores.write().push(ScoreInfo::for_entity(
                cached.id,
                self.objective_id.clone(),
                cached.score,
                ScorerType::Player,
                cached.geyser_id as i64,
            ));
        }
    }
}

impl Default for PlayerlistDisplaySlot {
    fn default() -> Self {
        panic!("PlayerlistDisplaySlot requires session and objective")
    }
}
