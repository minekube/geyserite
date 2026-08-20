//! Converts compact [`SlotDisplay`] recipe descriptions built from *live* inventory contents
//! into Bedrock wire-format ingredient/output descriptors.
//!
//! Ported from: org/geysermc/geyser/inventory/recipe/RecipeUtil.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/recipe/RecipeUtil.java
//!
//! This is used by [`GeyserShapedRecipe::as_recipe_data`](super::recipe::GeyserShapedRecipe::as_recipe_data),
//! [`GeyserShapelessRecipe::as_recipe_data`](super::recipe::GeyserShapelessRecipe::as_recipe_data), and
//! [`GeyserSmithingRecipe::as_recipe_data`](super::recipe::GeyserSmithingRecipe::as_recipe_data) - all three
//! only ever get constructed from a player's *live* crafting-grid/smithing-table contents (see
//! `translator/protocol/java/inventory/container_set_slot.rs`), so every `SlotDisplay` this module
//! sees resolves to exactly one concrete item (from [`GeyserItemStack::as_ingredient`]), never a
//! composite/tag with multiple candidates from an actual server-declared recipe.
//!
//! This is functionally separate from `translator/protocol/java/recipe_book_add.rs` /
//! `update_recipes.rs`, which translate the *static* recipe book (declared recipes, operating on
//! raw Java item IDs) straight into Bedrock recipes without going through this `SlotDisplay`-based
//! path - matching upstream Java, where `JavaRecipeBookAddTranslator`/`JavaUpdateRecipesTranslator`
//! and this module's callers are also two independent (if similar) translation pipelines.
//!
//! ## Known simplification vs. Java
//!
//! Like `recipe_book_add.rs`, [`translate_to_input`]'s [`SlotDisplay::Composite`] and
//! [`SlotDisplay::Tag`] branches always fall back to expanding into multiple concrete
//! `DefaultDescriptor`s instead of trying to collapse them into a single Bedrock `ItemTagDescriptor`
//! (Java's `RecipeUtil.lookupBedrockTag`, which needs a ported `Registries.TAGS` per-Bedrock-version
//! tag registry Geyserite doesn't have yet). Functionally correct, just less compact - and, as with
//! `recipe_book_add.rs`, unreachable in practice for this module's actual callers since a live
//! `GeyserItemStack::as_ingredient()` never produces a `Composite` or `Tag` `SlotDisplay` (those only
//! come from server-declared recipe ingredient trees, which this module never receives).

use bedrock_protocol_rs::packet::{ItemDescriptor, ItemDescriptorWithCount};

use crate::inventory::item_stack::GeyserItemStack;
use crate::inventory::recipe::SlotDisplay;
use crate::session::GeyserSession;
use crate::session::cache::tag_cache::registry as tag_registry;
use crate::translator::item::{BedrockItemData, ItemTranslator};
use geyserite_protocol_java::data::ResourceKey;

/// Port of `RecipeUtil.translateToInput`.
///
/// Returns `None` for a slot display type this function doesn't recognize (matches Java logging
/// a warning and returning `null`).
pub fn translate_to_input(
    session: &GeyserSession,
    slot_display: &SlotDisplay,
) -> Option<Vec<ItemDescriptorWithCount>> {
    match slot_display {
        SlotDisplay::Empty => Some(vec![ItemDescriptorWithCount::empty()]),
        SlotDisplay::Composite(contents) => {
            if contents.len() == 1 {
                return translate_to_input(session, &contents[0]);
            }
            // See module doc "Known simplification": always falls back to per-item expansion,
            // matching Java's `fallbackCompositeMapping` (the tag-lookup fast path is skipped).
            let mut result = Vec::new();
            for sub in contents {
                if let Some(translated) = translate_to_input(session, sub) {
                    result.extend(translated);
                }
            }
            Some(result)
        }
        SlotDisplay::WithRemainder { input, .. } => translate_to_input(session, input),
        SlotDisplay::Item(item_id) => Some(vec![from_item(session, *item_id)]),
        SlotDisplay::ItemStack {
            item_id,
            count,
            components,
        } => {
            let stack = live_stack(*item_id, *count, components);
            let bedrock = ItemTranslator::translate_to_bedrock(session, &stack);
            Some(vec![descriptor_from_bedrock_item(&bedrock)])
        }
        SlotDisplay::Tag(tag) => {
            let key = ResourceKey::parse(tag);
            let items = session.tag_cache().get_raw(&tag_registry::item(), &key);
            if items.is_empty() {
                Some(vec![ItemDescriptorWithCount::empty()])
            } else if items.len() == 1 {
                Some(vec![from_item(session, items[0])])
            } else {
                // Matches Java's `Set<ItemDescriptorWithCount>` dedup - `ItemDescriptorWithCount`
                // has no `Hash` impl here, so dedup with a linear `contains` scan instead (tag
                // sizes are small).
                let mut out: Vec<ItemDescriptorWithCount> = Vec::new();
                for item in items {
                    let descriptor = from_item(session, item);
                    if !out.contains(&descriptor) {
                        out.push(descriptor);
                    }
                }
                Some(out)
            }
        }
    }
}

