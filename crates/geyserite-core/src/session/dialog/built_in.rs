//! Keys of the dialogs that every server has
//!
//! Ported from: org/geysermc/geyser/session/dialog/BuiltInDialog.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/BuiltInDialog.java

pub struct BuiltInDialog;

impl BuiltInDialog {
    pub const SERVER_LINKS: &'static str = "minecraft:server_links";
    pub const CUSTOM_OPTIONS: &'static str = "minecraft:custom_options";
    pub const QUICK_ACTIONS: &'static str = "minecraft:quick_actions";
}
