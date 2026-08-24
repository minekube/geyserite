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
//! ## Bedrock tag lookup (`RecipeUtil.lookupBedrockTag`)
//!
//! [`translate_to_input`]'s [`SlotDisplay::Composite`] and [`SlotDisplay::Tag`] branches first
//! try to collapse their resolved Java item ID set into a single Bedrock `ItemTagDescriptor` via
//! [`lookup_bedrock_tag`], backed by `Registries::tags()` (populated by
//! `registry::populator::tag_registry_populator::TagRegistryPopulator::populate`). Only when no
//! exact match exists do they fall back to expanding into multiple concrete `DefaultDescriptor`s
//! (Java's `fallbackCompositeMapping`/per-item `Set<ItemDescriptorWithCount>` construction) -
//! functionally equivalent either way (`lookupBedrockTag` requires an *exact* sorted-array match,
//! and Java itself falls back to the same per-item expansion when it doesn't find one), just less
//! compact on the wire when the fallback triggers.
//!
//! As with `recipe_book_add.rs`, this collapsing is currently unreachable in practice for this
//! module's actual callers: a live `GeyserItemStack::as_ingredient()` never produces a
//! `Composite` or `Tag` `SlotDisplay` (those only come from server-declared recipe ingredient
//! trees, which this module never receives) - but it's still ported faithfully, both because
//! `RecipeUtil.lookupBedrockTag` is unconditional in Java (it doesn't know its only caller here
//! happens to never hit these branches) and because `Registries::tags()` now has a second,
//! reachable consumer via [`lookup_bedrock_tag`]'s own unit tests.
//!
//! One piece of Java's `RecipeUtil` is deliberately *not* ported: the per-Bedrock-protocol-version
//! `ThreadLocal<Map<int[], List<ItemDescriptorWithCount>>>` memoization cache around the
//! `SlotDisplay::Tag` branch's `lookupBedrockTag` call. It's a pure performance optimization (avoid
//! re-resolving the same tag's item list to descriptors repeatedly within one thread) with no
//! observable behavioral effect, and Java's `ThreadLocal`-per-OS-thread model doesn't map onto how
//! `GeyserSession` is used here.
//!
//! ## Protocol 775 (26.1): `Dyed`/`OnlyWithComponent`/`WithAnyPotion`
//!
//! [`translate_to_input`]/[`translate_to_output`] both handle [`SlotDisplay::Dyed`],
//! [`SlotDisplay::OnlyWithComponent`], and [`SlotDisplay::WithAnyPotion`] (matching Java's
//! `RecipeUtil.translateToInput`/`translateToOutput`, including Java's own gaps - see each
//! branch's doc comment). Same as `Composite`/`Tag` above, these are currently unreachable from
//! this module's actual callers (`GeyserItemStack::as_ingredient`/`as_result_display` never
//! construct them - only a full wire-format `SlotDisplayData` -> [`SlotDisplay`] conversion for
//! *server-declared* recipes would, which this port doesn't have yet), but are ported faithfully
//! for the same reason: Java's `RecipeUtil` doesn't know its only caller here happens to never
//! hit these branches either, and leaving them unhandled would silently diverge from Java the
//! moment a caller does start producing them.

use bedrock_protocol_rs::packet::{ItemDescriptor, ItemDescriptorWithCount, RecipeData};
use once_cell::sync::Lazy;
use uuid::Uuid;

use crate::inventory::item_stack::GeyserItemStack;
use crate::inventory::potion::Potion;
use crate::inventory::recipe::SlotDisplay;
use crate::registry::Registries;
use crate::session::cache::tag_cache::registry as tag_registry;
use crate::session::GeyserSession;
use crate::translator::item::{BedrockItemData, ItemTranslator};
use geyserite_protocol_java::data::ResourceKey;

