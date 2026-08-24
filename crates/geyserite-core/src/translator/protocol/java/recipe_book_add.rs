//! Java recipe book add translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRecipeBookAddTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaRecipeBookAddTranslator.java
//!
//! Handles recipe unlocking from the Java server. This translator processes recipe
//! displays from Java and sends CraftingDataPacket + UnlockedRecipesPacket to Bedrock.
//!
//! ## Known simplification vs. Java
//!
//! Java's `translateToInput` tries to match a composite/tag-derived ingredient list against one
//! of Bedrock's built-in item tags (`Registries.TAGS.forVersion(...)`) and, if found, sends a
//! single `ItemTagDescriptor` instead of several `DefaultDescriptor`s. Geyserite has no ported
//! equivalent of that per-Bedrock-version tag registry yet, so this translator always falls back
//! to Java's own fallback path: multiple concrete `DefaultDescriptor`s expanded into extra simple
//! recipes (or, for large combinations, `RecipeUnlockingRequirement`-less "uniform" recipes),
//! exactly like Java does whenever it can't find a matching Bedrock tag. This is functionally
//! correct (the recipe still works) but loses the compaction Java gets from tag matches; wiring
//! up `Registries.TAGS`'s equivalent is tracked as follow-up work, not required for recipes to
//! function.

use uuid::Uuid;

use bedrock_protocol_rs::packet::{
    CraftingDataPacket, ItemDescriptorWithCount, RecipeData as BedrockRecipeData,
    RecipeUnlockingRequirement, UnlockedRecipesPacket,
};

use crate::inventory::recipe::{
    FurnaceRecipeType, GeyserShapedRecipe, GeyserShapelessRecipe, GeyserSmithingRecipe,
    RecipeData as CachedRecipeData, SlotDisplay,
};
use crate::inventory::GeyserItemStack;
use crate::session::GeyserSession;
use crate::translator::item::ItemTranslator;
use crate::translator::PacketTranslator;

/// First Bedrock protocol that requires furnace displays to be sent as shapeless recipes.
const BEDROCK_26_20_PROTOCOL: i32 = 975;

/// A recipe entry to add
#[derive(Debug, Clone)]
pub struct RecipeEntry {
    /// Recipe ID (network ID from Java)
    pub id: i32,
    /// Java recipe-book category used to select the Bedrock furnace station.
    pub category: i32,
    /// Recipe display data
    pub display: RecipeDisplay,
}

/// Recipe display types
///
/// Ported from MCProtocolLib's RecipeDisplay variants.
#[derive(Debug, Clone)]
pub enum RecipeDisplay {
    /// Shaped crafting recipe
    CraftingShaped {
        width: i32,
        height: i32,
        /// Ingredients as lists of item IDs (composite slots)
        ingredients: Vec<Vec<i32>>,
        /// Result item ID
        result: i32,
        /// Result count
        result_count: i32,
    },
    /// Shapeless crafting recipe
    CraftingShapeless {
        /// Ingredients as lists of item IDs (composite slots)
        ingredients: Vec<Vec<i32>>,
        /// Result item ID
        result: i32,
        /// Result count
        result_count: i32,
    },
    /// Smithing recipe
    Smithing {
        template: Vec<i32>,
        base: Vec<i32>,
        addition: Vec<i32>,
        result: i32,
        /// Whether this is a trim recipe (vs transform)
        is_trim: bool,
    },
    /// Stonecutter recipe (handled in UpdateRecipes)
    Stonecutter,
    /// Furnace/smelting recipe
    Furnace {
        ingredient: Vec<i32>,
        result: i32,
        result_count: i32,
    },
    /// Other recipe type (not sent to Bedrock)
    Other,
}

/// Java recipe book add packet
#[derive(Debug, Clone)]
pub struct ClientboundRecipeBookAddPacket {
    /// Whether to replace existing recipes
    pub replace: bool,
    /// Recipes to add
    pub entries: Vec<RecipeEntry>,
}

/// Translator for Java recipe book add packets
pub struct JavaRecipeBookAddTranslator;

