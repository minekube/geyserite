//! An advancement that Bedrock players see in a form
//!
//! Ported from: org/geysermc/geyser/level/GeyserAdvancement.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/GeyserAdvancement.java

use geyserite_protocol_java::packets::AdvancementData;

use crate::text::chat_color;

const SHOW_TOAST: i32 = 0x2;
const HIDDEN: i32 = 0x4;
const CHALLENGE: i32 = 1;

/// The icon and the background of the server are left out, as forms have neither.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct GeyserAdvancement {
    pub id: String,
    /// Categories don't have a parent.
    pub parent_id: Option<String>,
    /// All of them have to be met, each with any of its criteria.
    pub requirements: Vec<Vec<String>>,
    /// JSON text components
    pub title: String,
    pub description: String,
    frame_type: i32,
    flags: i32,
}

impl GeyserAdvancement {
    /// Advancements that the Java client doesn't show either are left out.
    pub fn from(advancement: AdvancementData) -> Option<Self> {
        let display = advancement.display?;
        Some(Self {
            id: advancement.id,
            parent_id: advancement.parent,
            requirements: advancement.requirements,
            title: display.title,
            description: display.description,
            frame_type: display.frame_type,
            flags: display.flags,
        })
    }

    pub fn is_hidden(&self) -> bool {
        self.flags & HIDDEN != 0
    }

    pub fn shows_toast(&self) -> bool {
        self.flags & SHOW_TOAST != 0
    }

    pub fn is_challenge(&self) -> bool {
        self.frame_type == CHALLENGE
    }

    /// The name of its type in the translations
    pub fn type_name(&self) -> &'static str {
        match self.frame_type {
            CHALLENGE => "challenge",
            2 => "goal",
            _ => "task",
        }
    }

    /// Purple for challenges and green for normal advancements
    pub fn display_color(&self) -> &'static str {
        if self.is_challenge() {
            chat_color::LIGHT_PURPLE
        } else {
            chat_color::GREEN
        }
    }

    /// The category this belongs to, among `count` advancements that `find` knows by their id.
    /// Without a known parent it is its own.
    pub fn root_id<'a>(&'a self, count: usize, find: impl Fn(&str) -> Option<&'a Self>) -> &'a str {
        let mut root = self;
        // A server could send parents that go in a circle
        for _ in 0..count {
            match root.parent_id.as_deref().and_then(&find) {
                Some(parent) => root = parent,
                None => break,
            }
        }
        &root.id
    }
}