/// Port of `RecipeUtil.translateToOutput`.
///
/// Returns the resolved Java item ID (used by [`combinations`] to check for the
/// `BedrockRequiresTagItem` special case) alongside the translated Bedrock item, or `None` for
/// an empty/unrecognized slot display (matches Java's `null` return).
pub fn translate_to_output(
    session: &GeyserSession,
    slot_display: &SlotDisplay,
) -> Option<(i32, BedrockItemData)> {
    match slot_display {
        SlotDisplay::Empty => None,
        SlotDisplay::Item(item_id) => {
            let stack = GeyserItemStack::new(*item_id, 1);
            Some((*item_id, ItemTranslator::translate_to_bedrock(session, &stack)))
        }
        SlotDisplay::ItemStack {
            item_id,
            count,
            components,
        } => {
            let stack = live_stack(*item_id, *count, components);
            Some((*item_id, ItemTranslator::translate_to_bedrock(session, &stack)))
        }
        _ => {
            tracing::warn!("Unimplemented slot display type for output: {slot_display:?}");
            None
        }
    }
}

/// Port of `RecipeUtil.combinations`: translates a recipe's output plus its ingredient
/// positions into one or more Bedrock recipe "combos" (see module doc). Returns `None` if the
/// recipe should be skipped entirely (matches Java's early-return checks).
pub fn combinations(
    session: &GeyserSession,
    result: &SlotDisplay,
    ingredients: &[SlotDisplay],
) -> Option<(Vec<Vec<ItemDescriptorWithCount>>, bedrock_protocol_rs::packet::ItemData)> {
    let (output_java_id, output_bedrock) = translate_to_output(session, result)?;
    if output_bedrock.is_empty() {
        // Likely a modded item Bedrock will complain about.
        return None;
    }

    let mut output = output_bedrock;
    let is_bedrock_requires_tag_item = session
        .item_mappings()
        .get_mapping(output_java_id)
        .map(|mapping| mapping.java_identifier == "minecraft:firework_rocket")
        .unwrap_or(false);
    if !is_bedrock_requires_tag_item {
        // Strip NBT - tools won't appear in the recipe book otherwise. Matches Java's
        // `!(pair.left() instanceof BedrockRequiresTagItem)` check; `FireworkRocketItem` is the
        // only Java item implementing that marker interface, and we don't have a ported `Item`
        // type registry to check it generically, so it's checked by identifier directly.
        output.nbt = None;
    }

    let mut empty = true;
    let mut complex_inputs = false;
    let mut inputs: Vec<Vec<ItemDescriptorWithCount>> = Vec::with_capacity(ingredients.len());
    for input in ingredients {
        let Some(translated) = translate_to_input(session, input) else {
            continue;
        };
        if !(translated.len() == 1 && translated[0].is_empty()) {
            empty = false;
        }
        complex_inputs |= translated.len() > 1;
        inputs.push(translated);
    }
    if empty {
        // Crashes Bedrock 1.19.70 otherwise. Fixes GeyserMC/Geyser#3549.
        return None;
    }

    if complex_inputs {
        let mut size: u64 = 1;
        for list in &inputs {
            size *= list.len() as u64;
            if size > 500 {
                complex_inputs = false;
                break;
            }
        }
        if complex_inputs {
            return Some((cartesian_product(&inputs), output.to_item_data()));
        }
    }

    let total_simple_recipes = inputs.iter().map(|list| list.len()).max().unwrap_or(1);

    for list in &mut inputs {
        list.sort_by(descriptor_cmp);
    }

    let mut final_recipes = Vec::with_capacity(total_simple_recipes);
    for i in 0..total_simple_recipes {
        let combo = inputs
            .iter()
            .map(|descriptors| descriptors.get(i).unwrap_or(&descriptors[0]).clone())
            .collect();
        final_recipes.push(combo);
    }

    Some((final_recipes, output.to_item_data()))
}

/// Build a live `GeyserItemStack` from a `SlotDisplay::ItemStack`'s fields, for feeding into
/// `ItemTranslator::translate_to_bedrock`.
fn live_stack(item_id: i32, count: i32, components: &Option<crate::inventory::ItemComponents>) -> GeyserItemStack {
    match components {
        Some(components) => GeyserItemStack::with_components(item_id, count, components.clone()),
        None => GeyserItemStack::new(item_id, count),
    }
}

