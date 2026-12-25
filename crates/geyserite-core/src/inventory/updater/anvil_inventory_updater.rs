//! Anvil repair/merge/enchant level-cost calculation and repair-cost NBT patching.
//!
//! Ported from: org/geysermc/geyser/inventory/updater/AnvilInventoryUpdater.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/updater/AnvilInventoryUpdater.java

/// The maximum level cost Bedrock will display - Java items can still exceed this to rename.
///
/// Ported from: `AnvilInventoryUpdater.MAX_LEVEL_COST`.
pub const MAX_LEVEL_COST: i32 = 40;

/// Calculates the levels needed to repair `input` with `material` copies of its repair
/// material (e.g. iron_sword + iron_ingot).
///
/// `damage`/`material_amount` come from the input/material item stacks; `default_max_damage`
/// is `input`'s *item type* default max damage (`Item.defaultMaxDamage()`), not the stack's own
/// (possibly datapack-patched) `max_damage()` - Java always uses the type default here.
///
/// Returns the number of levels needed, or `-1` if there is no damage to repair.
///
/// Ported from: `AnvilInventoryUpdater.calcRepairLevelCost(GeyserItemStack, GeyserItemStack)`.
pub fn calc_repair_level_cost(damage: i32, material_amount: i32, default_max_damage: i32) -> i32 {
    let mut new_damage = damage;
    let mut unit_repair = new_damage.min(default_max_damage / 4);
    if unit_repair <= 0 {
        return -1;
    }
    for i in 0..material_amount {
        new_damage -= unit_repair;
        unit_repair = new_damage.min(default_max_damage / 4);
        if unit_repair <= 0 {
            return i + 1;
        }
    }
    material_amount
}

/// Calculates the level cost for repairing an item by combining two of the same item.
///
/// `input_damage`/`material_damage` are the two stacks' current damage; `material_default_max_damage`
/// is the *material* item's type default max damage.
///
/// Ported from: `AnvilInventoryUpdater.calcMergeRepairCost(GeyserItemStack, GeyserItemStack)`.
pub fn calc_merge_repair_cost(
    input_damage: i32,
    material_damage: i32,
    material_default_max_damage: i32,
) -> i32 {
    // If the material item is damaged 112% or more, then the input item will not be repaired.
    if input_damage > 0 && material_damage < (material_default_max_damage * 112 / 100) {
        2
    } else {
        0
    }
}

/// Whether `item_stack` is `minecraft:enchanted_book`.
///
/// Ported from: `AnvilInventoryUpdater.isEnchantedBook(GeyserItemStack)` (`itemStack.is(Items.ENCHANTED_BOOK)`).
fn is_enchanted_book(
    session: &crate::session::GeyserSession,
    item_stack: &crate::inventory::GeyserItemStack,
) -> bool {
    session
        .item_mappings()
        .get_mapping(item_stack.java_id())
        .is_some_and(|mapping| mapping.java_identifier == "minecraft:enchanted_book")
}

/// Reads `item_stack`'s enchantments (`STORED_ENCHANTMENTS` for enchanted books,
/// `ENCHANTMENTS` otherwise) into a map of enchantment registry ID to level. Unknown
/// enchantment IDs are silently dropped, matching Java's `if (enchantment == null) continue`.
///
/// Ported from: `AnvilInventoryUpdater.getEnchantments(GeyserSession, GeyserItemStack)`. Keyed by
/// registry ID rather than the resolved `Enchantment` object itself (which this port's
/// `Enchantment` doesn't implement `Hash`/`Eq` for, unlike Java's) - the ID uniquely identifies
/// an enchantment within a session either way.
fn get_enchantments(
    session: &crate::session::GeyserSession,
    item_stack: &crate::inventory::GeyserItemStack,
) -> std::collections::HashMap<i32, i32> {
    use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};

    let Some(java_identifier) = session
        .item_mappings()
        .get_mapping(item_stack.java_id())
        .map(|mapping| mapping.java_identifier.clone())
    else {
        return std::collections::HashMap::new();
    };

    let component_type = if is_enchanted_book(session, item_stack) {
        DataComponentType::StoredEnchantments
    } else {
        DataComponentType::Enchantments
    };

    let component_cache = session.component_cache().read();
    match item_stack.get_component(&java_identifier, &component_cache, component_type) {
        Some(DataComponentValue::Enchantments(enchantments)) => {
            let registry_cache = session.registry_cache().read();
            enchantments
                .enchantments
                .iter()
                .filter(|entry| registry_cache.enchantment_by_id(entry.id).is_some())
                .map(|entry| (entry.id, entry.level))
                .collect()
        }
        _ => std::collections::HashMap::new(),
    }
}

