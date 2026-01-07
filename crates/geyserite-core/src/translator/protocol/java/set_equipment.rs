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

/// Equipment entry from Java protocol
#[derive(Debug, Clone)]
pub struct EquipmentEntry {
    /// The equipment slot
    pub slot: EquipmentSlot,
    /// The item stack
    pub item: GeyserItemStack,
}

/// Java set equipment packet
#[derive(Debug, Clone)]
pub struct ClientboundSetEquipmentPacket {
    /// The entity ID
    pub entity_id: i32,
    /// Equipment entries
    pub equipment: Vec<EquipmentEntry>,
}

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
            // Store the equipment in the entity
            entity.set_equipment_slot(entry.slot, entry.item.clone());

            match entry.slot {
                EquipmentSlot::Helmet
                | EquipmentSlot::Chestplate
                | EquipmentSlot::Leggings
                | EquipmentSlot::Boots
                | EquipmentSlot::Body => {
                    // TODO: Handle player head with profile for fake head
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
        assert_eq!(
            EquipmentSlot::from_java_ordinal(0),
            Some(EquipmentSlot::MainHand)
        );
        assert_eq!(
            EquipmentSlot::from_java_ordinal(5),
            Some(EquipmentSlot::Helmet)
        );
        assert_eq!(
            EquipmentSlot::from_java_ordinal(6),
            Some(EquipmentSlot::Body)
        );
        assert_eq!(
            EquipmentSlot::from_java_ordinal(7),
            Some(EquipmentSlot::Saddle)
        );
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundSetEquipmentPacket {
            entity_id: 123,
            equipment: vec![EquipmentEntry {
                slot: EquipmentSlot::Helmet,
                item: GeyserItemStack::new(310, 1), // Diamond helmet
            }],
        };

        assert_eq!(packet.entity_id, 123);
        assert_eq!(packet.equipment.len(), 1);
        assert_eq!(packet.equipment[0].slot, EquipmentSlot::Helmet);
    }
}
