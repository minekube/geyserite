//! Java set player inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaSetPlayerInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaSetPlayerInventoryTranslator.java

pub use geyserite_protocol_java::packets::clientbound::ClientboundSetPlayerInventoryPacket;

use crate::inventory::InventoryHolderRef;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translator for Java set player inventory packets
pub struct JavaSetPlayerInventoryTranslator;

impl PacketTranslator<ClientboundSetPlayerInventoryPacket> for JavaSetPlayerInventoryTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetPlayerInventoryPacket) {
        let Some(slot) = to_menu_slot(packet.slot) else {
            // The player's "body" / "saddle" slots have no place in the player inventory menu
            // https://github.com/GeyserMC/Geyser/issues/6118
            tracing::debug!("Ignoring SetPlayerInventoryPacket for inventory slot {}", packet.slot);
            return;
        };
        let _turn = session.inventory_turn();
        let holder = InventoryHolderRef::Player;
        holder.set_item(session, slot, session.item_from_java(&packet.item));
        holder.update_slot(session, slot);
    }
}

/// The slot in the menu of the player's inventory for one of Java's `Inventory`, which this packet
/// uses. Vanilla sends the hotbar, main inventory and offhand here when it returns an item to the
/// inventory.
///
/// Ported from: `JavaSetPlayerInventoryTranslator.toMenuSlot`
fn to_menu_slot(inventory_slot: i32) -> Option<i32> {
    match inventory_slot {
        0..=8 => Some(inventory_slot + 36),
        9..=35 => Some(inventory_slot),
        // The feet (36) are menu slot 8, the head (39) is menu slot 5
        36..=39 => Some(44 - inventory_slot),
        40 => Some(45),
        _ => None,
    }
}

impl JavaSetPlayerInventoryTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSetPlayerInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    //! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaSetPlayerInventoryTranslatorTest.java

    use super::to_menu_slot;

    #[test]
    fn hotbar_maps_to_menu_hotbar() {
        assert_eq!(to_menu_slot(0), Some(36));
        assert_eq!(to_menu_slot(8), Some(44));
    }

    #[test]
    fn main_inventory_is_unchanged() {
        assert_eq!(to_menu_slot(9), Some(9));
        assert_eq!(to_menu_slot(35), Some(35));
    }

    #[test]
    fn armor_maps_to_menu_armor_slots() {
        assert_eq!(to_menu_slot(36), Some(8), "feet");
        assert_eq!(to_menu_slot(39), Some(5), "head");
    }

    #[test]
    fn offhand_maps_to_menu_offhand() {
        assert_eq!(to_menu_slot(40), Some(45));
    }

    #[test]
    fn body_and_saddle_are_ignored() {
        assert_eq!(to_menu_slot(41), None);
        assert_eq!(to_menu_slot(42), None);
        assert_eq!(to_menu_slot(-1), None);
    }
}