/// Calculates the levels needed for combining the enchantments of two items.
///
/// `bedrock` is `true` to count enchantments like Bedrock (exclusive-set conflicts silently
/// drop the conflicting enchantment and only count level *deltas*), `false` to count like Java
/// (conflicts still apply but add 1 level to the cost each, and the full new level counts, not
/// just the delta - also lets creative-mode players ignore supported-item/conflict
/// restrictions).
///
/// Returns the number of levels needed, or `-1` if no enchantments could be applied at all.
///
/// Ported from: `AnvilInventoryUpdater.calcMergeEnchantmentCost(GeyserSession, GeyserItemStack, GeyserItemStack, boolean)`.
pub fn calc_merge_enchantment_cost(
    session: &crate::session::GeyserSession,
    input: &crate::inventory::GeyserItemStack,
    material: &crate::inventory::GeyserItemStack,
    bedrock: bool,
) -> i32 {
    use crate::inventory::BedrockEnchantment;

    let mut has_compatible = false;
    let mut combined_enchantments = get_enchantments(session, input);
    let mut cost = 0;

    let material_enchantments = get_enchantments(session, material);
    // Iterate in a stable order (sorted by ID) so the result is deterministic - Java's
    // Object2IntOpenHashMap iteration order is insertion order, which for a component-decoded
    // map matches ascending registry ID order in practice for this port's decoder too.
    let mut material_entries: Vec<(i32, i32)> = material_enchantments.into_iter().collect();
    material_entries.sort_by_key(|&(id, _)| id);

    for (enchantment_id, level) in material_entries {
        let registry_cache = session.registry_cache().read();
        let Some(enchantment) = registry_cache.enchantment_by_id(enchantment_id) else {
            continue;
        };

        let mut can_apply = is_enchanted_book(session, input)
            || enchantment
                .supported_items()
                .contains_id(session.tag_cache(), input.java_id());

        let incompatible_ids = enchantment
            .exclusive_set()
            .resolve_raw(session.tag_cache())
            .unwrap_or_default();
        for incompatible_id in incompatible_ids {
            if incompatible_id != enchantment_id && combined_enchantments.contains_key(&incompatible_id) {
                can_apply = false;
                if !bedrock {
                    cost += 1;
                }
            }
        }

        if can_apply || (!bedrock && session.game_mode() == geyserite_protocol_java::packets::common::GameMode::Creative as u32) {
            let current_level = *combined_enchantments.get(&enchantment_id).unwrap_or(&0);
            let mut new_level = level;
            if new_level == current_level {
                new_level += 1;
            }
            new_level = new_level.max(current_level);
            if new_level > enchantment.max_level() {
                new_level = enchantment.max_level();
            }
            combined_enchantments.insert(enchantment_id, new_level);

            let mut rarity_multiplier = enchantment.anvil_cost();
            if is_enchanted_book(session, material) && rarity_multiplier > 1 {
                rarity_multiplier /= 2;
            }
            if bedrock {
                if new_level > current_level {
                    has_compatible = true;
                }
                if enchantment.bedrock_enchantment() == Some(BedrockEnchantment::Impaling) {
                    rarity_multiplier /= 2;
                } else if enchantment.bedrock_enchantment().is_none() {
                    rarity_multiplier = 0;
                }
                cost += rarity_multiplier * (new_level - current_level);
            } else {
                has_compatible = true;
                cost += rarity_multiplier * new_level;
            }
        }
    }

    if !has_compatible {
        -1
    } else {
        cost
    }
}

/// Whether `input` and `material` are being combined (as opposed to `material` being used to
/// repair `input`'s durability) - an enchanted book always combines (its enchantments merge into
/// `input`); otherwise the two items must be the same damageable item type.
///
/// Ported from: `AnvilInventoryUpdater.isCombining(GeyserItemStack, GeyserItemStack)`.
pub fn is_combining(
    session: &crate::session::GeyserSession,
    input: &crate::inventory::GeyserItemStack,
    material: &crate::inventory::GeyserItemStack,
) -> bool {
    is_enchanted_book(session, material) || (input.is_same_item(material) && input.is_damageable())
}

