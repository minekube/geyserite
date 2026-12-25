//! Recipes in the form of Java, and what Bedrock gets for them
//!
//! Ported from: org/geysermc/geyser/inventory/recipe/GeyserRecipe.java
//! Ported from: org/geysermc/geyser/inventory/recipe/GeyserShapedRecipe.java
//! Ported from: org/geysermc/geyser/inventory/recipe/GeyserShapelessRecipe.java
//! Ported from: org/geysermc/geyser/inventory/recipe/GeyserSmithingRecipe.java
//! Ported from: org/geysermc/geyser/inventory/recipe/GeyserStonecutterData.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory/recipe

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    CraftingDataType, ItemData, ItemDescriptorWithCount, RecipeData as BedrockRecipeData,
    RecipeUnlockingRequirement,
};
use geyserite_protocol_java::data::ItemStackTemplate;
pub use geyserite_protocol_java::packets::clientbound::SlotDisplayData as SlotDisplay;
use parking_lot::RwLock;
use uuid::Uuid;

use super::recipe_util;
use super::GeyserItemStack;
use crate::registry::java::JavaRegistryProvider;
use crate::session::GeyserSession;
use crate::util::inventory_utils::accepts_as_input;

/// A crafting recipe where the place of each ingredient matters
#[derive(Debug, Clone)]
pub struct GeyserShapedRecipe {
    /// Recipe book / synthesized-recipe ID (Java `id`). Used only as the Bedrock recipe-id
    /// string prefix in [`Self::as_recipe_data`]; unrelated to the [`RecipeCache`] hashmap key
    /// (that's the Bedrock net ID, tracked separately - see `net_id`).
    pub id: i32,
    /// The first Bedrock network ID assigned to this recipe (Java `netId`). If
    /// [`Self::as_recipe_data`] expands into multiple combos, combo `i` gets `net_id + i`.
    pub net_id: i32,
    /// Recipe grid width (1-3)
    pub width: i32,
    /// Recipe grid height (1-3)
    pub height: i32,
    /// Ingredients in row-major order
    pub ingredients: Vec<SlotDisplay>,
    /// Recipe output
    pub output: SlotDisplay,
}

impl GeyserShapedRecipe {
    /// Create a new shaped recipe
    pub fn new(
        id: i32,
        net_id: i32,
        width: i32,
        height: i32,
        ingredients: Vec<SlotDisplay>,
        output: SlotDisplay,
    ) -> Self {
        Self {
            id,
            net_id,
            width,
            height,
            ingredients,
            output,
        }
    }

    /// Convert to Bedrock `RecipeData`, expanding ambiguous ingredient positions into one or
    /// more concrete recipes (see [`recipe_util::combinations`]).
    ///
    /// Ported from: `GeyserShapedRecipe.asRecipeData(GeyserSession)`.
    pub fn as_recipe_data(&self, session: &GeyserSession) -> Vec<BedrockRecipeData> {
        let Some((combos, output)) = recipe_util::combinations(session, &self.output, &self.ingredients) else {
            return Vec::new();
        };

        combos
            .into_iter()
            .enumerate()
            .map(|(i, inputs)| {
                let mut recipe =
                    BedrockRecipeData::shaped(self.width, self.height, inputs, vec![output.clone()], Uuid::new_v4());
                recipe.recipe_id = format!("{}_{}", self.id, i);
                recipe.tag = "crafting_table".to_string();
                recipe.priority = 0;
                recipe.net_id = (self.net_id + i as i32) as u32;
                // Java matches shaped recipes against the mirrored pattern as well.
                recipe.assume_symmetry = true;
                recipe.requirement = RecipeUnlockingRequirement::invalid();
                recipe
            })
            .collect()
    }
}

/// A crafting recipe where only the ingredients matter. Bedrock wants furnace recipes like that
/// as well.
#[derive(Debug, Clone)]
pub struct GeyserShapelessRecipe {
    /// Recipe book / synthesized-recipe ID (Java `id`). See [`GeyserShapedRecipe::id`].
    pub id: i32,
    /// The first Bedrock network ID assigned to this recipe. See [`GeyserShapedRecipe::net_id`].
    pub net_id: i32,
    /// Required ingredients (any position)
    pub ingredients: Vec<SlotDisplay>,
    /// Recipe output
    pub output: SlotDisplay,
    /// Bedrock crafting station tag.
    pub tag: String,
}

