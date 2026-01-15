//! Geyser advancement data
//!
//! Ported from: org/geysermc/geyser/level/GeyserAdvancement.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/GeyserAdvancement.java

/// Represents a Minecraft advancement (achievement)
pub struct GeyserAdvancement {
    pub id: String,
    pub title: String,
    pub description: String,
    pub icon: String,
    pub frame_type: AdvancementFrameType,
    pub parent: Option<String>,
}

impl GeyserAdvancement {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: String::new(),
            description: String::new(),
            icon: String::new(),
            frame_type: AdvancementFrameType::Task,
            parent: None,
        }
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn set_description(&mut self, description: impl Into<String>) {
        self.description = description.into();
    }

    pub fn set_icon(&mut self, icon: impl Into<String>) {
        self.icon = icon.into();
    }

    pub fn set_frame_type(&mut self, frame_type: AdvancementFrameType) {
        self.frame_type = frame_type;
    }

    pub fn set_parent(&mut self, parent: Option<String>) {
        self.parent = parent;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvancementFrameType {
    Task,
    Challenge,
    Goal,
}
