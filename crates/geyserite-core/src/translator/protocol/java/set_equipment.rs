//! Java set equipment translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEquipmentTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetEquipmentTranslator.java
//!
//! This translator handles equipment changes for living entities (armor, held items).

use crate::entity::{Entity, EquipmentSlot};
use crate::inventory::GeyserItemStack;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use std::sync::Arc;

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
                tracing::trace!(
                    "SetEquipment for unknown entity {}",
                    packet.entity_id
                );
                return;
            }
        };

        // Check if it's a living entity
        // TODO: When entity type system is complete, use proper downcasting
        // For now, we track equipment updates but may not send them for all entity types

        let mut armor_updated = false;
        let mut main_hand_updated = false;
        let mut off_hand_updated = false;

        // Process each equipment entry
        for entry in &packet.equipment {
            match entry.slot {
                EquipmentSlot::Helmet => {
                    // TODO: Handle player head with profile for fake head
                    update_entity_slot(session, &entity, EquipmentSlot::Helmet, &entry.item);
                    armor_updated = true;
                }
                EquipmentSlot::Chestplate => {
                    update_entity_slot(session, &entity, EquipmentSlot::Chestplate, &entry.item);
                    armor_updated = true;
                }
                EquipmentSlot::Leggings => {
                    update_entity_slot(session, &entity, EquipmentSlot::Leggings, &entry.item);
                    armor_updated = true;
                }
                EquipmentSlot::Boots => {
                    update_entity_slot(session, &entity, EquipmentSlot::Boots, &entry.item);
                    armor_updated = true;
                }
                EquipmentSlot::Body => {
                    // BODY is for llamas with carpet, wolves with armor, etc.
                    update_entity_slot(session, &entity, EquipmentSlot::Body, &entry.item);
                    armor_updated = true;
                }
                EquipmentSlot::Saddle => {
                    update_entity_slot(session, &entity, EquipmentSlot::Saddle, &entry.item);
                    // Saddle updates don't trigger armor packet
                }
                EquipmentSlot::MainHand => {
                    update_entity_slot(session, &entity, EquipmentSlot::MainHand, &entry.item);
                    main_hand_updated = true;
                }
                EquipmentSlot::OffHand => {
                    update_entity_slot(session, &entity, EquipmentSlot::OffHand, &entry.item);
                    off_hand_updated = true;
                }
            }
        }

        // Send Bedrock packets for the updates
        if armor_updated {
            send_armor_update(session, &entity);
        }
        if main_hand_updated {
            send_main_hand_update(session, &entity);
        }
        if off_hand_updated {
            send_off_hand_update(session, &entity);
        }
    }
}

/// Update an entity's equipment slot
///
/// TODO: This needs proper entity type system to work with LivingEntity
fn update_entity_slot(
    _session: &GeyserSession,
    _entity: &Arc<dyn Entity>,
    _slot: EquipmentSlot,
    _item: &GeyserItemStack,
) {
    // TODO: Downcast to LivingEntity and update equipment
    // For now, just log the update
    tracing::trace!("Equipment update for slot {:?}", _slot);
}

/// Send armor update to Bedrock
fn send_armor_update(session: &GeyserSession, entity: &Arc<dyn Entity>) {
    use bedrockrs_proto::v786::packets::MobArmorEquipmentPacket;
    use bedrockrs_proto::v786::types::{ActorRuntimeID, NetworkItemStackDescriptor};
    use bedrockrs_proto::v786::GamePackets;

    // TODO: Get actual equipment from LivingEntity when entity system is complete
    // For now, send empty equipment
    let packet = MobArmorEquipmentPacket {
        target_runtime_id: ActorRuntimeID(entity.geyser_id()),
        head: NetworkItemStackDescriptor::air(),
        torso: NetworkItemStackDescriptor::air(),
        legs: NetworkItemStackDescriptor::air(),
        feet: NetworkItemStackDescriptor::air(),
        body: NetworkItemStackDescriptor::air(),
    };

    session.queue_upstream_packet(GamePackets::MobArmorEquipment(packet));
}

/// Send main hand update to Bedrock
fn send_main_hand_update(session: &GeyserSession, entity: &Arc<dyn Entity>) {
    use bedrockrs_proto::v786::enums::ContainerID;
    use bedrockrs_proto::v786::packets::MobEquipmentPacket;
    use bedrockrs_proto::v786::types::{ActorRuntimeID, NetworkItemStackDescriptor};
    use bedrockrs_proto::v786::GamePackets;

    // TODO: Get actual item from LivingEntity when entity system is complete
    let packet = MobEquipmentPacket {
        target_runtime_id: ActorRuntimeID(entity.geyser_id()),
        item: NetworkItemStackDescriptor::air(),
        slot: 0,
        selected_slot: -1,
        container_id: ContainerID::Inventory,
    };

    session.queue_upstream_packet(GamePackets::MobEquipment(packet));
}

/// Send off hand update to Bedrock
fn send_off_hand_update(session: &GeyserSession, entity: &Arc<dyn Entity>) {
    use bedrockrs_proto::v786::enums::ContainerID;
    use bedrockrs_proto::v786::packets::MobEquipmentPacket;
    use bedrockrs_proto::v786::types::{ActorRuntimeID, NetworkItemStackDescriptor};
    use bedrockrs_proto::v786::GamePackets;

    // TODO: Get actual item from LivingEntity when entity system is complete
    let packet = MobEquipmentPacket {
        target_runtime_id: ActorRuntimeID(entity.geyser_id()),
        item: NetworkItemStackDescriptor::air(),
        slot: 0,
        selected_slot: -1,
        container_id: ContainerID::Offhand,
    };

    session.queue_upstream_packet(GamePackets::MobEquipment(packet));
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
        assert_eq!(EquipmentSlot::from_java_ordinal(0), Some(EquipmentSlot::MainHand));
        assert_eq!(EquipmentSlot::from_java_ordinal(5), Some(EquipmentSlot::Helmet));
        assert_eq!(EquipmentSlot::from_java_ordinal(6), Some(EquipmentSlot::Body));
        assert_eq!(EquipmentSlot::from_java_ordinal(7), Some(EquipmentSlot::Saddle));
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundSetEquipmentPacket {
            entity_id: 123,
            equipment: vec![
                EquipmentEntry {
                    slot: EquipmentSlot::Helmet,
                    item: GeyserItemStack::new(310, 1), // Diamond helmet
                },
            ],
        };

        assert_eq!(packet.entity_id, 123);
        assert_eq!(packet.equipment.len(), 1);
        assert_eq!(packet.equipment[0].slot, EquipmentSlot::Helmet);
    }
}