/// Whether `material` can repair `input`'s durability, per `input`'s `REPAIRABLE` component
/// (absent means `input` can't be repaired by anything).
///
/// Ported from: `AnvilInventoryUpdater.isRepairing(GeyserItemStack, GeyserItemStack, GeyserSession)`.
/// `REPAIRABLE`'s `HolderSet` is the raw MCPL wire type (tag name or direct network IDs) here,
/// not this port's richer `GeyserHolderSet<T>` - resolved directly against `TagCache` since
/// `HolderSet::Direct` already carries network IDs, needing no ID-mapper.
pub fn is_repairing(
    session: &crate::session::GeyserSession,
    input: &crate::inventory::GeyserItemStack,
    material: &crate::inventory::GeyserItemStack,
) -> bool {
    use geyserite_protocol_java::data::{DataComponentType, DataComponentValue, HolderSet};

    let Some(java_identifier) = session
        .item_mappings()
        .get_mapping(input.java_id())
        .map(|mapping| mapping.java_identifier.clone())
    else {
        return false;
    };

    let component_cache = session.component_cache().read();
    let Some(DataComponentValue::HolderSet(repairable)) =
        input.get_component(&java_identifier, &component_cache, DataComponentType::Repairable)
    else {
        return false;
    };

    match repairable {
        HolderSet::Direct(ids) => ids.contains(&material.java_id()),
        HolderSet::Tag(tag_name) => {
            let registry_key = geyserite_protocol_java::data::ResourceKey::minecraft("item");
            let tag_key = geyserite_protocol_java::data::ResourceKey::parse(&tag_name);
            session
                .tag_cache()
                .is_in_tag(&registry_key, &tag_key, material.java_id())
        }
    }
}

/// Whether the anvil result differs in name from the input, i.e. a rename is being applied.
///
/// This should really always check the name field, but that requires the localized name of the
/// item, which can change depending on NBT and Minecraft Edition (matches Java's own comment).
///
/// Ported from: `AnvilInventoryUpdater.isRenaming(GeyserSession, AnvilContainer, boolean)`.
pub fn is_renaming(
    session: &crate::session::GeyserSession,
    inventory: &crate::inventory::Inventory,
    bedrock: bool,
) -> bool {
    let result = inventory.get_item(2);
    if result.is_empty() {
        return false;
    }

    let original_name = inventory.get_item(0).custom_name();
    if bedrock {
        let rename_text = inventory.anvil_rename_text();
        if let (Some(original), Some(new_name)) = (original_name, rename_text.as_deref()) {
            // Check text and formatting.
            let legacy_original_name = crate::translator::text::convert_message(original, &session.locale());
            return legacy_original_name != new_name;
        }
    }
    original_name != result.custom_name()
}

/// The item TYPE's default max damage (`Item.defaultMaxDamage()`), unpatched by any per-stack
/// component override - used by `calc_repair_level_cost`/`calc_merge_repair_cost`, which must
/// use the type default even when the stack itself has a custom `MAX_DAMAGE` patch.
fn default_max_damage_for(item_stack: &crate::inventory::GeyserItemStack, session: &crate::session::GeyserSession) -> i32 {
    use geyserite_protocol_java::data::DataComponentType;

    session
        .item_mappings()
        .get_mapping(item_stack.java_id())
        .and_then(|mapping| {
            crate::registry::populator::data_component_registry_populator::default_components_for_item(
                &mapping.java_identifier,
            )
        })
        .and_then(|components| components.get_int(DataComponentType::MaxDamage))
        .unwrap_or(0)
}

