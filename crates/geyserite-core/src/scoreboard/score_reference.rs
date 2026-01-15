//! Score reference for scoreboard entries
//!
//! Ported from: org/geysermc/geyser/scoreboard/ScoreReference.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/ScoreReference.java

use crate::scoreboard::Scoreboard;
use crate::translator::text::MessageTranslator;
use geyserite_protocol_java::packets::clientbound::NumberFormat;
use std::time::{SystemTime, UNIX_EPOCH};

/// A reference to a score in a scoreboard objective
pub struct ScoreReference {
    /// The name of the score owner (player/entity)
    name: String,

    /// Whether this score is hidden (sidebar exclusive feature)
    /// Scores starting with '#' are hidden
    hidden: bool,

    /// Display name for this score
    display_name: Option<String>,

    /// The numeric score value
    score: i32,

    /// Number formatting for the score
    number_format: Option<NumberFormat>,

    /// Timestamp of last update (milliseconds since epoch)
    last_update: i64,
}

impl ScoreReference {
    /// Default value for last_update when score is new
    pub const LAST_UPDATE_DEFAULT: i64 = -1;

    /// Special value indicating the score has been removed
    const LAST_UPDATE_REMOVE: i64 = -2;

    /// Creates a new ScoreReference
    /// Note: In Java, displayName is a Component that gets converted to String via MessageTranslator
    /// For simplicity, we accept Option<String> directly
    pub fn new(
        scoreboard: &Scoreboard,
        name: String,
        score: i32,
        display_name: Option<String>,
        number_format: Option<NumberFormat>,
    ) -> Self {
        // Hidden is a sidebar exclusive feature - entries starting with '#' are hidden
        let hidden = name.starts_with('#');

        let mut score_ref = Self {
            name,
            hidden,
            display_name: None,
            score: 0,
            number_format: None,
            last_update: Self::LAST_UPDATE_DEFAULT,
        };

        score_ref.update_properties(scoreboard, score, display_name, number_format);
        score_ref.last_update = Self::LAST_UPDATE_DEFAULT;

        score_ref
    }

    /// Gets the name of the score owner
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Checks if this score is hidden
    pub fn hidden(&self) -> bool {
        self.hidden
    }

    /// Gets the display name
    pub fn display_name(&self) -> Option<&str> {
        self.display_name.as_deref()
    }

    /// Sets the display name, marking as changed if different
    pub fn set_display_name(&mut self, display_name: Option<String>) {
        if self.display_name != display_name {
            self.display_name = display_name;
            self.mark_changed();
        }
    }

    /// Gets the score value
    pub fn score(&self) -> i32 {
        self.score
    }

    /// Sets the score value, marking as changed if different
    fn set_score(&mut self, score: i32) {
        if self.score != score {
            self.score = score;
            self.mark_changed();
        }
    }

    /// Gets the number format
    pub fn number_format(&self) -> Option<&NumberFormat> {
        self.number_format.as_ref()
    }

    /// Sets the number format, marking as changed if different
    fn set_number_format(&mut self, number_format: Option<NumberFormat>) {
        if self.number_format != number_format {
            self.number_format = number_format;
            self.mark_changed();
        }
    }

    /// Updates all properties of this score reference
    pub fn update_properties(
        &mut self,
        _scoreboard: &Scoreboard,
        score: i32,
        display_name: Option<String>,
        number_format: Option<NumberFormat>,
    ) {
        self.set_score(score);
        self.set_display_name(display_name);
        self.set_number_format(number_format);
    }

    /// Gets the timestamp of the last update
    pub fn last_update(&self) -> i64 {
        self.last_update
    }

    /// Checks if this score has been removed
    pub fn is_removed(&self) -> bool {
        self.last_update == Self::LAST_UPDATE_REMOVE
    }

    /// Marks this score as changed, updating the timestamp
    pub fn mark_changed(&mut self) {
        if self.last_update == Self::LAST_UPDATE_REMOVE {
            return;
        }
        self.last_update = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
    }

    /// Marks this score as deleted
    pub fn mark_deleted(&mut self) {
        self.last_update = Self::LAST_UPDATE_REMOVE;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hidden_detection() {
        // Scores starting with # are hidden
        let hidden_name = "#hidden_score".to_string();
        assert!(hidden_name.starts_with('#'));

        let visible_name = "player".to_string();
        assert!(!visible_name.starts_with('#'));
    }

    #[test]
    fn test_mark_changed() {
        use crate::scoreboard::Scoreboard;
        use crate::session::GeyserSession;
        use std::sync::Arc;

        // Create a minimal scoreboard for testing
        // TODO: Use proper GeyserSession when available
        let session = Arc::new(GeyserSession::new_test());
        let scoreboard = Scoreboard::new(session);

        let mut score = ScoreReference::new(&scoreboard, "player".to_string(), 10, None, None);

        assert_eq!(score.last_update(), ScoreReference::LAST_UPDATE_DEFAULT);

        score.mark_changed();
        assert!(score.last_update() > 0);
    }

    #[test]
    fn test_is_removed() {
        use crate::scoreboard::Scoreboard;
        use crate::session::GeyserSession;
        use std::sync::Arc;

        let session = Arc::new(GeyserSession::new_test());
        let scoreboard = Scoreboard::new(session);

        let mut score = ScoreReference::new(&scoreboard, "player".to_string(), 10, None, None);

        assert!(!score.is_removed());

        score.mark_deleted();
        assert!(score.is_removed());
    }
}