/// Fixed Bedrock cartography-table recipes. Java allocates their network IDs first, producing
/// the stable range 1-4 and leaving dynamic per-session recipes to begin at 5.
pub static CARTOGRAPHY_RECIPES: Lazy<Vec<RecipeData>> = Lazy::new(|| {
    [
        ("8b36268c-1829-483c-a0f1-993b7156a8f2", 1u32),
        ("442d85ed-8272-4543-a6f1-418f90ded05d", 2),
        ("98c84b38-1085-46bd-b1ce-dd38c159e6cc", 3),
        ("602234e4-cac1-4353-8bb7-b1ebff70024b", 4),
    ]
    .into_iter()
    .map(|(uuid, net_id)| RecipeData {
        net_id,
        ..RecipeData::multi(Uuid::parse_str(uuid).expect("hardcoded cartography recipe UUID"))
    })
    .collect()
});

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

            // Try and see if the contents match a tag. ViaVersion maps pre-1.21.2 ingredient
            // lists to CompositeSlotDisplays, so this recovers the original tag-based ingredient
            // when possible (matches Java's fast path in `translateToInput`'s
            // `CompositeSlotDisplay` branch).
            if let Some(items) = composite_to_sorted_item_ids(contents) {
                if let Some(tag_descriptor) = lookup_bedrock_tag(session, &items) {
                    return Some(tag_descriptor);
                }
            }

            // No matching Bedrock tag (or a sub-display we couldn't reduce to a plain item ID) -
            // fall back to per-item expansion, matching Java's `fallbackCompositeMapping`.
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
            let mut items = session.tag_cache().get_raw(&tag_registry::item(), &key);
            if items.is_empty() {
                Some(vec![ItemDescriptorWithCount::empty()])
            } else if items.len() == 1 {
                Some(vec![from_item(session, items[0])])
            } else {
                // Java's `TagCache.loadTags` pre-sorts item-registry tag arrays at load time
                // specifically so this lookup can compare them directly against `Registries.TAGS`'
                // sorted keys (see `TagCache.loadTags(..., sort=true)` for the item registry).
                // This port's `tag_cache` doesn't pre-sort, so sort locally here instead - same
                // result, just deferred to point of use.
                items.sort_unstable();
                if let Some(tag_descriptor) = lookup_bedrock_tag(session, &items) {
                    return Some(tag_descriptor);
                }

                // In the future, we can probably search through and use subsets of tags as well.
                // I.E. if a Bedrock tag contains [stone stone_brick] and the Java tag uses
                // [stone stone_brick bricks] we can still use that Bedrock tag alongside plain
                // item descriptors for "bricks".
                //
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
        SlotDisplay::OnlyWithComponent {
            source,
            component_id: _,
        } => {
            // FIXME I don't think there's a proper way to do this? How do we tell bedrock that
            // the item has to have a certain component? (Matches Java's comment verbatim - the
            // component is deliberately ignored here, unlike `GeyserItemStack::from_slot_display`'s
            // `OnlyWithComponent` handling, which does check it.)
            translate_to_input(session, source)
        }
        SlotDisplay::WithAnyPotion(display) => {
            // Not sure how I feel about this... (matches Java's comment verbatim)
            let mut stack = GeyserItemStack::from_slot_display(
                session.tag_cache(),
                session.item_mappings(),
                display,
            );
            let mut item_descriptors = Vec::with_capacity(Potion::VALUES.len());
            for potion in Potion::VALUES {
                stack.set_potion_contents(potion.to_component());
                let bedrock = ItemTranslator::translate_to_bedrock(session, &stack);
                item_descriptors.push(descriptor_from_bedrock_item(&bedrock));
            }
            Some(item_descriptors)
        }
        // The dye affects the result; the recipe input is its target item.
        // Ported from `RecipeUtil.translateToInput(DyedSlotDisplay)`.
        SlotDisplay::Dyed { target, .. } => translate_to_input(session, target),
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
            Some((
                *item_id,
                ItemTranslator::translate_to_bedrock(session, &stack),
            ))
        }
        SlotDisplay::ItemStack {
            item_id,
            count,
            components,
        } => {
            let stack = live_stack(*item_id, *count, components);
            Some((
                *item_id,
                ItemTranslator::translate_to_bedrock(session, &stack),
            ))
        }
        SlotDisplay::Dyed { .. }
        | SlotDisplay::OnlyWithComponent { .. }
        | SlotDisplay::WithAnyPotion(_) => {
            let stack = GeyserItemStack::from_slot_display(
                session.tag_cache(),
                session.item_mappings(),
                slot_display,
            );
            if stack.is_empty() {
                None
            } else {
                Some((
                    stack.java_id(),
                    ItemTranslator::translate_to_bedrock(session, &stack),
                ))
            }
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
) -> Option<(
    Vec<Vec<ItemDescriptorWithCount>>,
    bedrock_protocol_rs::packet::ItemData,
)> {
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
fn live_stack(
    item_id: i32,
    count: i32,
    components: &Option<crate::inventory::ItemComponents>,
) -> GeyserItemStack {
    match components {
        Some(components) => GeyserItemStack::with_components(item_id, count, components.clone()),
        None => GeyserItemStack::new(item_id, count),
    }
}

/// Reduces a `CompositeSlotDisplay`'s contents to a sorted array of plain Java item IDs, for
/// [`lookup_bedrock_tag`], or `None` if any sub-display isn't a "normal" single item (matches
/// Java's `id == -1` -> early-return-to-fallback logic in `translateToInput`'s
/// `CompositeSlotDisplay` branch). A sub-display counts as a plain item if it's a bare
/// `SlotDisplay::Item`, or a `SlotDisplay::ItemStack` with count 1 and no component patch
/// (matches Java's `itemStack.getAmount() == 1 && itemStack.getDataComponentsPatch() == null`).
fn composite_to_sorted_item_ids(contents: &[SlotDisplay]) -> Option<Vec<i32>> {
    let mut items: Vec<i32> = Vec::with_capacity(contents.len());
    for sub in contents {
        let id = match sub {
            SlotDisplay::Item(item_id) => Some(*item_id),
            SlotDisplay::ItemStack {
                item_id,
                count,
                components,
            } if *count == 1 && components.is_none() => Some(*item_id),
            _ => None,
        };
        match id {
            Some(id) => items.push(id),
            // We couldn't guarantee a "normal" item from this stack.
            None => return None,
        }
    }
    items.sort_unstable();
    Some(items)
}

/// Port of `RecipeUtil.lookupBedrockTag`: checks whether this session's negotiated Bedrock
/// protocol version has a known tag whose Java item ID set exactly matches `items`. `items` must
/// already be sorted (callers are responsible for sorting - matches Java, which relies on
/// `Registries.TAGS`' keys and the lookup key both being pre-sorted rather than sorting here).
///
/// Returns `Some` with a single collapsed `ItemTagDescriptor` on an exact match, `None` otherwise
/// (matches Java's `@Nullable` return - callers fall back to per-item expansion).
fn lookup_bedrock_tag(
    session: &GeyserSession,
    items: &[i32],
) -> Option<Vec<ItemDescriptorWithCount>> {
    let bedrock_tags = Registries::tags().get(session.protocol_version())?;
    let bedrock_tag = bedrock_tags.get(items)?;
    Some(vec![ItemDescriptorWithCount::item_tag(bedrock_tag, 1)])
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
    ItemDescriptorWithCount::default_item_with_identifier(
        mapping.bedrock_runtime_id,
        0,
        mapping.bedrock_identifier.clone(),
        1,
    )
}

/// Matches `ItemDescriptorWithCount.fromItem(ItemData)` from CloudburstMC/Protocol: a
/// `DefaultDescriptor` carrying the item's real runtime id/damage/count (as opposed to
/// [`from_item`], which always forces count 1 and damage 0).
fn descriptor_from_bedrock_item(item: &BedrockItemData) -> ItemDescriptorWithCount {
    if item.is_empty() {
        return ItemDescriptorWithCount::empty();
    }
    ItemDescriptorWithCount::default_item_with_identifier(
        item.runtime_id,
        item.damage as i32,
        item.identifier.clone(),
        item.count as i32,
    )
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
fn cartesian_product(
    positions: &[Vec<ItemDescriptorWithCount>],
) -> Vec<Vec<ItemDescriptorWithCount>> {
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
            identifier: "minecraft:stick".to_string(),
            ..Default::default()
        };
        let descriptor = descriptor_from_bedrock_item(&item);
        assert_eq!(descriptor.count, 3);
        assert_eq!(
            descriptor.descriptor,
            ItemDescriptor::Default {
                item_id: 5,
                aux_value: 2,
                identifier: Some("minecraft:stick".to_string()),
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

    #[test]
    fn test_composite_to_sorted_item_ids_plain_items() {
        let contents = vec![
            SlotDisplay::Item(30),
            SlotDisplay::Item(10),
            SlotDisplay::Item(20),
        ];
        assert_eq!(
            composite_to_sorted_item_ids(&contents),
            Some(vec![10, 20, 30])
        );
    }

    #[test]
    fn test_composite_to_sorted_item_ids_accepts_componentless_single_item_stacks() {
        let contents = vec![
            SlotDisplay::Item(5),
            SlotDisplay::ItemStack {
                item_id: 1,
                count: 1,
                components: None,
            },
        ];
        assert_eq!(composite_to_sorted_item_ids(&contents), Some(vec![1, 5]));
    }

    #[test]
    fn test_composite_to_sorted_item_ids_rejects_stack_with_components() {
        // Matches Java's `itemStack.getDataComponentsPatch() != null` -> id = -1 -> bail out.
        let contents = vec![
            SlotDisplay::Item(1),
            SlotDisplay::ItemStack {
                item_id: 2,
                count: 1,
                components: Some(crate::inventory::ItemComponents::default()),
            },
        ];
        assert_eq!(composite_to_sorted_item_ids(&contents), None);
    }

    #[test]
    fn test_composite_to_sorted_item_ids_rejects_stack_with_count_other_than_one() {
        // Matches Java's `itemStack.getAmount() == 1` check.
        let contents = vec![
            SlotDisplay::Item(1),
            SlotDisplay::ItemStack {
                item_id: 2,
                count: 2,
                components: None,
            },
        ];
        assert_eq!(composite_to_sorted_item_ids(&contents), None);
    }

    #[test]
    fn test_composite_to_sorted_item_ids_rejects_nested_composite() {
        let contents = vec![
            SlotDisplay::Item(1),
            SlotDisplay::Composite(vec![SlotDisplay::Item(2)]),
        ];
        assert_eq!(composite_to_sorted_item_ids(&contents), None);
    }

    /// Exercises the same `Registries::tags()` map lookup [`lookup_bedrock_tag`] performs
    /// (`&GeyserSession`-taking wrapper isn't independently unit-tested here - this codebase has
    /// no lightweight `GeyserSession` test constructor, see `recipe.rs`'s own tests, which for
    /// the same reason never exercise `as_recipe_data`/its `GeyserSession`-taking callees either
    /// - but the real map contents and lookup semantics it depends on are covered here and in
    /// `registry::populator::tag_registry_populator`'s tests, against the real
    /// protocol-specific `item_tags.26_*.json` resource files).
    #[test]
    fn test_bedrock_tag_lookup_against_real_registry_data() {
        use crate::registry::populator::TagRegistryPopulator;
        use crate::registry::{ItemRegistries, Registries, DEFAULT_BEDROCK_PROTOCOL};

        ItemRegistries::load();
        TagRegistryPopulator::populate();

        let mappings = ItemRegistries::get_populated_mappings().expect("item mappings loaded");
        let bedrock_tags = Registries::tags()
            .get(DEFAULT_BEDROCK_PROTOCOL)
            .expect("tag registry populated for default protocol version");

        let mut planks: Vec<i32> = mappings
            .iter()
            .filter(|m| m.java_identifier.ends_with("_planks"))
            .map(|m| m.java_id)
            .collect();
        planks.sort_unstable();

        // Matches `lookup_bedrock_tag`'s exact logic: `bedrock_tags.get(items)`.
        assert_eq!(
            bedrock_tags.get(planks.as_slice()).map(String::as_str),
            Some("minecraft:planks")
        );

        // An arbitrary, definitely-not-a-tag item ID set must miss.
        assert_eq!(bedrock_tags.get([i32::MAX - 1, i32::MAX].as_slice()), None);
    }
}
