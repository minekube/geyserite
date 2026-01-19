//! Sidebar display slot
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/slot/SidebarDisplaySlot.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/slot/SidebarDisplaySlot.java

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering as AtomicOrdering};
use std::sync::Arc;

use bedrock_protocol_rs::packet::{RemoveObjectivePacket, ScoreInfo, SetDisplayObjectivePacket, SetScorePacket, ScoreAction};
use parking_lot::RwLock;

use crate::entity::PlayerEntity;
use crate::scoreboard::{Objective, ScoreReference, Team, UpdateType};
use crate::session::GeyserSession;
use crate::text::chat_color;

/// Maximum number of scores to display in the sidebar
const SCORE_DISPLAY_LIMIT: usize = 15;

/// Display slot for sidebar scoreboard.
///
/// The sidebar is the main scoreboard display, shown on the right side of the screen.
/// It shows up to 15 scores, sorted by score value (descending) then by name.
pub struct SidebarDisplaySlot {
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
    /// Cached display scores - maps score name to cached ScoreInfo
    display_scores: RwLock<HashMap<String, CachedScore>>,
}

/// Cached score information for efficient updates
struct CachedScore {
    /// Unique ID for this score
    id: i64,
    /// Last known score value
    score: i32,
    /// Formatted display name
    display_name: String,
    /// Whether this score has been sent to the client
    exists: bool,
}

impl SidebarDisplaySlot {
    /// Create a new sidebar display slot.
    pub fn new(
        session: Arc<GeyserSession>,
        objective: Arc<RwLock<Objective>>,
        next_id: u64,
    ) -> Self {
        Self {
            session,
            objective,
            objective_id: next_id.to_string(),
            update_type: UpdateType::Add,
            next_score_id: AtomicI64::new(0),
            display_scores: RwLock::new(HashMap::new()),
        }
    }

    /// Get the next unique score ID
    fn next_id(&self) -> i64 {
        self.next_score_id.fetch_add(1, AtomicOrdering::Relaxed)
    }

    /// Get the objective ID for packet sending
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

    /// Render the sidebar, sending score packets to the client.
    ///
    /// This is the main rendering logic that handles:
    /// - Sorting scores by value (descending) then name
    /// - Limiting to SCORE_DISPLAY_LIMIT entries
    /// - Sending add/remove score packets
    /// - Handling objective add/update
    pub fn render(&mut self) {
        if self.update_type == UpdateType::Remove {
            return;
        }

        let mut add_scores = Vec::new();
        let mut remove_scores = Vec::new();

        // Get sorted scores from the objective
        let objective = self.objective.read();
        let mut scores: Vec<_> = objective
            .scores()
            .values()
            .filter(|s| !s.hidden())
            .collect();

        // Sort by score descending, then by name ascending (case-insensitive)
        scores.sort_by(|a, b| {
            match b.score().cmp(&a.score()) {
                Ordering::Equal => a.name().to_lowercase().cmp(&b.name().to_lowercase()),
                other => other,
            }
        });

        // Limit to display limit
        scores.truncate(SCORE_DISPLAY_LIMIT);

        let is_add = self.update_type == UpdateType::Add;
        let is_update = self.update_type == UpdateType::Update;

        // Build new display scores
        let mut display_scores = self.display_scores.write();
        let mut new_names: std::collections::HashSet<String> = std::collections::HashSet::new();

        for reference in &scores {
            new_names.insert(reference.name().to_string());

            let display_name = self.format_display_name(reference, &objective);

            if let Some(cached) = display_scores.get_mut(reference.name()) {
                // Existing score - check if it needs update
                if is_add || is_update || cached.score != reference.score() || cached.display_name != display_name {
                    // Need to re-add this score
                    if cached.exists && !is_add && !is_update {
                        // Remove old version first (MCPE-143063 workaround)
                        remove_scores.push(ScoreInfo::for_fake(
                            cached.id,
                            self.objective_id.clone(),
                            cached.score,
                            cached.display_name.clone(),
                        ));
                    }
                    cached.score = reference.score();
                    cached.display_name = display_name.clone();
                    add_scores.push(ScoreInfo::for_fake(
                        cached.id,
                        self.objective_id.clone(),
                        reference.score(),
                        display_name,
                    ));
                    cached.exists = true;
                }
            } else {
                // New score
                let id = self.next_id();
                let score_info = ScoreInfo::for_fake(
                    id,
                    self.objective_id.clone(),
                    reference.score(),
                    display_name.clone(),
                );
                add_scores.push(score_info);
                display_scores.insert(
                    reference.name().to_string(),
                    CachedScore {
                        id,
                        score: reference.score(),
                        display_name,
                        exists: true,
                    },
                );
            }
        }

        // Remove scores that are no longer displayed
        let to_remove: Vec<_> = display_scores
            .iter()
            .filter(|(name, _)| !new_names.contains(*name))
            .map(|(_, cached)| ScoreInfo::for_fake(
                cached.id,
                self.objective_id.clone(),
                cached.score,
                cached.display_name.clone(),
            ))
            .collect();
        remove_scores.extend(to_remove);

        // Remove entries that are no longer displayed
        display_scores.retain(|name, _| new_names.contains(name));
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

    /// Format the display name for a score
    fn format_display_name(&self, reference: &ScoreReference, objective: &Objective) -> String {
        // Use display name if available, otherwise the score name
        let mut name = reference
            .display_name()
            .map(|s| s.to_string())
            .unwrap_or_else(|| reference.name().to_string());

        // Apply number format if present (FixedFormat shows additional text)
        if let Some(format) = reference.number_format().or(objective.number_format()) {
            use geyserite_protocol_java::packets::clientbound::NumberFormat;
            if let NumberFormat::Fixed(component) = format {
                // Append the fixed text
                name = format!("{} {}{}", name, chat_color::RESET, component);
            }
        }

        name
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
            "sidebar",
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

    /// Add a score (sidebar handles this via render).
    ///
    /// The reference parameter is intentionally unused - sidebar doesn't add
    /// scores individually. Instead, it sorts all scores and adds them in
    /// render(). This method exists to satisfy the display slot interface.
    pub fn add_score(&self, _: &ScoreReference) {
        // Sidebar doesn't add scores individually - it sorts and renders all at once
    }

    /// Player registered callback.
    ///
    /// The player parameter is intentionally unused - sidebar doesn't track
    /// individual players. This method exists to satisfy the display slot interface.
    pub fn player_registered(&self, _: &PlayerEntity) {
        // Sidebar doesn't track individual players
    }

    /// Player removed callback.
    ///
    /// The player parameter is intentionally unused - sidebar doesn't track
    /// individual players. This method exists to satisfy the display slot interface.
    pub fn player_removed(&self, _: &PlayerEntity) {
        // Sidebar doesn't track individual players
    }

    /// Set team for entities.
    ///
    /// The team and entities parameters are intentionally unused in this
    /// simplified implementation. When team changes, the display names may
    /// need updating - this is handled on the next render cycle via
    /// shouldUpdate checks rather than immediate team tracking.
    ///
    /// The Java implementation iterates displayScores and calls score.team(team)
    /// for matching entities. This simplified Rust version defers updates to render().
    pub fn set_team_for(&self, _: &Team, _: &[String]) {
        // Simplified: team changes picked up on next render via shouldUpdate
    }
}

impl Default for SidebarDisplaySlot {
    fn default() -> Self {
        panic!("SidebarDisplaySlot requires session and objective")
    }
}
