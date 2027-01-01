//! The options for what extensions of Geyser do
//!
//! No Java counterpart: Geyser has extensions for them, with their own files

use serde::{Deserialize, Serialize};

/// Everything is off by default, and then nothing is different from Geyser
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ExtrasConfig {
    /// What buttons do
    pub actions: ActionsConfig,
    /// Whether there is a menu, which also is a command
    pub menu: bool,
    pub cosmetics: CosmeticsConfig,
    /// Whether clients stay near the 0/0 of their world, see [`crate::origin`]. Not from an extension
    pub fix_distance_jitter: bool,
    /// Whether the heights that clients see follow the player in worlds that are taller, see [`crate::origin`]. The
    /// extension Hauteur does the same
    pub show_tall_worlds: bool,
}

/// Capes and ears of players on Java Edition from other websites than Mojang's
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct CosmeticsConfig {
    pub capes: bool,
    pub ears: bool,
    /// Whichever has a cape first counts. `{username}`, `{uuid}` and `{full_uuid}` stand for the player.
    pub cape_urls: Vec<String>,
    pub ears_urls: Vec<String>,
}

impl Default for CosmeticsConfig {
    fn default() -> Self {
        let urls = |urls: &[&str]| urls.iter().map(ToString::to_string).collect();
        Self {
            capes: false,
            ears: false,
            cape_urls: urls(&[
                "https://optifine.net/capes/{username}.png",
                "https://api.minecraftcapes.net/profile/{uuid}/cape",
                "https://dl.labymod.net/capes/{full_uuid}",
            ]),
            ears_urls: urls(&["https://api.minecraftcapes.net/profile/{uuid}/ears"]),
        }
    }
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
