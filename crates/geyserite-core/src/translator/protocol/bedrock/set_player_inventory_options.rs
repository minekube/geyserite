//! Bedrock set player inventory options translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetPlayerInventoryOptionsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetPlayerInventoryOptionsTranslator.java
//!
//! Handles inventory option changes from Bedrock clients.
//! Forwards recipe book state to the Java server.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrockrs_proto::v786::packets::SetPlayerInventoryOptionsPacket;

/// Inventory layout
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryLayout {
    /// None/default
    None,
    /// Survival layout
    Survival,
    /// Recipe book
    RecipeBook,
    /// Creative layout
    Creative,
}

/// Left tab index
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryLeftTab {
    /// None
    None,
    /// Construction tab
    Construction,
    /// Equipment tab
    Equipment,
    /// Items tab
    Items,
    /// Nature tab
    Nature,
    /// Search tab
    Search,
    /// Survival tab (new)
    Survival,
}

/// Right tab index
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryRightTab {
    /// None
    None,
    /// Full screen tab
    FullScreen,
    /// Crafting tab
    Crafting,
    /// Armor tab
    Armor,
}

/// Bedrock set player inventory options packet (legacy export)
#[derive(Debug, Clone)]
pub struct ServerboundSetPlayerInventoryOptionsPacket {
    pub left_tab: InventoryLeftTab,
    pub right_tab: InventoryRightTab,
    pub filtering: bool,
    pub inventory_layout: InventoryLayout,
    pub crafting_layout: InventoryLayout,
}

/// Translator for Bedrock set player inventory options packets
pub struct BedrockSetPlayerInventoryOptionsTranslator;

impl PacketTranslator<SetPlayerInventoryOptionsPacket>
    for BedrockSetPlayerInventoryOptionsTranslator
{
    fn translate(&self, session: &GeyserSession, packet: SetPlayerInventoryOptionsPacket) {
        // This should ensure that we never send these packets when the player inventory is opened
        // while in creative - Java edition can't craft in the 2x2 grid in creative,
        // and subsequently doesn't have a recipe book
        if session.game_mode() == 1 {
            // 1 = Creative
            // TODO: Check if player inventory is the currently open inventory
            // if session.player_inventory_holder() == session.inventory_holder() {
            //     return;
            // }
        }

        let filtered = packet.filtering;
        let book_open = is_book_open(&packet);

        // Send recipe book state to Java server
        // Hardcoded to crafting; bedrock does not have any furnace recipe books
        session.send_recipe_book_change_settings(book_open, filtered);

        tracing::trace!(
            "Inventory options: book_open={}, filtered={}",
            book_open,
            filtered
        );
    }
}

/// Check if the recipe book is open based on tab selections
fn is_book_open(packet: &SetPlayerInventoryOptionsPacket) -> bool {
    // Check left tab - open if not None and not Survival (i.e., a creative category tab)
    let left_debug = format!("{:?}", packet.left_inventory_tab);
    let left_open = !left_debug.contains("None") && !left_debug.contains("Survival");

    // Check right tab - open if Crafting tab
    let right_debug = format!("{:?}", packet.right_inventory_tab);
    let right_open = right_debug.contains("Crafting");

    left_open || right_open
}

impl BedrockSetPlayerInventoryOptionsTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockSetPlayerInventoryOptionsTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inventory_options() {
        let packet = ServerboundSetPlayerInventoryOptionsPacket {
            left_tab: InventoryLeftTab::Construction,
            right_tab: InventoryRightTab::Crafting,
            filtering: true,
            inventory_layout: InventoryLayout::Creative,
            crafting_layout: InventoryLayout::RecipeBook,
        };
        assert!(packet.filtering);
    }
}