impl GeyserShapelessRecipe {
    /// Create a new shapeless recipe
    pub fn new(id: i32, net_id: i32, ingredients: Vec<SlotDisplay>, output: SlotDisplay) -> Self {
        Self::new_with_tag(id, net_id, ingredients, output, "crafting_table")
    }

    /// Create a shapeless recipe for a specific Bedrock crafting station.
    ///
    /// Ported from the 26.2 `GeyserShapelessRecipe` furnace constructor/tag field.
    pub fn new_with_tag(
        id: i32,
        net_id: i32,
        ingredients: Vec<SlotDisplay>,
        output: SlotDisplay,
        tag: impl Into<String>,
    ) -> Self {
        Self {
            id,
            net_id,
            ingredients,
            output,
            tag: tag.into(),
        }
    }

    /// Convert to Bedrock `RecipeData`, expanding ambiguous ingredient positions into one or
    /// more concrete recipes (see [`recipe_util::combinations`]).
    ///
    /// Ported from: `GeyserShapelessRecipe.asRecipeData(GeyserSession)`.
    pub fn as_recipe_data(&self, session: &GeyserSession) -> Vec<BedrockRecipeData> {
        let Some((combos, output)) = recipe_util::combinations(session, &self.output, &self.ingredients) else {
            return Vec::new();
        };

        combos
            .into_iter()
            .enumerate()
            .map(|(i, inputs)| {
                let mut recipe = BedrockRecipeData::shapeless(inputs, vec![output.clone()], Uuid::new_v4());
                recipe.recipe_id = format!("{}_{}", self.id, i);
                recipe.tag = self.tag.clone();
                recipe.priority = 0;
                recipe.net_id = (self.net_id + i as i32) as u32;
                recipe.requirement = RecipeUnlockingRequirement::invalid();
                recipe
            })
            .collect()
    }
}

/// Bedrock furnace station selected by a Java recipe-book category.
///
/// Ported from `GeyserShapelessRecipe.FurnaceRecipeType` at Geyser `fac896ef3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FurnaceRecipeType {
    Furnace,
    BlastFurnace,
    Smoker,
}

impl FurnaceRecipeType {
    pub fn from_category(category: i32) -> Self {
        match category {
            7 | 8 => Self::BlastFurnace,
            9 | 12 => Self::Smoker,
            // Furnace categories are 4, 5, and 6. Java deliberately also falls back to
            // furnace for unknown categories.
            _ => Self::Furnace,
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Furnace => "furnace",
            Self::BlastFurnace => "blast_furnace",
            Self::Smoker => "smoker",
        }
    }
}

/// A recipe of the smithing table
///
/// Ported from: `GeyserSmithingRecipe.Transform` and `GeyserSmithingRecipe.Trim`
#[derive(Debug, Clone)]
pub struct GeyserSmithingRecipe {
    /// The id on Java, or a random one for a recipe that was learned from its result
    pub id: i32,
    /// The first Bedrock network ID assigned to this recipe. See [`GeyserShapedRecipe::net_id`].
    pub net_id: i32,
    pub template: SlotDisplay,
    /// For example diamond armor
    pub base: SlotDisplay,
    /// For example a netherite ingot
    pub addition: SlotDisplay,
    /// `None` for a trim, as the client makes these results itself
    pub output: Option<SlotDisplay>,
}

impl GeyserSmithingRecipe {
    pub fn is_trim(&self) -> bool {
        self.output.is_none()
    }

    /// Whether the smithing table shows this recipe with these items.
    ///
    /// Ported from: `GeyserSmithingRecipe.matches`
    pub fn matches(
        &self,
        registries: &JavaRegistryProvider,
        template: &GeyserItemStack,
        input: &GeyserItemStack,
        material: &GeyserItemStack,
    ) -> bool {
        accepts_as_input(registries, &self.base, input)
            && accepts_as_input(registries, &self.addition, material)
            && accepts_as_input(registries, &self.template, template)
    }

