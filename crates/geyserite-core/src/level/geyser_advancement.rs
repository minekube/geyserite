//! An advancement of the Java server that can be shown to the player
//!
//! Ported from: org/geysermc/geyser/level/GeyserAdvancement.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/GeyserAdvancement.java

use std::collections::BTreeMap;

use geyserite_protocol_java::packets::clientbound::{AdvancementData, AdvancementDisplayDataProto};

use crate::text::chat_color;

const SHOW_TOAST: i32 = 0x2;
const HIDDEN: i32 = 0x4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvancementType {
    Task,
    Challenge,
    Goal,
}

#[derive(Debug, Clone)]
pub struct GeyserAdvancement {
    pub id: String,
    pub parent_id: Option<String>,
    pub requirements: Vec<Vec<String>>,
    /// A component in JSON
    pub title: String,
    /// A component in JSON
    pub description: String,
    pub advancement_type: AdvancementType,
    pub show_toast: bool,
    pub hidden: bool,
}

impl GeyserAdvancement {
    /// `None` if the advancement isn't meant to be shown
    pub fn from(advancement: AdvancementData) -> Option<Self> {
        let AdvancementDisplayDataProto { title, description, frame_type, flags, .. } = advancement.display?;
        Some(Self {
            id: advancement.id,
            parent_id: advancement.parent,
            requirements: advancement.requirements,
            title,
            description,
            advancement_type: match frame_type {
                1 => AdvancementType::Challenge,
                2 => AdvancementType::Goal,
                _ => AdvancementType::Task,
            },
            show_toast: flags & SHOW_TOAST != 0,
            hidden: flags & HIDDEN != 0,
        })
    }

    pub fn display_color(&self) -> &'static str {
        match self.advancement_type {
            AdvancementType::Challenge => chat_color::LIGHT_PURPLE,
            AdvancementType::Task | AdvancementType::Goal => chat_color::GREEN,
        }
    }

    /// The first advancement of the category that this one belongs to
    pub fn root_id<'a>(&'a self, advancements: &'a BTreeMap<String, GeyserAdvancement>) -> &'a str {
        let mut root = self;
        // The number of steps is limited, because a server could send a loop of parents
        for _ in 0..advancements.len() {
            match root.parent_id.as_ref().and_then(|parent| advancements.get(parent)) {
                Some(parent) => root = parent,
                None => break,
            }
        }
        &root.id
    }
}