impl PacketTranslator<ClientboundRecipeBookAddPacket> for JavaRecipeBookAddTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRecipeBookAddPacket) {
        let mut net_id = session.last_recipe_net_id();
        let mut crafting_data_packet = CraftingDataPacket::new();
        let mut unlocked_recipes: Vec<String> = Vec::new();
        // Hacky fix, see below. Ported from upstream commit 0dbc38fa6.
        let mut known_furnace_recipes: std::collections::HashSet<FurnaceRecipeType> =
            std::collections::HashSet::new();

        for entry in &packet.entries {
            // Ported from: JavaRecipeBookAddTranslator (upstream commit
            // ba8eabb91e4efecbf8055b9570ed86ff71c893e8, "Fix stonecutter recipes being
            // registered multiple times (#6150)"). ClientboundRecipeBookAddPacket can be
            // resent for recipes we already translated (e.g. after a dimension-change
            // reconfigure cycle); skip re-registering them to avoid duplicate Bedrock recipe
            // entries (most visibly duplicate stonecutter/crafting recipes in the recipe book).
            if session.recipe_cache().has_java_recipe(entry.id) {
                continue;
            }

            match &entry.display {
                RecipeDisplay::CraftingShaped {
                    width,
                    height,
                    ingredients,
                    result,
                    result_count,
                } => {
                    let Some((combos, output)) =
                        translate_output_and_inputs(session, ingredients, *result, *result_count)
                    else {
                        continue;
                    };
                    let java_output = java_result_slot_display(*result, *result_count);

                    let mut bedrock_ids = Vec::with_capacity(combos.len());
                    for (i, inputs) in combos.iter().enumerate() {
                        let recipe_id = format!("{}_{}", entry.id, i);
                        let mut recipe = BedrockRecipeData::shaped(
                            *width,
                            *height,
                            inputs.clone(),
                            vec![output.clone()],
                            Uuid::new_v4(),
                        );
                        recipe.recipe_id = recipe_id.clone();
                        recipe.tag = "crafting_table".to_string();
                        recipe.priority = 0;
                        recipe.net_id = net_id as u32;
                        recipe.requirement = RecipeUnlockingRequirement::invalid();
                        net_id += 1;

                        crafting_data_packet.crafting_data.push(recipe);
                        unlocked_recipes.push(recipe_id.clone());
                        bedrock_ids.push(recipe_id.clone());

                        let cached_net_id = crafting_data_packet.crafting_data.last().unwrap().net_id as i32;
                        session.recipe_cache().add_crafting_recipe(
                            cached_net_id,
                            CachedRecipeData::Shaped(GeyserShapedRecipe::new(
                                entry.id,
                                cached_net_id,
                                *width,
                                *height,
                                positions_to_slot_displays(ingredients),
                                java_output.clone(),
                            )),
                        );
                    }
                    for bedrock_id in bedrock_ids {
                        session.recipe_cache().add_java_to_bedrock_mapping(entry.id, bedrock_id);
                    }
                }
                RecipeDisplay::CraftingShapeless {
                    ingredients,
                    result,
                    result_count,
                } => {
                    let Some((combos, output)) =
                        translate_output_and_inputs(session, ingredients, *result, *result_count)
                    else {
                        continue;
                    };
                    let java_output = java_result_slot_display(*result, *result_count);

                    let mut bedrock_ids = Vec::with_capacity(combos.len());
                    for (i, inputs) in combos.iter().enumerate() {
                        let recipe_id = format!("{}_{}", entry.id, i);
                        let mut recipe = BedrockRecipeData::shapeless(
                            inputs.clone(),
                            vec![output.clone()],
                            Uuid::new_v4(),
                        );
                        recipe.recipe_id = recipe_id.clone();
                        recipe.tag = "crafting_table".to_string();
                        recipe.priority = 0;
                        recipe.net_id = net_id as u32;
                        recipe.requirement = RecipeUnlockingRequirement::invalid();
                        net_id += 1;

                        crafting_data_packet.crafting_data.push(recipe);
                        unlocked_recipes.push(recipe_id.clone());
                        bedrock_ids.push(recipe_id.clone());

                        let cached_net_id = crafting_data_packet.crafting_data.last().unwrap().net_id as i32;
                        session.recipe_cache().add_crafting_recipe(
                            cached_net_id,
                            CachedRecipeData::Shapeless(GeyserShapelessRecipe::new(
                                entry.id,
                                cached_net_id,
                                positions_to_slot_displays(ingredients),
                                java_output.clone(),
                            )),
                        );
                    }
                    for bedrock_id in bedrock_ids {
                        session.recipe_cache().add_java_to_bedrock_mapping(entry.id, bedrock_id);
                    }
                }
                RecipeDisplay::Furnace {
                    ingredient,
                    result,
                    result_count,
                } if session.protocol_version() >= BEDROCK_26_20_PROTOCOL => {
                    let furnace_type = FurnaceRecipeType::from_category(entry.category);
                    known_furnace_recipes.insert(furnace_type);

                    let recipe = GeyserShapelessRecipe::new_with_tag(
                        entry.id,
                        net_id,
                        positions_to_slot_displays(std::slice::from_ref(ingredient)),
                        java_result_slot_display(*result, *result_count),
                        furnace_type.tag(),
                    );
                    register_shapeless_recipe(
                        session,
                        recipe,
                        &mut crafting_data_packet,
                        &mut unlocked_recipes,
                        &mut net_id,
                    );
                }
                RecipeDisplay::Smithing {
                    template,
                    base,
                    addition,
                    result,
                    is_trim,
                } => {
                    if *is_trim {
                        // Skip these - Bedrock already knows about them from the TrimDataPacket.
                        continue;
                    }

                    let Some(output_bedrock) = translate_single_item(session, *result, 1) else {
                        continue;
                    };
                    if output_bedrock.is_empty() {
                        continue;
                    }

                    let templates = translate_ingredient_candidates(session, template);
                    let bases = translate_ingredient_candidates(session, base);
                    let additions = translate_ingredient_candidates(session, addition);
                    if templates.is_empty() || bases.is_empty() || additions.is_empty() {
                        continue;
                    }

                    let smithing_recipe_net_id = net_id;
                    let mut i = 0;
                    for tmpl in &templates {
                        for b in &bases {
                            for add in &additions {
                                let recipe_id = format!("{}_{}", entry.id, i);
                                i += 1;

                                let mut recipe = BedrockRecipeData {
                                    recipe_type: bedrock_protocol_rs::packet::CraftingDataType::SmithingTransform,
                                    recipe_id: recipe_id.clone(),
                                    tag: "smithing_table".to_string(),
                                    net_id: net_id as u32,
                                    inputs: vec![tmpl.clone(), b.clone(), add.clone()],
                                    outputs: vec![output_bedrock.to_item_data()],
                                    ..Default::default()
                                };
                                recipe.priority = 0;
                                net_id += 1;

                                crafting_data_packet.crafting_data.push(recipe);
                            }
                        }
                    }

                    session.recipe_cache().add_smithing_recipe(GeyserSmithingRecipe::new(
                        entry.id,
                        smithing_recipe_net_id,
                        first_slot_display(template),
                        first_slot_display(base),
                        first_slot_display(addition),
                        SlotDisplay::Item(*result),
                    ));
                }
                RecipeDisplay::Stonecutter
                | RecipeDisplay::Furnace { .. }
                | RecipeDisplay::Other => {
                    // Not handled by this translator - matches Java's JavaRecipeBookAddTranslator,
                    // except for its v975+ furnace workaround above.
                }
            }
        }