    /// The recipes that Bedrock gets for this one: one for every combination of the items.
    ///
    /// Ported from: `GeyserSmithingRecipe.asRecipeData`
    pub fn as_recipe_data(&self, session: &GeyserSession) -> Vec<BedrockRecipeData> {
        let (recipe_type, outputs) = match &self.output {
            None => (CraftingDataType::SmithingTrim, Vec::new()),
            Some(output) => {
                let Some((_, output)) = recipe_util::translate_to_output(session, output) else {
                    return Vec::new();
                };
                (CraftingDataType::SmithingTransform, vec![output.to_item_data()])
            }
        };
        let inputs = [&self.template, &self.base, &self.addition]
            .map(|display| recipe_util::translate_to_input(session, display));
        let count = inputs.iter().flatten().fold(1, |count: usize, it| count.saturating_mul(it.len()));
        if !session.recipe_cache().spend_recipes(count, inputs.len(), outputs.first()) {
            return Vec::new();
        }
        let [Some(templates), Some(bases), Some(additions)] = inputs else { return Vec::new() };

        let mut recipe_data = Vec::new();
        for template in &templates {
            for base in &bases {
                for addition in &additions {
                    let i = recipe_data.len() as i32;
                    // Note: vanilla inputs use aux value of Short.MAX_VALUE
                    recipe_data.push(BedrockRecipeData {
                        recipe_type,
                        recipe_id: format!("{}_{}", self.id, i),
                        tag: "smithing_table".to_string(),
                        net_id: (self.net_id + i) as u32,
                        inputs: vec![template.clone(), base.clone(), addition.clone()],
                        outputs: outputs.clone(),
                        priority: 0,
                        ..Default::default()
                    });
                }
            }
        }
        recipe_data
    }
}

/// A recipe of the stonecutter
#[derive(Debug, Clone)]
pub struct GeyserStonecutterData {
    /// The button that has to be pressed for this output
    pub button_id: i32,
    /// The expected output
    pub output: ItemStackTemplate,
}

/// A recipe that can be crafted by its network id. The ones for smithing never are.
#[derive(Debug, Clone)]
pub enum RecipeData {
    Shaped(GeyserShapedRecipe),
    Shapeless(GeyserShapelessRecipe),
}

impl RecipeData {
    /// The first Bedrock network ID of the recipe
    pub fn net_id(&self) -> i32 {
        match self {
            RecipeData::Shaped(r) => r.net_id,
            RecipeData::Shapeless(r) => r.net_id,
        }
    }

    pub fn result(&self) -> &SlotDisplay {
        match self {
            RecipeData::Shaped(r) => &r.output,
            RecipeData::Shapeless(r) => &r.output,
        }
    }

    /// The recipes that Bedrock gets for this one
    pub fn as_recipe_data(&self, session: &GeyserSession) -> Vec<BedrockRecipeData> {
        match self {
            RecipeData::Shaped(recipe) => recipe.as_recipe_data(session),
            RecipeData::Shapeless(recipe) => recipe.as_recipe_data(session),
        }
    }
}

/// How much memory the recipes that a client knows at a time may need. One recipe of the server can
/// become one for Bedrock for every combination of its items, and one item tag with everything in it
/// is a few bytes in a packet, so a small packet could need all of our memory otherwise.
///
/// Vanilla has 1,600 recipes with 9,500 ingredients (1.21.8, every variant counted), which are less
/// than 3 MiB. This leaves room for ten times as many.
const MAX_RECIPE_BYTES: usize = 32 << 20;

/// What a recipe for Bedrock needs without its items, with its names and what we remember of it
pub(crate) const RECIPE_BYTES: usize = size_of::<BedrockRecipeData>() + 100;

/// What an ingredient needs with its identifier
pub(crate) const INPUT_BYTES: usize = size_of::<ItemDescriptorWithCount>() + 32;

/// What the result of a recipe needs besides its fields
fn output_bytes(item: &ItemData) -> usize {
    let blocks = item.can_place.iter().chain(&item.can_break);
    item.nbt_data.len() + blocks.map(|it| size_of::<String>() + it.len()).sum::<usize>()
}

/// Recipe cache for a session
///
/// Stores all recipes known to this player session, mapping between
/// Java and Bedrock recipe identifiers.
pub struct RecipeCache {
    /// Mapping from Java recipe network ID to Bedrock recipe IDs
    /// One Java recipe can map to multiple Bedrock recipes (due to ingredient expansion)
    java_to_bedrock_ids: RwLock<HashMap<i32, Vec<String>>>,

