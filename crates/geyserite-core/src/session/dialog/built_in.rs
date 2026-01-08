//! Built-in dialog constants
//!
//! Ported from: org/geysermc/geyser/session/dialog/BuiltInDialog.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/BuiltInDialog.java
//!
//! Constants for built-in dialog keys.

use crate::util::MinecraftKey;

/// Built-in dialog keys
pub struct BuiltInDialog;

impl BuiltInDialog {
    /// Server links dialog key
    pub const SERVER_LINKS: &'static str = "minecraft:server_links";

    /// Custom options dialog key
    pub const CUSTOM_OPTIONS: &'static str = "minecraft:custom_options";

    /// Quick actions dialog key
    pub const QUICK_ACTIONS: &'static str = "minecraft:quick_actions";

    /// Create a MinecraftKey for server links
    pub fn server_links() -> MinecraftKey {
        MinecraftKey::minecraft("server_links")
    }

    /// Create a MinecraftKey for custom options
    pub fn custom_options() -> MinecraftKey {
        MinecraftKey::minecraft("custom_options")
    }

    /// Create a MinecraftKey for quick actions
    pub fn quick_actions() -> MinecraftKey {
        MinecraftKey::minecraft("quick_actions")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_built_in_dialog_keys() {
        assert_eq!(BuiltInDialog::SERVER_LINKS, "minecraft:server_links");
        assert_eq!(BuiltInDialog::CUSTOM_OPTIONS, "minecraft:custom_options");
        assert_eq!(BuiltInDialog::QUICK_ACTIONS, "minecraft:quick_actions");
    }

    #[test]
    fn test_minecraft_key_creation() {
        assert_eq!(BuiltInDialog::server_links().to_string(), "minecraft:server_links");
        assert_eq!(BuiltInDialog::custom_options().to_string(), "minecraft:custom_options");
        assert_eq!(BuiltInDialog::quick_actions().to_string(), "minecraft:quick_actions");
    }
}
