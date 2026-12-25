//! An advancement that Bedrock players see in a form
//!
//! Ported from: org/geysermc/geyser/level/GeyserAdvancement.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/GeyserAdvancement.java

use geyserite_protocol_java::packets::{AdvancementData, AdvancementDisplayDataProto};
use indexmap::IndexMap;

use crate::text::chat_color;

const SHOW_TOAST: i32 = 0x2;
const HIDDEN: i32 = 0x4;
const CHALLENGE: i32 = 1;

#[derive(Debug, Clone)]
pub struct GeyserAdvancement {
    pub id: String,
    /// Categories don't have a parent.
    pub parent_id: Option<String>,
    /// All of them have to be met, each with any of its criteria.
    pub requirements: Vec<Vec<String>>,
    pub display: AdvancementDisplayDataProto,
}

impl GeyserAdvancement {
    /// Advancements that the Java client doesn't show either are left out.
    pub fn from(advancement: AdvancementData) -> Option<Self> {
        Some(Self {
            id: advancement.id,
            parent_id: advancement.parent,
            requirements: advancement.requirements,
            display: advancement.display?,
        })
    }

    pub fn is_hidden(&self) -> bool {
        self.display.flags & HIDDEN != 0
    }

    pub fn shows_toast(&self) -> bool {
        self.display.flags & SHOW_TOAST != 0
    }

    pub fn is_challenge(&self) -> bool {
        self.display.frame_type == CHALLENGE
    }

    /// The name of its type in the translations
    pub fn type_name(&self) -> &'static str {
        match self.display.frame_type {
            CHALLENGE => "challenge",
            2 => "goal",
            _ => "task",
        }
    }

    /// Purple for challenges and green for normal advancements
    pub fn display_color(&self) -> &'static str {
        if self.is_challenge() { chat_color::LIGHT_PURPLE } else { chat_color::GREEN }
    }

    /// The category this belongs to. Without a known parent it is its own.
    pub fn root_id<'a>(&'a self, advancements: &'a IndexMap<String, GeyserAdvancement>) -> &'a str {
        let mut root = self;
        // A server could send parents that go in a circle
        for _ in 0..advancements.len() {
            match root.parent_id.as_ref().and_then(|parent| advancements.get(parent)) {
                Some(parent) => root = parent,
                None => break,
            }
        }
        &root.id
    }
}
