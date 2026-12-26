//! Turns the displays that Java describes recipes with into ingredients and results for Bedrock
//!
//! Ported from: org/geysermc/geyser/inventory/recipe/RecipeUtil.java
//! Ported from: org/geysermc/geyser/item/type/BedrockRequiresTagItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/recipe/RecipeUtil.java

use std::collections::HashSet;
use std::hash::Hash;

use bedrock_protocol_rs::packet::{ItemData, ItemDescriptor, ItemDescriptorWithCount, RecipeData};
use once_cell::sync::Lazy;
use uuid::Uuid;

use crate::inventory::item_stack::GeyserItemStack;
use crate::inventory::potion::Potion;
use crate::inventory::recipe::SlotDisplay;
use crate::network::unhandled_packets::log_failure;
use crate::registry::Registries;
use crate::registry::java::JavaRegistries;
use crate::session::GeyserSession;
use crate::translator::item::{BedrockItemData, ItemTranslator};

/// The recipes that a client needs to put items into a cartography table
pub const CARTOGRAPHY_RECIPE_IDS: [&str; 4] = [
    "8b36268c-1829-483c-a0f1-993b7156a8f2",
    "442d85ed-8272-4543-a6f1-418f90ded05d",
    "98c84b38-1085-46bd-b1ce-dd38c159e6cc",
    "602234e4-cac1-4353-8bb7-b1ebff70024b",
];

/// They have the network ids from 1 on, the recipes of a session come after them.
pub static CARTOGRAPHY_RECIPES: Lazy<Vec<RecipeData>> = Lazy::new(|| {
    CARTOGRAPHY_RECIPE_IDS
        .iter()
        .zip(1..)
        .map(|(uuid, net_id)| RecipeData {
            net_id,
            ..RecipeData::multi(Uuid::parse_str(uuid).expect("hardcoded cartography recipe UUID"))
        })
        .collect()
});

/// How many recipes for Bedrock Java's Geyser makes of one with several items to choose from
const MAX_COMBINATIONS: usize = 500;

/// How many items a recipe can offer in all of its slots. All items of vanilla together are about 1,500.
const MAX_CHOICES: usize = 20_000;

/// How much memory and time the recipes of the server may need, in bytes.
///
/// A few bytes of the server can stand for a lot of recipes. In Java that only loses the packet, but
/// here the memory of all players would be gone, and other players wait for the same thread. So
/// everything that is looked at costs something, also if nothing comes of it, and once the budget is
/// used up the rest is ignored until the server sends its recipes anew. A player who knows all recipes
/// of vanilla uses about a quarter of it, even if every recipe had nine ingredients.
#[derive(Debug)]
pub struct RecipeBudget {
    left: usize,
    skipped: usize,
}

impl Default for RecipeBudget {
    fn default() -> Self {
        Self { left: Self::ALL, skipped: 0 }
    }
}

/// What one recipe may still look at
struct Choices<'a> {
    left: usize,
    budget: &'a mut RecipeBudget,
}

impl<'a> Choices<'a> {
    fn new(budget: &'a mut RecipeBudget) -> Self {
        Self { left: MAX_CHOICES, budget }
    }

    /// Whether this many more items can be looked at. If not, the recipe has to be left out.
    fn look_at(&mut self, items: usize) -> bool {
        self.left = self.left.saturating_sub(items);
        self.left > 0 && self.budget.spend(items * RecipeBudget::LOOK)
    }

    fn is_over(&self) -> bool {
        self.left == 0 || self.budget.is_used_up()
    }
}

impl RecipeBudget {
    const ALL: usize = 16 * 1024 * 1024;
    /// How much of it one recipe of Java may use
    const FOR_ONE: usize = 4 * 1024 * 1024;
    /// For an item that a recipe offers, which takes about 100 ns
    const LOOK: usize = 32;
    /// For an item that is translated with its components, which takes several microseconds
    const TRANSLATE: usize = 1024;

    /// Returns whether there was enough. If not, nothing is left.
    fn spend(&mut self, bytes: usize) -> bool {
        let rest = self.left.checked_sub(bytes);
        self.left = rest.unwrap_or(0);
        rest.is_some_and(|rest| rest > 0)
    }

    pub fn translate_item(&mut self) -> bool {
        self.spend(Self::TRANSLATE)
    }

