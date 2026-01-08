//! Java mount screen open translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaMountScreenOpenTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaMountScreenOpenTranslator.java
//!
//! Handles opening mount (horse, llama, camel, etc.) inventory screens.

use std::collections::HashMap;

use bedrock_protocol_rs::packet::UpdateEquipPacket;

use crate::entity::{EntityFlag, JavaEntityType};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Accepted horse armor items
pub const HORSE_ARMORS: &[&str] = &[
    "minecraft:horsearmorleather",
    "minecraft:horsearmoriron",
    "minecraft:horsearmorgold",
    "minecraft:horsearmordiamond",
    "minecraft:copper_horse_armor",
    "minecraft:netherite_horse_armor",
];

/// Accepted nautilus armor items
pub const NAUTILUS_ARMORS: &[&str] = &[
    "minecraft:copper_nautilus_armor",
    "minecraft:iron_nautilus_armor",
    "minecraft:golden_nautilus_armor",
    "minecraft:diamond_nautilus_armor",
    "minecraft:netherite_nautilus_armor",
];

/// Java mount screen open packet
#[derive(Debug, Clone)]
pub struct ClientboundMountScreenOpenPacket {
    /// Container ID
    pub container_id: i32,
    /// Entity ID of the mount
    pub entity_id: i32,
    /// Slot count
    pub slot_count: i32,
}

/// Translator for Java mount screen open packets
pub struct JavaMountScreenOpenTranslator;

impl PacketTranslator<ClientboundMountScreenOpenPacket> for JavaMountScreenOpenTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMountScreenOpenPacket) {
        // Get the mount entity from cache
        let entity = {
            let cache = session.entity_cache().read();
            cache.get_entity_by_java_id(packet.entity_id)
        };

        let entity = match entity {
            Some(e) => e,
            None => {
                tracing::warn!("Mount entity {} not found", packet.entity_id);
                return;
            }
        };

        let entity_type = match entity.java_entity_type() {
            Some(t) => t,
            None => {
                tracing::warn!(
                    "Mount entity {} has no Java entity type, treating as horse",
                    packet.entity_id
                );
                JavaEntityType::Horse
            }
        };
        let geyser_id = entity.geyser_id();
        let is_chested = entity.base().get_flag(EntityFlag::Chested);
        let nametag = entity.base().nametag();

        // Build UpdateEquipPacket for Bedrock
        // This tells Bedrock which items can go in which slots (saddle, armor, carpet)

        // Since 1.20.5, the armor slot is not included in the container size,
        // but everything is still indexed the same.
        let mut slot_count = 2; // Don't depend on slot count sent from server

        // Build slots configuration based on entity type
        let mut slots: Vec<nbtx::Value> = Vec::new();

        match entity_type {
            JavaEntityType::Llama | JavaEntityType::TraderLlama => {
                // Llama: carpet slot + chest slots if chested
                slots.push(build_carpet_slot());
                if is_chested {
                    // Llama strength determines chest size (strength * 3)
                    // Default strength is 3, so we use 9 slots
                    slot_count += 9;
                }
            }
            JavaEntityType::Donkey | JavaEntityType::Mule => {
                // Donkey/Mule: saddle slot + 15 chest slots if chested
                slots.push(build_saddle_slot());
                if is_chested {
                    slot_count += 15;
                }
            }
            JavaEntityType::Camel => {
                // Camel: saddle slot + 15 chest slots if chested
                slots.push(build_saddle_slot());
                if is_chested {
                    slot_count += 15;
                }
            }
            JavaEntityType::SkeletonHorse | JavaEntityType::ZombieHorse => {
                // Skeleton/Zombie Horse: saddle slot only (no armor)
                slots.push(build_saddle_slot());
            }
            // Nautilus mounts (snapshot/future feature) have different armor slots.
            // See org/geysermc/geyser/entity/type/living/animal/nautilus/
            // JavaEntityType::Nautilus | JavaEntityType::ZombieNautilus => {
            //     slots.push(build_saddle_slot());
            //     slots.push(build_nautilus_armor_slot());
            // }
            _ => {
                // Regular horse: saddle slot + armor slot
                slots.push(build_saddle_slot());
                slots.push(build_horse_armor_slot());
            }
        }

        // Build root NBT compound
        let mut data_tags = HashMap::new();
        data_tags.insert("slots".to_string(), nbtx::Value::List(slots));