        if session.protocol_version() >= BEDROCK_26_20_PROTOCOL {
            // Bedrock 1.26.20+ crashes if there is no recipe at all for one of the three
            // furnace stations, so send a bogus stone->stone recipe for any station the
            // server didn't provide a real furnace recipe for. Very hacky, matches upstream's
            // own "FIXME please" on this block. Ported from upstream commit 0dbc38fa6.
            let stone_id = crate::item::items::STONE.java_id().expect("STONE has a Java id");
            for (i, furnace_type) in missing_furnace_types(&known_furnace_recipes)
                .into_iter()
                .enumerate()
            {
                let placeholder_id = i32::MIN + i as i32;
                let recipe = GeyserShapelessRecipe::new_with_tag(
                    placeholder_id,
                    net_id,
                    vec![SlotDisplay::Item(stone_id)],
                    SlotDisplay::Item(stone_id),
                    furnace_type.tag(),
                );
                register_shapeless_recipe(
                    session,
                    recipe,
                    &mut crafting_data_packet,
                    &mut unlocked_recipes,
                    &mut net_id,
                );
            }
        }

        if !unlocked_recipes.is_empty() {
            // Sending an empty list here will crash the client as of 1.20.60 - this was
            // definitely in the codebase the entire time and did not accidentally get
            // refactored out during Java 1.21.3. :)
            session.send_packet(&crafting_data_packet);
            let recipes_packet = if packet.replace {
                UnlockedRecipesPacket::initial(unlocked_recipes)
            } else {
                UnlockedRecipesPacket::newly_unlocked(unlocked_recipes)
            };
            session.send_packet(&recipes_packet);
        }
        session.set_last_recipe_net_id(net_id);
    }
}

