//! Sidebar display score
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/score/SidebarDisplayScore.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/score/SidebarDisplayScore.java

use bedrock_protocol_rs::types::ScoreInfo;

use super::display_score::DisplayScoreBase;
use crate::scoreboard::{Objective, Team};
use crate::text::RESET as ChatColorReset;
use crate::translator::text::convert_message_raw;
use geyserite_protocol_java::packets::clientbound::NumberFormat;

/// Display score for sidebar slot
///
/// Handles team formatting, number formats, and ordering for sidebar display.
pub struct SidebarDisplayScore {
    /// Base display score fields
    base: DisplayScoreBase,
    /// Cached ScoreInfo for sending to the client
    cached_info: Option<ScoreInfo>,
    /// Associated team (for display name formatting)
    team: Option<Team>,
    /// Order prefix (for custom sorting)
    order: Option<String>,
    /// Whether only the score value changed (name stayed the same)
    only_score_value_changed: bool,
}

impl SidebarDisplayScore {
    /// Create a new sidebar display score
    pub fn new(base: DisplayScoreBase) -> Self {
        Self {
            base,
            cached_info: None,
            team: None,
            order: None,
            only_score_value_changed: false,
        }
    }

    /// Check if this score needs to be updated
    pub fn should_update(&self) -> bool {
        self.base.should_update() || self.should_team_update()
    }

    /// Check if team update is needed
    fn should_team_update(&self) -> bool {
        if let Some(ref team) = self.team {
            return team.last_update() != self.base.last_team_update;
        }
        false
    }

    /// Update the cached score info
    ///
    /// # Arguments
    /// * `objective_id` - The unique objective ID from the display slot
    /// * `objective` - The objective (for number format)
    /// * `locale` - The player's locale for message translation
    pub fn update(&mut self, objective_id: &str, objective: &Objective, locale: &str) {
        self.base.mark_updated();

        let mut final_name = self.base.reference.name().to_string();

        // Use display name if available
        if let Some(display_name) = self.base.reference.display_name() {
            final_name = display_name.to_string();
        }

        // Apply team formatting
        if let Some(ref team) = self.team {
            self.base.last_team_update = team.last_update();
            final_name = team.display_name(&final_name);
        }

        // Apply number format
        let number_format = self.base.reference.number_format()
            .or(objective.number_format());

        if let Some(NumberFormat::Fixed(content)) = number_format {
            final_name.push(' ');
            final_name.push_str(ChatColorReset);
            final_name.push_str(&convert_message_raw(&content, locale));
        }

        // Apply order prefix
        if let Some(ref order) = self.order {
            let mut ordered_name = order.clone();
            ordered_name.push_str(ChatColorReset);
            ordered_name.push_str(&final_name);
            final_name = ordered_name;
        }

        // Check if only score value changed
        if let Some(ref cached) = self.cached_info {
            self.only_score_value_changed = cached.name.as_deref() == Some(&final_name);
        }

        self.cached_info = Some(ScoreInfo::fake(
            self.base.id,
            objective_id,
            self.base.reference.score(),
            final_name,
        ));
    }

    /// Get the order prefix
    pub fn order(&self) -> Option<&str> {
        self.order.as_deref()
    }

    /// Set the order prefix
    ///
    /// Returns self for chaining. Requests an update if order changed.
    pub fn set_order(&mut self, order: Option<String>) {
        if self.order == order {
            return;
        }
        self.order = order;
        // Request update by resetting last_update
        self.base.last_update = 0;
    }

    /// Get the team
    pub fn team(&self) -> Option<&Team> {
        self.team.as_ref()
    }

    /// Set the team
    pub fn set_team(&mut self, team: Option<Team>) {
        match (&self.team, &team) {
            (Some(old), Some(new)) => {
                if old != new {
                    self.team = team;
                    self.base.last_update = 0; // Request update
                }
            }
            (Some(_), None) | (None, Some(_)) => {
                self.team = team;
                self.base.last_update = 0; // Request update
            }
            (None, None) => {} // No change
        }
    }

    /// Get the cached ScoreInfo
    pub fn cached_info(&self) -> Option<&ScoreInfo> {
        self.cached_info.as_ref()
    }

    /// Check if this score exists (has been updated at least once)
    pub fn exists(&self) -> bool {
        self.cached_info.is_some()
    }

    /// Check if only the score value changed (name stayed the same)
    pub fn only_score_value_changed(&self) -> bool {
        self.only_score_value_changed
    }

    /// Get the base display score fields
    pub fn base(&self) -> &DisplayScoreBase {
        &self.base
    }

    /// Get mutable access to the base display score fields
    pub fn base_mut(&mut self) -> &mut DisplayScoreBase {
        &mut self.base
    }
}
