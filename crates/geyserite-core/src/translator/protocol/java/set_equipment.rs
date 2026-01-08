//! Java set equipment translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEquipmentTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetEquipmentTranslator.java
//!
//! This translator handles equipment changes for living entities (armor, held items).

use crate::entity::EquipmentSlot;
use crate::inventory::GeyserItemStack;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundSetEquipmentPacket;
pub use geyserite_protocol_java::packets::{EquipmentEntryJava, EquipmentSlotJava, ItemStackJava};

/// Translator for Java set equipment packets
pub struct JavaSetEquipmentTranslator;

impl PacketTranslator<ClientboundSetEquipmentPacket> for JavaSetEquipmentTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetEquipmentPacket) {
        // Get the entity
        let entity = {
            let cache = session.entity_cache().read();
            cache.get_entity_by_java_id(packet.entity_id)
        };

        let entity = match entity {
            Some(e) => e,
            None => {
                tracing::trace!("SetEquipment for unknown entity {}", packet.entity_id);
                return;
            }
        };

        // Check if this is a living entity that supports equipment
        if !entity.is_living_entity() {
            tracing::debug!(
                "Attempted to set equipment on non-living entity (type: {})",
                entity.bedrock_entity_type()
            );
            return;
        }

        let mut armor_updated = false;
        let mut main_hand_updated = false;
        let mut off_hand_updated = false;

        // Process each equipment entry
        for entry in &packet.equipment {
            // Convert protocol slot to our internal EquipmentSlot
            let slot = convert_equipment_slot(entry.slot);

            // Convert protocol ItemStack to GeyserItemStack
            let item = convert_item_stack(&entry.item);

            // Store the equipment in the entity
            entity.set_equipment_slot(slot, item);

            match slot {
                EquipmentSlot::Helmet => {
                    // Note: Java Geyser uses FakeHeadProvider to swap player skins when wearing
                    // player heads with profiles. For PlayerEntity + Items.PLAYER_HEAD + non-null
                    // profile: FakeHeadProvider.setHead() swaps the player's skin to the head's
                    // texture. Otherwise: FakeHeadProvider.restoreOriginalSkin() reverts.
                    // See: skin/provider/fake_head.rs for future implementation.
                    armor_updated = true;
                }
                EquipmentSlot::Chestplate
                | EquipmentSlot::Leggings
                | EquipmentSlot::Boots
                | EquipmentSlot::Body => {
                    armor_updated = true;
                }
                EquipmentSlot::Saddle => {
                    // Saddle updates don't trigger armor packet
                    // but they're stored in the entity
                }
                EquipmentSlot::MainHand => {
                    main_hand_updated = true;
                }
                EquipmentSlot::OffHand => {
                    off_hand_updated = true;
                }
            }
        }

        // Send Bedrock packets for the updates using the Entity trait methods
        // These will use the full item translation with session context
        if armor_updated {
            entity.update_armor(session);
        }
        if main_hand_updated {
            entity.update_main_hand(session);
        }
        if off_hand_updated {
            entity.update_off_hand(session);
        }

        tracing::debug!(
            "Updated equipment for entity {} (geyser_id={}): armor={}, main_hand={}, off_hand={}",
            packet.entity_id,
            entity.geyser_id(),
            armor_updated,
            main_hand_updated,
            off_hand_updated
        );
    }
}

/// Convert protocol equipment slot to internal equipment slot
fn convert_equipment_slot(slot: EquipmentSlotJava) -> EquipmentSlot {
    match slot {
        EquipmentSlotJava::MainHand => EquipmentSlot::MainHand,
        EquipmentSlotJava::OffHand => EquipmentSlot::OffHand,
        EquipmentSlotJava::Boots => EquipmentSlot::Boots,
        EquipmentSlotJava::Leggings => EquipmentSlot::Leggings,
        EquipmentSlotJava::Chestplate => EquipmentSlot::Chestplate,
        EquipmentSlotJava::Helmet => EquipmentSlot::Helmet,
        EquipmentSlotJava::Body => EquipmentSlot::Body,
        EquipmentSlotJava::Saddle => EquipmentSlot::Saddle,
    }
}

/// Convert protocol item stack to GeyserItemStack
fn convert_item_stack(item: &ItemStackJava) -> GeyserItemStack {
    if item.is_empty() {
        // Empty item stack - use item ID 0 (air) with count 0
        GeyserItemStack::new(0, 0)
    } else {
        // Create a basic item stack from the protocol data
        // Full implementation would also copy DataComponents (enchantments, damage, lore, etc.)
        // via ItemTranslator.translateToBedrock() for proper item display
        GeyserItemStack::new(item.item_id, item.count)
    }
}

impl JavaSetEquipmentTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSetEquipmentTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_equipment_slot_conversion() {
        assert_eq!(convert_equipment_slot(EquipmentSlotJava::MainHand), EquipmentSlot::MainHand);
        assert_eq!(convert_equipment_slot(EquipmentSlotJava::Helmet), EquipmentSlot::Helmet);
        assert_eq!(convert_equipment_slot(EquipmentSlotJava::Body), EquipmentSlot::Body);
        assert_eq!(convert_equipment_slot(EquipmentSlotJava::Saddle), EquipmentSlot::Saddle);
    }

    #[test]
    fn test_item_stack_conversion() {
        let empty = ItemStackJava::empty();
        let converted = convert_item_stack(&empty);
        assert_eq!(converted.amount(), 0);

        let item = ItemStackJava {
            item_id: 310,
            count: 1,
            component_data: vec![],
        };
        let converted = convert_item_stack(&item);
        assert!(converted.amount() > 0);
        assert_eq!(converted.java_id(), 310);
        assert_eq!(converted.amount(), 1);
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundSetEquipmentPacket {
            entity_id: 123,
            equipment: vec![EquipmentEntryJava {
                slot: EquipmentSlotJava::Helmet,
                item: ItemStackJava {
                    item_id: 310,
                    count: 1,
                    component_data: vec![],
                },
            }],
        };

        assert_eq!(packet.entity_id, 123);
        assert_eq!(packet.equipment.len(), 1);
        assert_eq!(packet.equipment[0].slot, EquipmentSlotJava::Helmet);
    }
}