fn register_shapeless_recipe(
    session: &GeyserSession,
    recipe: GeyserShapelessRecipe,
    crafting_data_packet: &mut CraftingDataPacket,
    unlocked_recipes: &mut Vec<String>,
    net_id: &mut i32,
) {
    let recipe_data = recipe.as_recipe_data(session);
    let mut bedrock_recipe_ids = Vec::with_capacity(recipe_data.len());

    for data in recipe_data {
        let recipe_id = data.recipe_id.clone();
        let recipe_net_id = data.net_id as i32;
        crafting_data_packet.crafting_data.push(data);
        unlocked_recipes.push(recipe_id.clone());
        bedrock_recipe_ids.push(recipe_id);
        session
            .recipe_cache()
            .add_crafting_recipe(recipe_net_id, CachedRecipeData::Shapeless(recipe.clone()));
        *net_id += 1;
    }

    session
        .recipe_cache()
        .set_java_to_bedrock_mapping(recipe.id, bedrock_recipe_ids);
}

/// Translate a recipe's output item and expand its ingredient positions into one or more
/// Bedrock recipe "combos" (see module doc for the composite-ingredient expansion algorithm).
///
/// Returns `None` if the recipe should be skipped entirely (invalid/unmapped output, or every
/// ingredient position is empty - both match Java's early-return checks in `combinations()`).
fn translate_output_and_inputs(
    session: &GeyserSession,
    ingredients: &[Vec<i32>],
    result: i32,
    result_count: i32,
) -> Option<(Vec<Vec<ItemDescriptorWithCount>>, bedrock_protocol_rs::packet::ItemData)> {
    let output_bedrock = translate_single_item(session, result, result_count)?;
    if output_bedrock.is_empty() {
        // Likely a modded item Bedrock will complain about.
        return None;
    }

    let positions: Vec<Vec<ItemDescriptorWithCount>> = ingredients
        .iter()
        .map(|ids| translate_ingredient_candidates(session, ids))
        .collect();

    let all_empty = positions.iter().all(|p| p.is_empty());
    if all_empty {
        // Crashes Bedrock 1.19.70 otherwise. Fixes GeyserMC/Geyser#3549.
        return None;
    }

    let combos = expand_ingredient_combinations(&positions);
    Some((combos, output_bedrock.to_item_data()))
}

/// Build the `SlotDisplay` used to cache a recipe's Java-side output for later matching
/// (the recipe cache stores Java-domain data, not the Bedrock-translated item).
fn java_result_slot_display(item_id: i32, count: i32) -> SlotDisplay {
    if count == 1 {
        SlotDisplay::Item(item_id)
    } else {
        SlotDisplay::ItemStack {
            item_id,
            count,
            components: None,
        }
    }
}

