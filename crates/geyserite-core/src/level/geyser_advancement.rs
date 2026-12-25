//! An advancement of the Java server
//!
//! Ported from: org/geysermc/geyser/level/GeyserAdvancement.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/GeyserAdvancement.java

use geyserite_protocol_java::packets::clientbound::AdvancementData;

use crate::text::chat_color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvancementType {
    Task,
    Challenge,
    Goal,
}

impl AdvancementType {
    /// The name in the translations
    pub fn name(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Challenge => "challenge",
            Self::Goal => "goal",
        }
    }
}

/// An advancement that can be shown
#[derive(Debug, Clone)]
pub struct GeyserAdvancement {
    pub id: String,
    pub parent_id: Option<String>,
    /// Text components in JSON
    pub title: String,
    pub description: String,
    pub kind: AdvancementType,
    pub show_toast: bool,
    pub hidden: bool,
    /// One criterion of each list is needed
    pub requirements: Vec<Vec<String>>,
}

impl GeyserAdvancement {
    const FLAG_SHOW_TOAST: i32 = 0x02;
    const FLAG_HIDDEN: i32 = 0x04;

    /// Advancements without display data are only used by the server.
    pub fn from_java(advancement: AdvancementData) -> Option<Self> {
        let display = advancement.display?;
        Some(Self {
            id: advancement.id,
            parent_id: advancement.parent,
            title: display.title,
            description: display.description,
            kind: match display.frame_type {
                1 => AdvancementType::Challenge,
                2 => AdvancementType::Goal,
                _ => AdvancementType::Task,
            },
            show_toast: display.flags & Self::FLAG_SHOW_TOAST != 0,
            hidden: display.flags & Self::FLAG_HIDDEN != 0,
            requirements: advancement.requirements,
        })
    }

    /// Purple for challenges and green for normal advancements
    pub fn display_color(&self) -> &'static str {
        if self.kind == AdvancementType::Challenge { chat_color::LIGHT_PURPLE } else { chat_color::GREEN }
    }
}
