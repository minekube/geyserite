//! Sidebar display score
//!
//! Ported from: org/geysermc/geyser/scoreboard/display/score/SidebarDisplayScore.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/display/score/SidebarDisplayScore.java

/// Display score for sidebar slot
pub struct SidebarDisplayScore {
    score: i32,
    display_name: String,
    cached_entity_id: i64,
}

impl SidebarDisplayScore {
    pub fn new(display_name: impl Into<String>, score: i32) -> Self {
        Self {
            display_name: display_name.into(),
            score,
            cached_entity_id: 0,
        }
    }

    pub fn update(&mut self, new_score: i32, new_display_name: impl Into<String>) {
        self.score = new_score;
        self.display_name = new_display_name.into();
        // TODO: Send score update packet to client
    }

    pub fn remove(&self) {
        // TODO: Remove score from sidebar display
        // - Send RemoveScoreInfoPacket
    }

    pub fn get_score(&self) -> i32 {
        self.score
    }

    pub fn get_display_name(&self) -> &str {
        &self.display_name
    }

    pub fn get_cached_entity_id(&self) -> i64 {
        self.cached_entity_id
    }

    pub fn set_cached_entity_id(&mut self, entity_id: i64) {
        self.cached_entity_id = entity_id;
    }
}