/// Translate a list of candidate Java item IDs for one ingredient slot into descriptors.
/// An empty input list produces the single-element `[EMPTY]` list, matching
/// `translateToInput`'s handling of `EmptySlotDisplay`/unresolvable tags.
fn translate_ingredient_candidates(
    session: &GeyserSession,
    item_ids: &[i32],
) -> Vec<ItemDescriptorWithCount> {
    if item_ids.is_empty() {
        return vec![ItemDescriptorWithCount::empty()];
    }
    item_ids
        .iter()
        .filter_map(|&id| from_item(session, id))
        .collect()
}

/// Matches Java's `fromItem`: item ID 0 (air) becomes the EMPTY sentinel, otherwise a
/// `DefaultDescriptor` built directly from the item mapping (not the full NBT-aware
/// `ItemTranslator`, matching Java exactly).
fn from_item(session: &GeyserSession, java_item_id: i32) -> Option<ItemDescriptorWithCount> {
    if java_item_id == 0 {
        return Some(ItemDescriptorWithCount::empty());
    }
    let mapping = session.item_mappings().get_mapping(java_item_id)?;
    // Note: aux_value is always 0 here - the item registry doesn't currently track a
    // Bedrock damage/aux value (Java's `mapping.getBedrockData()`); this only matters for a
    // small number of items (e.g. potions) that need a non-zero aux to render correctly.
    Some(ItemDescriptorWithCount::default_item_with_identifier(
        mapping.bedrock_runtime_id,
        0,
        mapping.bedrock_identifier.clone(),
        1,
    ))
}

fn translate_single_item(
    session: &GeyserSession,
    java_item_id: i32,
    count: i32,
) -> Option<crate::translator::item::BedrockItemData> {
    if java_item_id == 0 {
        return None;
    }
    let stack = GeyserItemStack::new(java_item_id, count.max(1));
    Some(ItemTranslator::translate_to_bedrock(session, &stack))
}

/// Expand ingredient-position candidate lists into one or more full "combos" (one descriptor per
/// position), matching Java's `combinations()`:
/// - If every position has exactly one candidate, there's exactly one combo.
/// - If some position has multiple candidates and the full cartesian product is small (<=500,
///   matching Java's cap), emit the full cartesian product as separate recipes.
/// - Otherwise, build `max(position lengths)` "uniform" recipes, where recipe `i` picks
///   candidate `i` (or the first candidate if a position is shorter), after sorting each
///   position's candidates by item ID (a simplification of Java's tag-aware comparator, which
///   also sorts item-tag descriptors first - not applicable here since only `DefaultDescriptor`s
///   are produced, see module doc).
fn expand_ingredient_combinations(
    positions: &[Vec<ItemDescriptorWithCount>],
) -> Vec<Vec<ItemDescriptorWithCount>> {
    let complex = positions.iter().any(|p| p.len() > 1);
    if !complex {
        return vec![positions.iter().map(|p| p[0].clone()).collect()];
    }

    let total_combinations: u64 = positions.iter().map(|p| p.len() as u64).product();
    if total_combinations <= 500 {
        return cartesian_product(positions);
    }

    let mut sorted_positions: Vec<Vec<ItemDescriptorWithCount>> = positions.to_vec();
    for position in &mut sorted_positions {
        position.sort_by_key(item_id_sort_key);
    }

    let total_simple_recipes = sorted_positions.iter().map(|p| p.len()).max().unwrap_or(1);
    (0..total_simple_recipes)
        .map(|i| {
            sorted_positions
                .iter()
                .map(|p| p.get(i).unwrap_or(&p[0]).clone())
                .collect()
        })
        .collect()
}

fn item_id_sort_key(item: &ItemDescriptorWithCount) -> i32 {
    match &item.descriptor {
        bedrock_protocol_rs::packet::ItemDescriptor::Default { item_id, .. } => *item_id,
        _ => 0,
    }
}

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

/// Build a `SlotDisplay` list (one per grid position) for `RecipeCache` storage, used when
/// Bedrock later asks to craft this recipe. Uses the first candidate per position (or `Empty`).
fn positions_to_slot_displays(ingredients: &[Vec<i32>]) -> Vec<SlotDisplay> {
    ingredients
        .iter()
        .map(|ids| match ids.as_slice() {
            [] => SlotDisplay::Empty,
            [single] => SlotDisplay::Item(*single),
            multiple => SlotDisplay::Composite(multiple.iter().map(|id| SlotDisplay::Item(*id)).collect()),
        })
        .collect()
}