    /// Crafting recipes by Bedrock network ID
    crafting_recipes: RwLock<HashMap<i32, Arc<RecipeData>>>,

    /// Stonecutter recipes by Bedrock network ID
    stonecutter_recipes: RwLock<HashMap<i32, GeyserStonecutterData>>,

    /// Smithing recipes (stored as list, not by ID)
    smithing_recipes: RwLock<Vec<GeyserSmithingRecipe>>,

    /// Whether `JavaUpdateRecipesTranslator` has run at least once this connection.
    ///
    /// Ported from Java's `session.getStonecutterRecipes() != null` null-check
    /// (`JavaFinishConfigurationTranslator`): Java's `stonecutterRecipes` field starts as
    /// `null` and is only set once `JavaUpdateRecipesTranslator` runs, so checking `!= null`
    /// distinguishes "recipes were never received yet" (e.g. auth-screen edge case, see
    /// upstream TODO) from "recipes were received and are just empty". `stonecutter_recipes`
    /// being empty doesn't carry that distinction for us, hence this explicit flag.
    has_received_recipes: AtomicBool,

    /// Whether the next Java update-recipes packet must first rebuild the Bedrock client's base
    /// recipe set. This starts true, is cleared by finish-configuration's base packet, and is
    /// set true after every update because its dynamic recipe contents may differ.
    clean_recipes_required: AtomicBool,

    /// How much is left of [`MAX_RECIPE_BYTES`]
    bytes_left: AtomicUsize,
}

impl RecipeCache {
    /// Create a new recipe cache
    pub fn new() -> Self {
        Self {
            java_to_bedrock_ids: RwLock::new(HashMap::new()),
            crafting_recipes: RwLock::new(HashMap::new()),
            stonecutter_recipes: RwLock::new(HashMap::new()),
            smithing_recipes: RwLock::new(Vec::new()),
            has_received_recipes: AtomicBool::new(false),
            clean_recipes_required: AtomicBool::new(true),
            bytes_left: AtomicUsize::new(MAX_RECIPE_BYTES),
        }
    }

    /// Has to be asked before something is made of the recipes of the server. Once they have needed
    /// too much this is always false, until the server sends its recipes anew.
    pub(crate) fn spend(&self, bytes: usize) -> bool {
        let left = self.bytes_left.load(Ordering::Relaxed);
        self.bytes_left.store(left.saturating_sub(bytes), Ordering::Relaxed);
        if left > 0 && bytes > left {
            tracing::warn!("The recipes of the server need more than {MAX_RECIPE_BYTES} bytes, ignoring the rest");
        }
        bytes <= left && left > 0
    }

    /// Whether [`Self::spend`] has refused something
    pub(crate) fn is_full(&self) -> bool {
        self.bytes_left.load(Ordering::Relaxed) == 0
    }

    /// [`Self::spend`] for recipes with the same result
    pub(crate) fn spend_recipes(&self, count: usize, inputs: usize, output: Option<&ItemData>) -> bool {
        let output = output.map_or(0, output_bytes);
        self.spend(count.saturating_mul(RECIPE_BYTES + inputs * INPUT_BYTES + output))
    }

    /// [`Self::spend`] for the result of a recipe that is paid already
    pub(crate) fn spend_output(&self, output: &ItemData) -> bool {
        self.spend(output_bytes(output))
    }

    /// Replace the complete Bedrock ID list for a Java recipe, including an empty list.
    ///
    /// Java's `javaToBedrockRecipeIds.put(...)` records furnace recipes even when their slot
    /// displays cannot be expanded. Preserving an empty entry is important for deduplication.
    pub fn set_java_to_bedrock_mapping(&self, java_id: i32, bedrock_ids: Vec<String>) {
        self.java_to_bedrock_ids
            .write()
            .insert(java_id, bedrock_ids);
    }

