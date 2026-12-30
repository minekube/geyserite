//! The options for what extensions of Geyser do. No Java counterpart: Geyser has extensions for them, with their own files

use serde::{Deserialize, Serialize};

/// Everything is off by default, and then nothing is different from Geyser
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExtrasConfig {
    /// What buttons do
    pub actions: ActionsConfig,
    /// Whether there is a menu, which also is a command
    pub menu: bool,
}

/// What each button does, see [`crate::extras::actions`]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ActionsConfig {
    pub emote: Action,
    /// Opening the inventory twice quickly
    pub double_inventory: Action,
    pub sneak_inventory: Action,
    /// For blocks and for entities
    pub pick_block: Action,
    pub sneak_drop: Action,
}

impl ActionsConfig {
    pub(crate) fn all(&self) -> [Action; 5] {
        [self.emote, self.double_inventory, self.sneak_inventory, self.pick_block, self.sneak_drop]
    }
}

/// What a button can do instead
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    /// What it always does
    #[default]
    Default,
    /// Nothing
    Disabled,
    SwapOffhand,
    Reconnect,
    ToggleTooltips,
    /// Only if there is a menu
    Menu,
    Advancements,
    Statistics,
    PlayerList,
    OpenInventory,
}