    pub fn is_used_up(&self) -> bool {
        self.left == 0
    }

    /// About what a recipe for Bedrock needs
    fn size(inputs: usize, outputs: &[ItemData]) -> usize {
        256 + inputs * 100 + outputs.iter().map(|output| output.nbt_data.len()).sum::<usize>()
    }

    /// How many recipes for Bedrock one of Java may become
    pub fn combinations(inputs: usize, outputs: &[ItemData]) -> usize {
        Self::FOR_ONE / Self::size(inputs, outputs)
    }

    /// Whether there is room for these, and for this many bytes that are kept. If not, they have to be
    /// left out.
    pub fn take(&mut self, recipes: &[RecipeData], kept: usize) -> bool {
        let sizes = recipes.iter().map(|recipe| Self::size(recipe.inputs.len(), &recipe.outputs));
        // One that becomes nothing is remembered as well
        let is_enough = self.spend(sizes.sum::<usize>() + kept + 64);
        if !is_enough {
            self.skip(1);
        }
        is_enough
    }

    pub fn skip(&mut self, recipes: usize) {
        self.skipped += recipes;
    }

    #[cfg(test)]
    pub fn used(&self) -> f64 {
        1.0 - self.left as f64 / Self::ALL as f64
    }

    /// Tells how many recipes were left out since the last time
    pub fn log_skipped(&mut self) {
        let skipped = std::mem::take(&mut self.skipped);
        if skipped > 0 {
            tracing::debug!("Left out {skipped} recipes, the server sent too many");
        }
    }
}

/// Removes the ones that come again
pub(super) fn remove_repeated<T: Clone + Eq + Hash>(items: &mut Vec<T>) {
    let mut known = HashSet::with_capacity(items.len());
    items.retain(|item| known.insert(item.clone()));
}

/// Port of `RecipeUtil.translateToInput`.
///
/// Returns `None` for a slot display type this function doesn't recognize (matches Java logging
/// a warning and returning `null`), and for one with too many items.
pub fn translate_to_input(
    session: &GeyserSession,
    slot_display: &SlotDisplay,
    budget: &mut RecipeBudget,
) -> Option<Vec<ItemDescriptorWithCount>> {
    translate_choices(session, slot_display, &mut Choices::new(budget))
}

