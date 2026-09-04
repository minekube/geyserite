//! Java mount screen open translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaMountScreenOpenTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaMountScreenOpenTranslator.java
//!
//! Handles opening mount (horse, llama, camel, etc.) inventory screens.
//!
//! # Not through the `ContainerType`-keyed registry
//!
//! Unlike `JavaOpenScreenTranslator` (used for `ClientboundOpenScreenPacket`), Java's
//! `JavaMountScreenOpenTranslator` never looks anything up via
//! `InventoryTranslator.inventoryTranslator(ContainerType)` - the `INVENTORY_TRANSLATORS` static
//! registration table has no `HORSE` entry at all. Instead it always constructs the right
//! translator directly, keyed off the mount entity's Java type
//! (`LlamaInventoryTranslator`/`DonkeyInventoryTranslator`/`MountInventoryTranslator`), then opens
//! it directly. This file mirrors that: [`select_mount_translator_kind`] does the entity-type
//! dispatch, and `translate()` constructs+opens the resulting `Inventory` itself rather than
//! going through `translator/inventory/mod.rs::init_registry()`.

use std::collections::HashMap;
use std::sync::Arc;

use bedrock_protocol_rs::packet::UpdateEquipPacket;
use bedrock_protocol_rs::types::EntityDataValue;

use crate::entity::{Entity, EntityFlag, JavaEntityType};
use crate::inventory::Inventory;
use crate::session::GeyserSession;
use crate::translator::inventory::{
    DonkeyInventoryTranslator, InventoryTranslator, LlamaInventoryTranslator, MountInventoryTranslator,
};
use crate::translator::PacketTranslator;

/// Entity data type ID for llama strength (chest capacity = strength * 3).
///
/// Matches Java's `EntityDataTypes.STRENGTH`. Duplicated locally rather than imported because
/// `Arc<dyn Entity>` can't be downcast to the concrete `LlamaEntity` without extra `Any`
/// plumbing (same limitation documented on `InventoryTranslator::is_smithing` and
/// `translator/inventory/mod.rs`'s registry-wiring tests) - reading it generically via
/// `EntityBase::get_entity_data`, the same generic metadata map `LlamaEntity::set_strength`
/// writes into, avoids needing that downcast.
const ENTITY_DATA_STRENGTH: u32 = 27;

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

/// Which `InventoryTranslator` class Java selects for a given mount entity type.
///
/// Ported from the `entity instanceof X` chain in
/// `JavaMountScreenOpenTranslator#translate`:
/// - `LlamaEntity` (includes `TraderLlamaEntity`) -> `LlamaInventoryTranslator`
/// - `ChestedHorseEntity` (donkey/mule) -> `DonkeyInventoryTranslator`
/// - `CamelEntity` -> `DonkeyInventoryTranslator` too ("The camel has an invisible armor slot
///   and needs special handling, same as the donkey" - Java's own comment)
/// - everything else (regular horse, skeleton horse, zombie horse, nautilus, ...) ->
///   `MountInventoryTranslator`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MountTranslatorKind {
    Llama,
    Donkey,
    Mount,
}

fn select_mount_translator_kind(entity_type: JavaEntityType) -> MountTranslatorKind {
    match entity_type {
        JavaEntityType::Llama | JavaEntityType::TraderLlama => MountTranslatorKind::Llama,
        JavaEntityType::Donkey | JavaEntityType::Mule | JavaEntityType::Camel => MountTranslatorKind::Donkey,
        _ => MountTranslatorKind::Mount,
    }
}

/// Compute the combined Java slot count (2 equipment slots - saddle/armor or saddle/carpet -
/// plus chest slots if the mount currently has a chest equipped).
///
/// Ported from: the `slotCount` mutations in `JavaMountScreenOpenTranslator#translate`'s
/// `entity instanceof X` chain. `llama_strength` is only consulted for `Llama`/`TraderLlama`
/// (matches Java's `llamaEntity.getStrength() * 3` - strength ranges 1-5, so chest capacity
/// ranges 3-15); donkeys/mules/camels always add a fixed 15 when chested.
fn mount_slot_count(entity_type: JavaEntityType, is_chested: bool, llama_strength: i32) -> i32 {
    // Since 1.20.5, the armor slot is not included in the container size, but everything is
    // still indexed the same - matches Java's comment above `int slotCount = 2`.
    let mut slot_count = 2;
    if !is_chested {
        return slot_count;
    }
    match entity_type {
        JavaEntityType::Llama | JavaEntityType::TraderLlama => slot_count += llama_strength * 3,
        JavaEntityType::Donkey | JavaEntityType::Mule | JavaEntityType::Camel => slot_count += 15,
        // Regular/skeleton/zombie horses (and anything else falling into `MountInventoryTranslator`)
        // never carry a chest, matching Java: no `slotCount` mutation in that `else` branch.
        _ => {}
    }
    slot_count
}