        // Serialize NBT to bytes
        let root_nbt = nbtx::Value::Compound(data_tags);
        let tag_bytes = match nbtx::to_net_bytes(&root_nbt) {
            Ok(bytes) => bytes,
            Err(e) => {
                tracing::error!("Failed to serialize mount equip NBT: {}", e);
                return;
            }
        };

        // Send UpdateEquipPacket
        let update_equip = UpdateEquipPacket {
            window_id: packet.container_id as u8,
            window_type: 12, // ContainerType::HORSE
            size: slot_count,
            unique_entity_id: geyser_id as i64,
            tag: tag_bytes,
        };
        session.send_packet(&update_equip);

        // Create and open the container inventory
        // This uses the same inventory translator as donkey/llama based on entity type
        tracing::debug!(
            "Opening mount inventory for {} (entity {}) with {} slots",
            nametag,
            packet.entity_id,
            slot_count
        );
    }
}

/// Build NBT for saddle slot (slot 0)
fn build_saddle_slot() -> nbtx::Value {
    let mut slot = HashMap::new();

    // Accepted items
    let mut saddle_item = HashMap::new();
    saddle_item.insert("Aux".to_string(), nbtx::Value::Short(i16::MAX));
    saddle_item.insert("Name".to_string(), nbtx::Value::String("minecraft:saddle".to_string()));

    let accepted = vec![nbtx::Value::Compound({
        let mut m = HashMap::new();
        m.insert("slotItem".to_string(), nbtx::Value::Compound(saddle_item.clone()));
        m
    })];

    slot.insert("acceptedItems".to_string(), nbtx::Value::List(accepted));
    slot.insert("item".to_string(), nbtx::Value::Compound(saddle_item));
    slot.insert("slotNumber".to_string(), nbtx::Value::Int(0));

    nbtx::Value::Compound(slot)
}

/// Build NBT for carpet slot (slot 1) - for llamas
fn build_carpet_slot() -> nbtx::Value {
    let mut slot = HashMap::new();

    // Accepted items
    let mut carpet_item = HashMap::new();
    carpet_item.insert("Aux".to_string(), nbtx::Value::Short(i16::MAX));
    carpet_item.insert("Name".to_string(), nbtx::Value::String("minecraft:carpet".to_string()));

    let accepted = vec![nbtx::Value::Compound({
        let mut m = HashMap::new();
        m.insert("slotItem".to_string(), nbtx::Value::Compound(carpet_item.clone()));
        m
    })];

    slot.insert("acceptedItems".to_string(), nbtx::Value::List(accepted));
    slot.insert("item".to_string(), nbtx::Value::Compound(carpet_item));
    slot.insert("slotNumber".to_string(), nbtx::Value::Int(1));

    nbtx::Value::Compound(slot)
}

/// Build NBT for horse armor slot (slot 1)
fn build_horse_armor_slot() -> nbtx::Value {
    let mut slot = HashMap::new();

    // Build accepted armors list
    let accepted: Vec<nbtx::Value> = HORSE_ARMORS
        .iter()
        .map(|&identifier| {
            let mut item = HashMap::new();
            item.insert("Aux".to_string(), nbtx::Value::Short(i16::MAX));
            item.insert("Name".to_string(), nbtx::Value::String(identifier.to_string()));

            let mut wrapper = HashMap::new();
            wrapper.insert("slotItem".to_string(), nbtx::Value::Compound(item));
            nbtx::Value::Compound(wrapper)
        })
        .collect();

    // Default item display
    let mut armor_item = HashMap::new();
    armor_item.insert("Aux".to_string(), nbtx::Value::Short(i16::MAX));
    armor_item.insert("Name".to_string(), nbtx::Value::String("minecraft:horsearmoriron".to_string()));

    slot.insert("acceptedItems".to_string(), nbtx::Value::List(accepted));
    slot.insert("item".to_string(), nbtx::Value::Compound(armor_item));
    slot.insert("slotNumber".to_string(), nbtx::Value::Int(1));

    nbtx::Value::Compound(slot)
}

impl JavaMountScreenOpenTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaMountScreenOpenTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundMountScreenOpenPacket {
            container_id: 1,
            entity_id: 123,
            slot_count: 2,
        };
        assert_eq!(packet.entity_id, 123);
    }
}
