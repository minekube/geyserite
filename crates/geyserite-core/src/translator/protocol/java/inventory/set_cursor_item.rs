//! Java set cursor item translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaSetCursorItemTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaSetCursorItemTranslator.java
//!
//! Handles setting the item held by the cursor (item being dragged).

use std::collections::HashMap;

use crate::inventory::item_stack::GeyserItemStack;
use crate::registry::Registries;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Item stack for cursor
#[derive(Debug, Clone)]
pub struct CursorItemStack {
    /// Item ID
    pub item_id: i32,
    /// Item count
    pub count: i32,
    /// Item components/NBT
    pub components: HashMap<String, String>,
}

/// Java set cursor item packet
#[derive(Debug, Clone)]
pub struct ClientboundSetCursorItemPacket {
    /// The item to set as cursor item (None = empty cursor)
    pub contents: Option<CursorItemStack>,
}

/// Translator for Java set cursor item packets
pub struct JavaSetCursorItemTranslator;

impl PacketTranslator<ClientboundSetCursorItemPacket> for JavaSetCursorItemTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetCursorItemPacket) {
        // Create GeyserItemStack from packet contents
        let mut new_item = match &packet.contents {
            Some(item) => GeyserItemStack::new(item.item_id, item.count),
            None => GeyserItemStack::EMPTY,
        };

        // Initialize bundle cache if the item is a bundle
        if let Some(ref item) = packet.contents {
            let is_bundle = Registries::instance().is_bundle_item(item.item_id);
            session.bundle_cache().write().initialize(&mut new_item, is_bundle);
        }

        // Set the cursor item in player inventory
        session.player_inventory().write().set_cursor(new_item);

        // TODO: Update the cursor display on Bedrock
        // TODO: InventoryUtils::update_cursor(session);

        if let Some(ref item) = packet.contents {
            tracing::debug!(
                "Set cursor item to {} x{}",
                item.item_id,
                item.count
            );
        } else {
            tracing::debug!("Cleared cursor item");
        }
    }
}

impl JavaSetCursorItemTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSetCursorItemTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_with_item() {
        let packet = ClientboundSetCursorItemPacket {
            contents: Some(CursorItemStack {
                item_id: 1,
                count: 64,
                components: HashMap::new(),
            }),
        };
        assert!(packet.contents.is_some());
    }

    #[test]
    fn test_empty_cursor() {
        let packet = ClientboundSetCursorItemPacket { contents: None };
        assert!(packet.contents.is_none());
    }
}