/// Build the Bedrock `UpdateEquipPacket` equipment-slot NBT list for a mount entity type.
///
/// Ported from the `slots.add(...)` calls in the same `entity instanceof X` chain
/// `select_mount_translator_kind`/`mount_slot_count` are ported from.
fn build_mount_equip_slots(entity_type: JavaEntityType) -> Vec<nbtx::Value> {
    match entity_type {
        JavaEntityType::Llama | JavaEntityType::TraderLlama => vec![build_carpet_slot()],
        JavaEntityType::Donkey | JavaEntityType::Mule | JavaEntityType::Camel => vec![build_saddle_slot()],
        JavaEntityType::SkeletonHorse => vec![build_saddle_slot()],
        // Nautilus mounts (snapshot/future feature) have different armor slots - not yet a
        // `JavaEntityType` variant in this codebase.
        // See org/geysermc/geyser/entity/type/living/animal/nautilus/
        _ => vec![build_saddle_slot(), build_horse_armor_slot()],
    }
}

/// Get a llama's current strength (1-5, chest capacity = strength * 3), defaulting to 1 to
/// match Java's `LlamaEntity`'s `private int strength = 1` field default (before any
/// `ClientboundSetEntityDataPacket` has updated it via `LlamaEntity#setStrength`, which
/// constrains it to 1-5).
fn llama_strength(entity: &dyn Entity) -> i32 {
    match entity.base().get_entity_data(ENTITY_DATA_STRENGTH) {
        Some(EntityDataValue::Int(strength)) => strength,
        _ => 1,
    }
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
        let slot_count = mount_slot_count(entity_type, is_chested, llama_strength(entity.as_ref()));
        let slots = build_mount_equip_slots(entity_type);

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

        // Create and open the container inventory, using the same `InventoryTranslator` variant
        // Java selects based on entity type. Matches Java:
        //   Container container = new Container(session, entity.getNametag(),
        //       packet.getContainerId(), slotCount, null);
        //   InventoryUtils.openInventory(new InventoryHolder<>(session, container, inventoryTranslator));
        // Bypasses the `ContainerType`-keyed `InventoryTranslatorRegistry` entirely (see this
        // file's module doc comment) and constructs the `Inventory` directly rather than via
        // `translator.create_inventory(...)`, matching Java's direct `new Container(...)` call.
        let inventory_translator: Arc<dyn InventoryTranslator> = match select_mount_translator_kind(entity_type) {
            MountTranslatorKind::Llama => Arc::new(LlamaInventoryTranslator::llama(slot_count as usize)),
            MountTranslatorKind::Donkey => Arc::new(DonkeyInventoryTranslator::donkey(slot_count as usize)),
            MountTranslatorKind::Mount => Arc::new(MountInventoryTranslator::new(slot_count as usize)),
        };
        let inventory = Inventory::with_title(packet.container_id, slot_count as usize, None, nametag.clone());

        session.open_new_inventory(inventory, inventory_translator);
        // Matches Java's `InventoryUtils.openAndUpdateInventory` (`openInventory()` +
        // `updateInventory()`) - `session.open_new_inventory` only does the equivalent of
        // `openInventory()` (prepare + open), so the initial content sync still needs to be
        // triggered explicitly here. The mount's own chest/equipment contents typically arrive
        // moments later via a `ClientboundContainerSetContentPacket` for this same container id
        // (handled generically by `container_set_content.rs`), same as in Java.
        if let Some(holder) = session.open_inventory().as_ref() {
            holder.update_inventory(session);
        }

        log_mount_inventory_opened(packet.entity_id, nametag.len(), slot_count);
    }
}