/// Matches Java's `RecipeUtil.fromItem`: item ID 0 (air) becomes the EMPTY sentinel, otherwise a
/// `DefaultDescriptor` built directly from the item mapping.
///
/// Note: aux_value is always 0 here - the item registry doesn't currently track a Bedrock
/// damage/aux value (Java's `mapping.getBedrockData()`); this matches the same documented gap in
/// `recipe_book_add.rs::from_item`.
fn from_item(session: &GeyserSession, java_item_id: i32) -> ItemDescriptorWithCount {
    if java_item_id == GeyserItemStack::AIR_ID {
        return ItemDescriptorWithCount::empty();
    }
    let Some(mapping) = session.item_mappings().get_mapping(java_item_id) else {
        return ItemDescriptorWithCount::empty();
    };
    ItemDescriptorWithCount::default_item(mapping.bedrock_runtime_id, 0, 1)
}

/// Matches `ItemDescriptorWithCount.fromItem(ItemData)` from CloudburstMC/Protocol: a
/// `DefaultDescriptor` carrying the item's real runtime id/damage/count (as opposed to
/// [`from_item`], which always forces count 1 and damage 0).
fn descriptor_from_bedrock_item(item: &BedrockItemData) -> ItemDescriptorWithCount {
    if item.is_empty() {
        return ItemDescriptorWithCount::empty();
    }
    ItemDescriptorWithCount::default_item(item.runtime_id, item.damage as i32, item.count as i32)
}

/// Matches `RecipeUtil.ItemDescriptorWithCountComparator`: item-tag descriptors sort first (by
/// tag name), then `DefaultDescriptor`s sort by runtime ID.
fn descriptor_cmp(a: &ItemDescriptorWithCount, b: &ItemDescriptorWithCount) -> std::cmp::Ordering {
    let tag_a = match &a.descriptor {
        ItemDescriptor::ItemTag { item_tag } => Some(item_tag),
        _ => None,
    };
    let tag_b = match &b.descriptor {
        ItemDescriptor::ItemTag { item_tag } => Some(item_tag),
        _ => None,
    };

    match (tag_a, tag_b) {
        (Some(a), Some(b)) => a.cmp(b),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => match (&a.descriptor, &b.descriptor) {
            (
                ItemDescriptor::Default { item_id: a_id, .. },
                ItemDescriptor::Default { item_id: b_id, .. },
            ) => a_id.cmp(b_id),
            // Both non-tag, non-Default descriptors shouldn't occur from this module's own
            // output (only `from_item`/`descriptor_from_bedrock_item` produce entries here,
            // both of which only ever emit `Invalid` (EMPTY) or `Default`), but keep a total
            // order rather than panicking like Java's `IllegalStateException` would.
            _ => std::cmp::Ordering::Equal,
        },
    }
}

/// Expand ingredient-position candidate lists into their full cartesian product. Only called
/// when the product is already known to be `<= 500` (checked by the caller).
fn cartesian_product(positions: &[Vec<ItemDescriptorWithCount>]) -> Vec<Vec<ItemDescriptorWithCount>> {
    positions.iter().fold(vec![Vec::new()], |acc, position| {
        acc.into_iter()
            .flat_map(|combo| {
                position.iter().map(move |item| {
                    let mut next = combo.clone();
                    next.push(item.clone());
                    next
                })
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cartesian_product_basic() {
        let positions = vec![
            vec![
                ItemDescriptorWithCount::default_item(1, 0, 1),
                ItemDescriptorWithCount::default_item(2, 0, 1),
            ],
            vec![
                ItemDescriptorWithCount::default_item(3, 0, 1),
                ItemDescriptorWithCount::default_item(4, 0, 1),
            ],
        ];
        let combos = cartesian_product(&positions);
        assert_eq!(combos.len(), 4);
    }

    #[test]
    fn test_descriptor_from_bedrock_item_empty() {
        let item = BedrockItemData::default();
        assert!(descriptor_from_bedrock_item(&item).is_empty());
    }

    #[test]
    fn test_descriptor_from_bedrock_item_carries_real_count() {
        let item = BedrockItemData {
            runtime_id: 5,
            count: 3,
            damage: 2,
            ..Default::default()
        };
        let descriptor = descriptor_from_bedrock_item(&item);
        assert_eq!(descriptor.count, 3);
        assert_eq!(
            descriptor.descriptor,
            ItemDescriptor::Default {
                item_id: 5,
                aux_value: 2
            }
        );
    }

    #[test]
    fn test_descriptor_cmp_tags_before_defaults() {
        let tag = ItemDescriptorWithCount::item_tag("minecraft:planks", 1);
        let default = ItemDescriptorWithCount::default_item(5, 0, 1);
        assert_eq!(descriptor_cmp(&tag, &default), std::cmp::Ordering::Less);
        assert_eq!(descriptor_cmp(&default, &tag), std::cmp::Ordering::Greater);
    }
}