fn translate_choices(
    session: &GeyserSession,
    slot_display: &SlotDisplay,
    choices: &mut Choices,
) -> Option<Vec<ItemDescriptorWithCount>> {
    if !choices.look_at(1) {
        return None;
    }
    match slot_display {
        SlotDisplay::Empty => Some(vec![ItemDescriptorWithCount::empty()]),
        SlotDisplay::Composite(contents) => {
            if contents.len() == 1 {
                return translate_choices(session, &contents[0], choices);
            }

            // Try and see if the contents match a tag. ViaVersion maps pre-1.21.2 ingredient
            // lists to CompositeSlotDisplays, so this recovers the original tag-based ingredient
            // when possible (matches Java's fast path in `translateToInput`'s
            // `CompositeSlotDisplay` branch).
            if !choices.look_at(contents.len()) {
                return None;
            }
            if let Some(items) = composite_to_sorted_item_ids(contents) {
                if let Some(tag_descriptor) = lookup_bedrock_tag(session, &items) {
                    return Some(tag_descriptor);
                }
            }

            // No matching Bedrock tag (or a sub-display we couldn't reduce to a plain item ID) -
            // fall back to per-item expansion, matching Java's `fallbackCompositeMapping`.
            let mut result = Vec::new();
            for sub in contents {
                if let Some(translated) = translate_choices(session, sub, choices) {
                    result.extend(translated);
                } else if choices.is_over() {
                    return None;
                }
            }
            // Java keeps them, but the same recipe twice is no use to the client
            remove_repeated(&mut result);
            Some(result)
        }
        SlotDisplay::WithRemainder { input, .. } => translate_choices(session, input, choices),
        SlotDisplay::Item(item_id) => Some(vec![from_item(session, *item_id)]),
        SlotDisplay::ItemStack(stack) => {
            if !choices.budget.translate_item() {
                return None;
            }
            let stack = GeyserItemStack::from_template(stack);
            let bedrock = ItemTranslator::translate_to_bedrock(session, &stack);
            Some(vec![descriptor_from_bedrock_item(&bedrock)])
        }
        SlotDisplay::Tag(tag) => {
            let registries = session.java_registries();
            let items = registries.holders(JavaRegistries::ITEM, tag);
            if items.is_empty() {
                Some(vec![ItemDescriptorWithCount::empty()])
            } else if items.len() == 1 {
                Some(vec![from_item(session, items[0])])
            } else {
                if !choices.look_at(items.len()) {
                    return None;
                }
                if let Some(tag_descriptor) = lookup_bedrock_tag(session, items) {
                    return Some(tag_descriptor);
                }

                // In the future, we can probably search through and use subsets of tags as well.
                // I.E. if a Bedrock tag contains [stone stone_brick] and the Java tag uses
                // [stone stone_brick bricks] we can still use that Bedrock tag alongside plain
                // item descriptors for "bricks".
                let mut out: Vec<_> = items.iter().map(|item| from_item(session, *item)).collect();
                remove_repeated(&mut out);
                Some(out)
            }
        }
        SlotDisplay::OnlyWithComponent {
            source,
            component_id: _,
        } => {
            // Java knows no way to tell Bedrock about the component either
            translate_choices(session, source, choices)
        }
        SlotDisplay::WithAnyPotion(display) => {
            // Not sure how I feel about this... (matches Java's comment verbatim)
            let mut stack = GeyserItemStack::from_slot_display(
                &session.java_registries(),
                session.item_mappings(),
                display,
            );
            let mut item_descriptors = Vec::with_capacity(Potion::VALUES.len());
            // Everything that the item has is translated again for each potion
            let size = display.written_len();
            for potion in Potion::VALUES {
                if !choices.look_at(1) || !choices.budget.translate_item() || !choices.budget.spend(size) {
                    return None;
                }
                stack.set_potion_contents(potion.to_component());
                let bedrock = ItemTranslator::translate_to_bedrock(session, &stack);
                item_descriptors.push(descriptor_from_bedrock_item(&bedrock));
            }
            Some(item_descriptors)
        }
        // The dye affects the result; the recipe input is its target item.
        // Ported from `RecipeUtil.translateToInput(DyedSlotDisplay)`.
        SlotDisplay::Dyed { target, .. } => translate_choices(session, target, choices),
        SlotDisplay::AnyFuel | SlotDisplay::SmithingTrim { .. } => {
            log_failure(session, "with a recipe", format_args!("Unimplemented input: {slot_display:?}"));
            None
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
        // Just show the first one
        SlotDisplay::Composite(contents) => translate_to_output(session, contents.first()?),
        SlotDisplay::Item(item_id) => {
            let stack = GeyserItemStack::new(*item_id, 1);
            Some((
                *item_id,
                ItemTranslator::translate_to_bedrock(session, &stack),
            ))
        }
        SlotDisplay::ItemStack(template) => {
            let stack = GeyserItemStack::from_template(template);
            Some((
                template.item_id,
                ItemTranslator::translate_to_bedrock(session, &stack),
            ))
        }
        SlotDisplay::Dyed { .. }
        | SlotDisplay::OnlyWithComponent { .. }
        | SlotDisplay::WithAnyPotion(_) => {
            let stack = GeyserItemStack::from_slot_display(
                &session.java_registries(),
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
            log_failure(session, "with a recipe", format_args!("Unimplemented output: {slot_display:?}"));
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
    budget: &mut RecipeBudget,
) -> Option<(Vec<Vec<ItemDescriptorWithCount>>, ItemData)> {
    if !budget.translate_item() {
        return None;
    }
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
    let mut inputs: Vec<Vec<ItemDescriptorWithCount>> = Vec::new();
    let mut choices = Choices::new(budget);
    for input in ingredients {
        let Some(translated) = translate_choices(session, input, &mut choices) else {
            if choices.is_over() {
                tracing::debug!("Ignoring a recipe with {} ingredients, there are too many items", ingredients.len());
                return None;
            }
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
    if inputs.iter().any(Vec::is_empty) {
        // Nothing fits into that slot, so nobody can craft this
        return None;
    }

    let output = output.to_item_data();
    let max_combinations = RecipeBudget::combinations(inputs.len(), std::slice::from_ref(&output));
    if complex_inputs {
        let mut size = 1;
        for list in &inputs {
            size *= list.len();
            if size > MAX_COMBINATIONS.min(max_combinations) {
                complex_inputs = false;
                break;
            }
        }
        if complex_inputs {
            return Some((cartesian_product(&inputs), output));
        }
    }

    let total_simple_recipes = inputs.iter().map(|list| list.len()).max().unwrap_or(1).min(max_combinations);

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

    Some((final_recipes, output))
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
            SlotDisplay::ItemStack(stack)
                if stack.count == 1 && stack.data_components.is_empty() =>
            {
                Some(stack.item_id)
            }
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
pub(crate) fn from_item(session: &GeyserSession, java_item_id: i32) -> ItemDescriptorWithCount {
    if java_item_id == GeyserItemStack::AIR_ID {
        return ItemDescriptorWithCount::empty();
    }
    let Some(mapping) = session.item_mappings().get_mapping(java_item_id) else {
        return ItemDescriptorWithCount::empty();
    };
    ItemDescriptorWithCount::default_item_with_identifier(
        mapping.bedrock_runtime_id,
        mapping.bedrock_data,
        mapping.bedrock_identifier.clone(),
        1,
    )
}

/// Matches `ItemDescriptorWithCount.fromItem(ItemData)` from CloudburstMC/Protocol: a
/// `DefaultDescriptor` carrying the item's real runtime id/damage/count (as opposed to
/// [`from_item`], which always forces count 1).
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
    use geyserite_protocol_java::data::{DataComponents, ItemStackTemplate};

    use super::*;

    fn stack_display(item_id: i32, count: i32, data_components: DataComponents) -> SlotDisplay {
        SlotDisplay::ItemStack(ItemStackTemplate { item_id, count, data_components })
    }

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

    #[tokio::test]
    async fn a_recipe_with_a_slot_that_nothing_fits_into_is_left_out() {
        let session = GeyserSession::for_test().await;
        let id = |name| session.item_mappings().get_by_identifier(name).unwrap().java_id;
        let stick = SlotDisplay::Item(id("minecraft:stick"));
        let nothing = SlotDisplay::Composite(Vec::new());
        let budget = &mut RecipeBudget::default();
        assert_eq!(combinations(&session, &stick, &[stick.clone()], budget).unwrap().0.len(), 1);
        assert!(combinations(&session, &stick, &[stick.clone(), nothing.clone()], budget).is_none());
        // More than 500 combinations are not expanded
        let many: Vec<_> = session.item_mappings().iter().take(600).map(|it| SlotDisplay::Item(it.java_id)).collect();
        assert!(combinations(&session, &stick, &[SlotDisplay::Composite(many), nothing], budget).is_none());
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
            stack_display(1, 1, DataComponents::new()),
        ];
        assert_eq!(composite_to_sorted_item_ids(&contents), Some(vec![1, 5]));
    }

    #[test]
    fn test_composite_to_sorted_item_ids_rejects_stack_with_components() {
        // Matches Java's `itemStack.getDataComponentsPatch() != null` -> id = -1 -> bail out.
        let mut components = DataComponents::new();
        components.set_custom_name("Named".to_string());
        let contents = vec![
            SlotDisplay::Item(1),
            stack_display(2, 1, components),
        ];
        assert_eq!(composite_to_sorted_item_ids(&contents), None);
    }

    #[test]
    fn test_composite_to_sorted_item_ids_rejects_stack_with_count_other_than_one() {
        // Matches Java's `itemStack.getAmount() == 1` check.
        let contents = vec![
            SlotDisplay::Item(1),
            stack_display(2, 2, DataComponents::new()),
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

    #[test]
    fn test_bedrock_tag_lookup_against_real_registry_data() {
        use crate::registry::{ItemRegistries, Registries, DEFAULT_BEDROCK_PROTOCOL};

        Registries::load();

        let mappings = ItemRegistries::get_default_mappings().expect("item mappings loaded");
        let bedrock_tags = Registries::tags()
            .get(DEFAULT_BEDROCK_PROTOCOL)
            .expect("tag registry populated for default protocol version");

        // Poplar is newer than the tags of Bedrock that we have
        let mut planks: Vec<i32> = mappings
            .iter()
            .filter(|m| m.java_identifier.ends_with("_planks"))
            .filter(|m| m.java_identifier != "minecraft:poplar_planks")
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