pub(crate) fn log_mount_inventory_opened(entity_id: i32, nametag_len: usize, slot_count: i32) {
    tracing::debug!("Opened mount inventory entity_id={entity_id} nametag_len={nametag_len} slot_count={slot_count}");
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

    // ==================== select_mount_translator_kind (the audited "never opens a container" bug) ====================
    //
    // Matches Java's `JavaMountScreenOpenTranslator#translate` entity-type dispatch: this is the
    // decision that was previously entirely missing (the translator never constructed any
    // `InventoryTranslator` at all, so no `Container`/`InventoryHolder` was ever opened).

    #[test]
    fn llama_and_trader_llama_select_llama_translator() {
        assert_eq!(
            select_mount_translator_kind(JavaEntityType::Llama),
            MountTranslatorKind::Llama
        );
        assert_eq!(
            select_mount_translator_kind(JavaEntityType::TraderLlama),
            MountTranslatorKind::Llama
        );
    }

    #[test]
    fn donkey_mule_and_camel_select_donkey_translator() {
        // Matches Java's comment: "The camel has an invisible armor slot and needs special
        // handling, same as the donkey" - camels reuse DonkeyInventoryTranslator, not a
        // dedicated translator.
        assert_eq!(
            select_mount_translator_kind(JavaEntityType::Donkey),
            MountTranslatorKind::Donkey
        );
        assert_eq!(
            select_mount_translator_kind(JavaEntityType::Mule),
            MountTranslatorKind::Donkey
        );
        assert_eq!(
            select_mount_translator_kind(JavaEntityType::Camel),
            MountTranslatorKind::Donkey
        );
    }

    #[test]
    fn regular_and_undead_horses_select_mount_translator() {
        assert_eq!(
            select_mount_translator_kind(JavaEntityType::Horse),
            MountTranslatorKind::Mount
        );
        assert_eq!(
            select_mount_translator_kind(JavaEntityType::SkeletonHorse),
            MountTranslatorKind::Mount
        );
        assert_eq!(
            select_mount_translator_kind(JavaEntityType::ZombieHorse),
            MountTranslatorKind::Mount
        );
    }

    // ==================== mount_slot_count ====================

    #[test]
    fn unchested_mounts_always_report_2_slots() {
        for entity_type in [
            JavaEntityType::Horse,
            JavaEntityType::Llama,
            JavaEntityType::Donkey,
            JavaEntityType::Camel,
            JavaEntityType::SkeletonHorse,
        ] {
            assert_eq!(mount_slot_count(entity_type, false, 1), 2, "{entity_type:?}");
        }
    }

    #[test]
    fn chested_llama_scales_with_strength() {
        // Matches Java: `slotCount += llamaEntity.getStrength() * 3`. Default strength 1 -> 3
        // chest slots (5 total); max strength 5 -> 15 chest slots (17 total).
        assert_eq!(mount_slot_count(JavaEntityType::Llama, true, 1), 2 + 3);
        assert_eq!(mount_slot_count(JavaEntityType::Llama, true, 5), 2 + 15);
        assert_eq!(mount_slot_count(JavaEntityType::TraderLlama, true, 3), 2 + 9);
    }

    #[test]
    fn chested_donkey_mule_and_camel_always_add_15() {
        assert_eq!(mount_slot_count(JavaEntityType::Donkey, true, 1), 2 + 15);
        assert_eq!(mount_slot_count(JavaEntityType::Mule, true, 1), 2 + 15);
        assert_eq!(mount_slot_count(JavaEntityType::Camel, true, 1), 2 + 15);
    }

    #[test]
    fn regular_horses_ignore_chested_flag() {
        // Regular/skeleton/zombie horses can never have a chest in vanilla, and Java's `else`
        // branch never mutates `slotCount` - this just documents that `is_chested=true` for one
        // is a no-op rather than a crash/incorrect size.
        assert_eq!(mount_slot_count(JavaEntityType::Horse, true, 1), 2);
    }

    // ==================== build_mount_equip_slots ====================

    #[test]
    fn llama_gets_one_equip_slot_carpet_only() {
        assert_eq!(build_mount_equip_slots(JavaEntityType::Llama).len(), 1);
    }

    #[test]
    fn donkey_mule_camel_and_skeleton_horses_get_one_equip_slot_saddle_only() {
        for entity_type in [
            JavaEntityType::Donkey,
            JavaEntityType::Mule,
            JavaEntityType::Camel,
            JavaEntityType::SkeletonHorse,
        ] {
            assert_eq!(build_mount_equip_slots(entity_type).len(), 1, "{entity_type:?}");
        }
    }

    #[test]
    fn regular_horse_gets_two_equip_slots_saddle_and_armor() {
        assert_eq!(build_mount_equip_slots(JavaEntityType::Horse).len(), 2);
        assert_eq!(build_mount_equip_slots(JavaEntityType::ZombieHorse).len(), 2);
    }
}