    /// Whether a Java recipe ID has already been registered, including recipes whose translated
    /// Bedrock ID list is empty.
    ///
    /// Ported from: `JavaRecipeBookAddTranslator`'s `javaToBedrockRecipeIds.containsKey(contents.id())`
    /// dedup check (upstream commit ba8eabb91e4efecbf8055b9570ed86ff71c893e8, "Fix stonecutter
    /// recipes being registered multiple times (#6150)"). Without this, a `ClientboundRecipeBookAddPacket`
    /// resent for a recipe we already translated (e.g. after a dimension-change reconfigure)
    /// would register duplicate Bedrock recipe entries.
    pub fn has_java_recipe(&self, java_id: i32) -> bool {
        self.java_to_bedrock_ids.read().contains_key(&java_id)
    }

    /// Get Bedrock recipe IDs for a Java recipe ID
    pub fn get_bedrock_ids(&self, java_id: i32) -> Vec<String> {
        self.java_to_bedrock_ids
            .read()
            .get(&java_id)
            .cloned()
            .unwrap_or_default()
    }

    /// Add a crafting recipe
    pub fn add_crafting_recipe(&self, net_id: i32, recipe: impl Into<Arc<RecipeData>>) {
        self.crafting_recipes.write().insert(net_id, recipe.into());
    }

    /// Get a crafting recipe by network ID
    pub fn get_crafting_recipe(&self, net_id: i32) -> Option<Arc<RecipeData>> {
        self.crafting_recipes.read().get(&net_id).cloned()
    }

    /// Get a snapshot of all currently-known crafting recipes.
    ///
    /// Ported from: `session.getCraftingRecipes().values()`, iterated by
    /// `InventoryUtils.getValidRecipe` to find a recipe matching the player's current
    /// crafting-grid contents.
    pub fn crafting_recipes(&self) -> Vec<Arc<RecipeData>> {
        self.crafting_recipes.read().values().cloned().collect()
    }

    /// Replaces the stonecutter recipes with those of a new recipe update
    pub fn set_stonecutter_recipes(&self, recipes: HashMap<i32, GeyserStonecutterData>) {
        *self.stonecutter_recipes.write() = recipes;
        self.has_received_recipes.store(true, Ordering::Release);
    }

    /// Get a stonecutter recipe by network ID
    pub fn get_stonecutter_recipe(&self, net_id: i32) -> Option<GeyserStonecutterData> {
        self.stonecutter_recipes.read().get(&net_id).cloned()
    }

    /// Add a smithing recipe
    pub fn add_smithing_recipe(&self, recipe: GeyserSmithingRecipe) {
        self.smithing_recipes.write().push(recipe);
    }

    /// Get all smithing recipes
    pub fn smithing_recipes(&self) -> Vec<GeyserSmithingRecipe> {
        self.smithing_recipes.read().clone()
    }

    /// Whether recipes have ever been received this connection.
    ///
    /// Ported from Java's `session.getStonecutterRecipes() != null` check.
    pub fn has_received_recipes(&self) -> bool {
        self.has_received_recipes.load(Ordering::Acquire)
    }

    pub fn clean_recipes_required(&self) -> bool {
        self.clean_recipes_required.load(Ordering::Acquire)
    }

    pub fn set_clean_recipes_required(&self, required: bool) {
        self.clean_recipes_required.store(required, Ordering::Release);
    }

    /// Forgets the recipes that Java sends again with its recipe book after a recipe update, where
    /// the same recipe may have another id than before.
    pub fn clear_recipe_book(&self) {
        self.java_to_bedrock_ids.write().clear();
        self.crafting_recipes.write().clear();
        self.smithing_recipes.write().clear();
        self.bytes_left.store(MAX_RECIPE_BYTES, Ordering::Relaxed);
    }

    /// Clear only the crafting/stonecutter/smithing/recipe-id caches, matching
    /// `JavaFinishConfigurationTranslator`'s reconfigure branch (`getCraftingRecipes().clear();
    /// getJavaToBedrockRecipeIds().clear(); getSmithingRecipes().clear();
    /// getStonecutterRecipes().clear();`). Unlike `clear()`, this does not reset
    /// `has_received_recipes` (Java's field stays non-null, just becomes an empty map) or the
    /// recipe net ID counter (that is handled separately by the caller, matching Java resetting
    /// `session.getLastRecipeNetId()` directly rather than through this cache).
    pub fn clear_registered_recipes(&self) {
        self.java_to_bedrock_ids.write().clear();
        self.crafting_recipes.write().clear();
        self.stonecutter_recipes.write().clear();
        self.smithing_recipes.write().clear();
        self.bytes_left.store(MAX_RECIPE_BYTES, Ordering::Relaxed);
    }

}