/// Calculates the number of XP levels needed to combine/repair/rename the anvil's input and
/// material items, or `-1` if the operation isn't possible at all.
///
/// `bedrock` is `true` to count enchantments like Bedrock does (see `calc_merge_enchantment_cost`).
///
/// Ported from: `AnvilInventoryUpdater.calcLevelCost(GeyserSession, AnvilContainer, boolean)`.
pub fn calc_level_cost(
    session: &crate::session::GeyserSession,
    inventory: &crate::inventory::Inventory,
    bedrock: bool,
) -> i32 {
    let input = inventory.get_item(0);
    let material = inventory.get_item(1);

    if input.is_empty() {
        return 0;
    }

    let mut total_repair_cost = input.repair_cost();
    let mut cost = 0;

    if !material.is_empty() {
        total_repair_cost += material.repair_cost();

        if is_combining(session, input, material) {
            if input.is_damageable() && input.is_same_item(material) {
                cost += calc_merge_repair_cost(
                    input.damage(),
                    material.damage(),
                    default_max_damage_for(material, session),
                );
            }

            let enchantment_level_cost = calc_merge_enchantment_cost(session, input, material, bedrock);
            if enchantment_level_cost != -1 {
                cost += enchantment_level_cost;
            } else if cost == 0 {
                // Can't repair or merge enchantments.
                return -1;
            }
        } else if input.is_damageable() && is_repairing(session, input, material) {
            cost = calc_repair_level_cost(
                input.damage(),
                material.amount(),
                default_max_damage_for(input, session),
            );
            if cost == -1 {
                // No damage to repair.
                return -1;
            }
        } else {
            return -1;
        }
    }

    let mut total_cost = total_repair_cost + cost;
    if is_renaming(session, inventory, bedrock) {
        total_cost += 1;
        if cost == 0 && total_cost >= MAX_LEVEL_COST {
            // Items can still be renamed when the level cost for renaming exceeds 40.
            total_cost = MAX_LEVEL_COST - 1;
        }
    }
    total_cost
}

/// Updates change-detection state ahead of a repair-cost recalculation, and resets Bedrock's rename
/// field when the input item changes (Java sends a `ServerboundRenameItemPacket` with the plain
/// original name; Bedrock clears its own rename text on an input-slot change without a
/// corresponding `FilterTextPacket`).
///
/// Ported from: `AnvilInventoryUpdater.updateInventoryState(GeyserSession, AnvilContainer)`.
pub fn update_inventory_state(session: &crate::session::GeyserSession, inventory: &crate::inventory::Inventory) {
    use crate::translator::text::convert_component_to_plain_text;

    let input = inventory.get_item(0);
    if *input != inventory.anvil_last_input() {
        inventory.set_anvil_last_input(input.clone());
        inventory.set_anvil_use_java_level_cost(false);

        // Changing the item in the input slot resets the name field on Bedrock, but does not
        // result in a FilterTextPacket.
        let original_name = input
            .custom_name()
            .map(|name| convert_component_to_plain_text(name, &session.locale()))
            .unwrap_or_default();
        session.send_rename_item(&original_name);

        inventory.set_anvil_rename_text(None);
    }

    let material = inventory.get_item(1);
    if *material != inventory.anvil_last_material() {
        inventory.set_anvil_last_material(material.clone());
        inventory.set_anvil_use_java_level_cost(false);
    }
}

/// The Java slot whose repair cost should be hijacked to correct the level-cost display.
///
/// Ported from: `AnvilInventoryUpdater.getTargetSlot(AnvilContainer, GeyserSession)`.
pub fn get_target_slot(session: &crate::session::GeyserSession, inventory: &crate::inventory::Inventory) -> i32 {
    let input = inventory.get_item(0);
    let material = inventory.get_item(1);

    if !material.is_empty() {
        if !input.is_empty() && is_repairing(session, input, material) {
            // Changing the repair cost on the material item makes it non-stackable.
            return 0;
        }
        // Prefer changing the material item because it does not reset the name field.
        return 1;
    }
    0
}