fn first_slot_display(ids: &[i32]) -> SlotDisplay {
    match ids.first() {
        Some(id) => SlotDisplay::Item(*id),
        None => SlotDisplay::Empty,
    }
}

/// Which of the three furnace stations still need a placeholder recipe, in Java's
/// `FurnaceRecipeType.values()` order. Ported from upstream commit 0dbc38fa6's
/// `knownFurnaceRecipes` gap-fill loop in `JavaRecipeBookAddTranslator`.
fn missing_furnace_types(
    known: &std::collections::HashSet<FurnaceRecipeType>,
) -> Vec<FurnaceRecipeType> {
    [
        FurnaceRecipeType::Furnace,
        FurnaceRecipeType::BlastFurnace,
        FurnaceRecipeType::Smoker,
    ]
    .into_iter()
    .filter(|t| !known.contains(t))
    .collect()
}

impl JavaRecipeBookAddTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaRecipeBookAddTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundRecipeBookAddPacket {
            replace: false,
            entries: vec![],
        };
        assert!(!packet.replace);
    }

    #[test]
    fn test_expand_simple_single_candidate() {
        let positions = vec![
            vec![ItemDescriptorWithCount::default_item(1, 0, 1)],
            vec![ItemDescriptorWithCount::default_item(2, 0, 1)],
        ];
        let combos = expand_ingredient_combinations(&positions);
        assert_eq!(combos.len(), 1);
        assert_eq!(combos[0].len(), 2);
    }

    #[test]
    fn test_expand_cartesian_product_small() {
        let positions = vec![
            vec![
                ItemDescriptorWithCount::default_item(1, 0, 1),
                ItemDescriptorWithCount::default_item(2, 0, 1),
            ],
            vec![ItemDescriptorWithCount::default_item(3, 0, 1)],
        ];
        let combos = expand_ingredient_combinations(&positions);
        // 2 * 1 = 2 combinations
        assert_eq!(combos.len(), 2);
    }

    #[test]
    fn test_expand_uniform_fallback_when_too_large() {
        // 3 positions with 10 candidates each = 1000 combinations, over the 500 cap.
        let make_position = || {
            (0..10)
                .map(|i| ItemDescriptorWithCount::default_item(i, 0, 1))
                .collect::<Vec<_>>()
        };
        let positions = vec![make_position(), make_position(), make_position()];
        let combos = expand_ingredient_combinations(&positions);
        // Falls back to "uniform" recipes: one per candidate in the largest position (10).
        assert_eq!(combos.len(), 10);
        for combo in &combos {
            assert_eq!(combo.len(), 3);
        }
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

    /// Regression test for upstream commit 0dbc38fa6 ("Initial 26.30 Support"): Bedrock
    /// 1.26.20+ crashes if a station is missing a furnace recipe entirely, so every station the
    /// server didn't provide must get a placeholder.
    #[test]
    fn test_missing_furnace_types_fills_every_unseen_station() {
        let empty = std::collections::HashSet::new();
        assert_eq!(
            missing_furnace_types(&empty),
            vec![
                FurnaceRecipeType::Furnace,
                FurnaceRecipeType::BlastFurnace,
                FurnaceRecipeType::Smoker,
            ]
        );

        let mut only_furnace = std::collections::HashSet::new();
        only_furnace.insert(FurnaceRecipeType::Furnace);
        assert_eq!(
            missing_furnace_types(&only_furnace),
            vec![FurnaceRecipeType::BlastFurnace, FurnaceRecipeType::Smoker]
        );

        let all: std::collections::HashSet<_> = [
            FurnaceRecipeType::Furnace,
            FurnaceRecipeType::BlastFurnace,
            FurnaceRecipeType::Smoker,
        ]
        .into_iter()
        .collect();
        assert!(missing_furnace_types(&all).is_empty());
    }
}