impl Default for RecipeCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_recipe_state_matches_java_session_lifecycle() {
        let cache = RecipeCache::new();
        assert!(cache.clean_recipes_required());
        cache.set_clean_recipes_required(false);
        assert!(!cache.clean_recipes_required());
        cache.set_clean_recipes_required(true);
        assert!(cache.clean_recipes_required());
    }

    #[test]
    fn test_shapeless_recipe_uses_custom_station_tag() {
        let recipe = GeyserShapelessRecipe::new_with_tag(
            0,
            0,
            vec![SlotDisplay::Item(1)],
            SlotDisplay::Item(2),
            "blast_furnace",
        );

        assert_eq!(recipe.tag, "blast_furnace");
    }

    #[test]
    fn test_furnace_recipe_categories_match_java() {
        for category in [4, 5, 6, -1, 100] {
            assert_eq!(
                FurnaceRecipeType::from_category(category),
                FurnaceRecipeType::Furnace
            );
        }
        for category in [7, 8] {
            assert_eq!(
                FurnaceRecipeType::from_category(category),
                FurnaceRecipeType::BlastFurnace
            );
        }
        for category in [9, 12] {
            assert_eq!(
                FurnaceRecipeType::from_category(category),
                FurnaceRecipeType::Smoker
            );
        }
        assert_eq!(FurnaceRecipeType::Furnace.tag(), "furnace");
        assert_eq!(FurnaceRecipeType::BlastFurnace.tag(), "blast_furnace");
        assert_eq!(FurnaceRecipeType::Smoker.tag(), "smoker");
    }

    #[test]
    fn crafting_recipes_are_found_by_their_network_id() {
        let cache = RecipeCache::new();
        let recipe = GeyserShapelessRecipe::new(0, 1, vec![SlotDisplay::Item(1)], SlotDisplay::Item(2));
        cache.add_crafting_recipe(1, RecipeData::Shapeless(recipe));
        assert!(cache.get_crafting_recipe(1).is_some());
        assert!(cache.get_crafting_recipe(2).is_none());
    }

    /// Regression test for upstream commit ba8eabb91e4efecbf8055b9570ed86ff71c893e8, "Fix
    /// stonecutter recipes being registered multiple times (#6150)": once a Java recipe ID has
    /// been registered, `has_java_recipe` must report it so `JavaRecipeBookAddTranslator` can
    /// skip re-registering it if the server resends `ClientboundRecipeBookAddPacket`.
    #[test]
    fn test_has_java_recipe_dedup() {
        let cache = RecipeCache::new();
        assert!(!cache.has_java_recipe(42));

        cache.set_java_to_bedrock_mapping(42, vec!["recipe_42_0".to_string()]);
        assert!(cache.has_java_recipe(42));
        assert!(!cache.has_java_recipe(43));

        cache.set_java_to_bedrock_mapping(44, Vec::new());
        assert!(cache.has_java_recipe(44));
        assert!(cache.get_bedrock_ids(44).is_empty());
    }

    /// Regression test for `JavaFinishConfigurationTranslator`'s reconfigure branch (same
    /// upstream commit): recipes must only be cleared once they've actually been received
    /// (Java's `getStonecutterRecipes() != null` guard), and `clear_registered_recipes` must not
    /// disturb `has_received_recipes` itself (Java's field stays non-null, just becomes empty).
    #[test]
    fn test_clear_registered_recipes_preserves_received_flag() {
        let cache = RecipeCache::new();
        assert!(!cache.has_received_recipes());

        cache.set_java_to_bedrock_mapping(1, vec!["recipe_1_0".to_string()]);
        let output = ItemStackTemplate {
            item_id: 1,
            count: 1,
            data_components: Default::default(),
        };
        let recipe = GeyserStonecutterData { button_id: 0, output };
        cache.set_stonecutter_recipes(HashMap::from([(5, recipe)]));
        assert!(cache.has_received_recipes());

        cache.clear_registered_recipes();
        assert!(!cache.has_java_recipe(1));
        assert!(cache.get_stonecutter_recipe(5).is_none());
        // Still "received" - just empty, matching Java's null-vs-empty-map distinction.
        assert!(cache.has_received_recipes());
    }
}
