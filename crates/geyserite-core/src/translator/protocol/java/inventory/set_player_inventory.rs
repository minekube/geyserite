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
        let Some(slot) = window_slot(packet.slot) else {
            return;
        };
        let _turn = session.inventory_turn();
        let holder = InventoryHolderRef::Player;
        if !(0..holder.size()).contains(&slot) {
            tracing::warn!("SetPlayerInventoryPacket exceeds inventory size! Slot: {slot}");
            return;
        }
        holder.set_item(session, slot, session.item_from_java(&packet.item));
        holder.update_slot(session, slot);
    }
}

/// The slot in the player's window, if there is one
fn window_slot(slot: i32) -> Option<i32> {
    match slot {
        // As of 1.21.3 - can be replicated in vanilla server survival by picking an item in-world
        // in your inventory not in your hotbar.
        0..=8 => Some(slot + 36),
        // The player's "body" / "saddle" slot (https://github.com/GeyserMC/Geyser/issues/6118)
        41 | 42 => None,
        _ => Some(slot),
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
    use super::window_slot;

    #[test]
    fn the_hotbar_comes_first() {
        assert_eq!(window_slot(0), Some(36));
        assert_eq!(window_slot(8), Some(44));
        assert_eq!(window_slot(9), Some(9));
        assert_eq!(window_slot(41), None);
        assert_eq!(window_slot(42), None);
    }
}