/// Patches an outgoing `ItemData`'s `RepairCost` NBT tag so the displayed level cost matches
/// what Java actually computed, correcting for any difference between Java's and Bedrock's
/// enchantment-combination rules.
///
/// Ported from: `AnvilInventoryUpdater.hijackRepairCost(GeyserSession, AnvilContainer, ItemData)`.
pub fn hijack_repair_cost(
    session: &crate::session::GeyserSession,
    inventory: &crate::inventory::Inventory,
    item_data: bedrock_protocol_rs::packet::ItemData,
) -> bedrock_protocol_rs::packet::ItemData {
    if item_data.is_air() {
        return item_data;
    }

    let mut new_repair_cost = if inventory.anvil_use_java_level_cost() {
        inventory.anvil_java_level_cost()
    } else {
        // Did not receive a ServerWindowPropertyPacket with the level cost.
        calc_level_cost(session, inventory, false)
    };

    let bedrock_level_cost = calc_level_cost(session, inventory, true);
    if bedrock_level_cost == -1 {
        // Bedrock is unable to combine/repair the items.
        return item_data;
    }

    new_repair_cost -= bedrock_level_cost;
    if new_repair_cost == 0 {
        // No change to the repair cost needed.
        return item_data;
    }

    let mut tag = if item_data.nbt_data.is_empty() {
        std::collections::HashMap::new()
    } else {
        let parsed: Result<nbtx::Value, _> = nbtx::from_le_bytes(&mut item_data.nbt_data.as_slice());
        match parsed {
            Ok(nbtx::Value::Compound(existing)) => {
                if let Some(nbtx::Value::Int(existing_cost)) = existing.get("RepairCost") {
                    new_repair_cost += existing_cost;
                }
                existing
            }
            _ => std::collections::HashMap::new(),
        }
    };
    tag.insert("RepairCost".to_string(), nbtx::Value::Int(new_repair_cost));

    let mut patched = item_data;
    match nbtx::to_le_bytes(&nbtx::Value::Compound(tag)) {
        Ok(bytes) => patched.nbt_data = bytes,
        Err(e) => tracing::warn!("Failed to serialize hijacked anvil RepairCost NBT: {}", e),
    }
    patched
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calc_repair_level_cost_returns_negative_one_when_undamaged() {
        assert_eq!(calc_repair_level_cost(0, 5, 100), -1);
    }

    #[test]
    fn calc_repair_level_cost_matches_hand_computed_iron_sword_example() {
        // Iron sword: default max damage 250, unit repair = min(damage, 250/4=62).
        // Damage 100: unit_repair = min(100, 62) = 62. After 1 material: newDamage = 38,
        // unit_repair = min(38, 62) = 38 (still > 0). After 2 materials: newDamage = 0,
        // unit_repair = min(0, 62) = 0 -> stop, returns i+1 = 2.
        assert_eq!(calc_repair_level_cost(100, 5, 250), 2);
    }

    #[test]
    fn calc_repair_level_cost_caps_at_material_amount_when_never_fully_repaired() {
        // Damage far exceeds what a single material item can repair.
        assert_eq!(calc_repair_level_cost(1_000_000, 3, 250), 3);
    }

    #[test]
    fn calc_merge_repair_cost_is_two_when_input_damaged_and_material_not_too_damaged() {
        // Material default max damage 250; 112% of 250 = 280. Material damage 100 < 280.
        assert_eq!(calc_merge_repair_cost(50, 100, 250), 2);
    }

    #[test]
    fn calc_merge_repair_cost_is_zero_when_input_undamaged() {
        assert_eq!(calc_merge_repair_cost(0, 100, 250), 0);
    }

    #[test]
    fn calc_merge_repair_cost_is_zero_when_material_damaged_112_percent_or_more() {
        // 112% of 250 = 280. Material damage >= 280 means material won't help.
        assert_eq!(calc_merge_repair_cost(50, 280, 250), 0);
    }

    #[tokio::test]
    async fn a_new_item_sends_its_name_as_plain_text() {
        use crate::inventory::{ContainerType, GeyserItemStack, Inventory};
        use geyserite_protocol_java::data::DataComponents;
        use geyserite_protocol_java::packets::serverbound::ServerboundRenameItemPacket;

        let session = crate::session::GeyserSession::for_test().await;
        let mut components = DataComponents::new();
        components.set_custom_name(
            r#"{"text":"Old ","color":"red","extra":["Sword"]}"#.into(),
        );
        let mut inventory = Inventory::new(1, 3, Some(ContainerType::Anvil));
        inventory.set_item(0, GeyserItemStack::with_data_components(1, 1, components));

        update_inventory_state(&session, &inventory);
        // Nothing changed, so nothing is sent
        update_inventory_state(&session, &inventory);

        let sent = session.sent_java_packets.lock();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, ServerboundRenameItemPacket::PACKET_ID);
        assert_eq!(&sent[0].1[..], b"\x09Old Sword");
    }
}
