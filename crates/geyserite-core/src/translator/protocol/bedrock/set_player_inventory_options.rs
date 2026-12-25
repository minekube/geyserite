//! Bedrock set player inventory options translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetPlayerInventoryOptionsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetPlayerInventoryOptionsTranslator.java
//!
//! Handles inventory option changes from Bedrock clients.
//! Forwards recipe book state to the Java server.

use bedrock_protocol_rs::packet::{
    InventoryTabLeft, InventoryTabRight, SetPlayerInventoryOptionsPacket,
};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translator for Bedrock set player inventory options packets
pub struct BedrockSetPlayerInventoryOptionsTranslator;

impl PacketTranslator<SetPlayerInventoryOptionsPacket>
    for BedrockSetPlayerInventoryOptionsTranslator
{
    fn translate(&self, session: &GeyserSession, packet: SetPlayerInventoryOptionsPacket) {
        // This should ensure that we never send these packets when the player inventory is opened
        // while in creative - Java edition can't craft in the 2x2 grid in creative,
        // and subsequently doesn't have a recipe book
        if session.game_mode() == 1 && session.is_player_inventory_open() {
            // In creative mode with player inventory open, don't send recipe book settings
            // as Java doesn't have recipe book for the 2x2 crafting grid in creative
            return;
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
    let left_open = !matches!(
        packet.left_tab,
        InventoryTabLeft::None | InventoryTabLeft::Survival
    );

    // Check right tab - open if Crafting tab
    let right_open = matches!(packet.right_tab, InventoryTabRight::Crafting);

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
    fn the_recipe_book_is_open_on_its_tabs() {
        use InventoryTabLeft as Left;
        use InventoryTabRight as Right;
        for (left_tab, right_tab, open) in [
            (Left::None, Right::None, false),
            (Left::Survival, Right::Armor, false),
            (Left::None, Right::FullScreen, false),
            (Left::Survival, Right::Crafting, true),
            (Left::RecipeConstruction, Right::None, true),
            (Left::RecipeSearch, Right::Armor, true),
        ] {
            let packet = SetPlayerInventoryOptionsPacket { left_tab, right_tab, ..Default::default() };
            assert_eq!(is_book_open(&packet), open, "{packet:?}");
        }
    }
}
