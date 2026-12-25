//! The tags of dialogs that Geyser uses
//!
//! Ported from: org/geysermc/geyser/session/cache/tags/DialogTag.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/tags/DialogTag.java

pub struct DialogTag;

impl DialogTag {
    pub const PAUSE_SCREEN_ADDITIONS: &'static str = "minecraft:pause_screen_additions";
    pub const QUICK_ACTIONS: &'static str = "minecraft:quick_actions";
}
