//! Recipe data structures for Java to Bedrock translation
//!
//! Ported from: org/geysermc/geyser/inventory/recipe/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory/recipe
//!
//! These structures store compact recipe data used when translating between
//! Java and Bedrock recipe systems.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use geyserite_protocol_java::data::DataComponents;
use parking_lot::RwLock;
use uuid::Uuid;

use super::recipe_util;
use crate::session::GeyserSession;

/// Slot display - represents an ingredient or result slot
///
/// Ported from: MCProtocolLib's SlotDisplay types
#[derive(Debug, Clone, PartialEq)]
pub enum SlotDisplay {
    /// Empty slot (no ingredient required)
    Empty,
    /// Single item by ID
    Item(i32),
    /// ItemStack with count and real item components (built from a *live* `GeyserItemStack`,
    /// e.g. via [`crate::inventory::GeyserItemStack::as_ingredient`] - as opposed to `Item`,
    /// which is used when the stack has no non-base components to preserve).
    ItemStack {
        item_id: i32,
        count: i32,
        components: Option<DataComponents>,
    },
    /// Tag-based ingredient (e.g., "minecraft:planks")
    Tag(String),
    /// Composite slot with multiple options
    Composite(Vec<SlotDisplay>),
    /// Item with remainder (like milk bucket returning bucket)
    WithRemainder {
        input: Box<SlotDisplay>,
        remainder: Box<SlotDisplay>,
    },
    /// Dyes the target display with the given dye. New in protocol 775 (26.1).
    ///
    /// Ported from: `DyedSlotDisplay.java` (MCProtocolLib), consumed by
    /// [`crate::inventory::GeyserItemStack::from_slot_display`]'s `Dyed` handling.
    Dyed {
        dye: Box<SlotDisplay>,
        target: Box<SlotDisplay>,
    },
    /// Only valid if the resolved item stack has the given data component present. New in
    /// protocol 775 (26.1).
    ///
    /// `component_id` is the raw `DataComponentType<?>` registry ID - matches
    /// `geyserite_protocol_java::data::SlotDisplayData::OnlyWithComponent`'s wire
    /// representation (this codebase doesn't model every `DataComponentType` variant as a
    /// dedicated field, see that type's own doc comment).
    ///
    /// Ported from: `OnlyWithComponentSlotDisplay.java` (MCProtocolLib).
    OnlyWithComponent {
        source: Box<SlotDisplay>,
        component_id: i32,
    },
    /// Any potion variant of the wrapped display (e.g. any tipped arrow). New in protocol 775
    /// (26.1).
    ///
    /// Ported from: `WithAnyPotionSlotDisplay.java` (MCProtocolLib).
    WithAnyPotion(Box<SlotDisplay>),
}

impl SlotDisplay {
    /// Check if this slot is empty
    pub fn is_empty(&self) -> bool {
        matches!(self, SlotDisplay::Empty)
    }

    /// Get the item ID if this is a simple item display
    pub fn item_id(&self) -> Option<i32> {
        match self {
            SlotDisplay::Item(id) => Some(*id),
            SlotDisplay::ItemStack { item_id, .. } => Some(*item_id),
            _ => None,
        }
    }
}

impl Default for SlotDisplay {
    fn default() -> Self {
        Self::Empty
    }
}

/// Trait for all recipe types
///
/// Ported from: GeyserRecipe.java
pub trait GeyserRecipe: Send + Sync {
    /// Whether the recipe is shaped (specific positions matter)
    fn is_shaped(&self) -> bool;

    /// Get the recipe result
    fn result(&self) -> &SlotDisplay;
}

/// Shaped crafting recipe
///
/// Ported from: GeyserShapedRecipe.java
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

    /// Get ingredients for a specific row and column
    pub fn get_ingredient(&self, row: i32, col: i32) -> Option<&SlotDisplay> {
        if row >= 0 && row < self.height && col >= 0 && col < self.width {
            let index = (row * self.width + col) as usize;
            self.ingredients.get(index)
        } else {
            None
        }
    }

    /// Convert to Bedrock `RecipeData`, expanding ambiguous ingredient positions into one or
    /// more concrete recipes (see [`recipe_util::combinations`]).
    ///
    /// Ported from: `GeyserShapedRecipe.asRecipeData(GeyserSession)`.
    pub fn as_recipe_data(&self, session: &GeyserSession) -> Vec<bedrock_protocol_rs::packet::RecipeData> {
        use bedrock_protocol_rs::packet::{RecipeData as BedrockRecipeData, RecipeUnlockingRequirement};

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

impl GeyserRecipe for GeyserShapedRecipe {
    fn is_shaped(&self) -> bool {
        true
    }

    fn result(&self) -> &SlotDisplay {
        &self.output
    }
}

/// Shapeless crafting recipe
///
/// Ported from: GeyserShapelessRecipe.java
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
    pub fn as_recipe_data(&self, session: &GeyserSession) -> Vec<bedrock_protocol_rs::packet::RecipeData> {
        use bedrock_protocol_rs::packet::{RecipeData as BedrockRecipeData, RecipeUnlockingRequirement};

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

impl GeyserRecipe for GeyserShapelessRecipe {
    fn is_shaped(&self) -> bool {
        false
    }

    fn result(&self) -> &SlotDisplay {
        &self.output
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

/// Smithing table recipe (1.20+)
///
/// Ported from: GeyserSmithingRecipe.java
#[derive(Debug, Clone)]
pub struct GeyserSmithingRecipe {
    /// Recipe book / synthesized-recipe ID (Java `id`). See [`GeyserShapedRecipe::id`].
    pub id: i32,
    /// The first Bedrock network ID assigned to this recipe. See [`GeyserShapedRecipe::net_id`].
    pub net_id: i32,
    /// Template slot (smithing template item)
    pub template: SlotDisplay,
    /// Base item slot (e.g., diamond armor)
    pub base: SlotDisplay,
    /// Addition slot (e.g., netherite ingot)
    pub addition: SlotDisplay,
    /// Recipe output
    pub output: SlotDisplay,
}

impl GeyserSmithingRecipe {
    /// Create a new smithing recipe
    pub fn new(
        id: i32,
        net_id: i32,
        template: SlotDisplay,
        base: SlotDisplay,
        addition: SlotDisplay,
        output: SlotDisplay,
    ) -> Self {
        Self {
            id,
            net_id,
            template,
            base,
            addition,
            output,
        }
    }

    /// Convert to Bedrock `RecipeData` - one entry per (template, base, addition) candidate
    /// combination.
    ///
    /// Ported from: `GeyserSmithingRecipe.asRecipeData(GeyserSession)`.
    pub fn as_recipe_data(&self, session: &GeyserSession) -> Vec<bedrock_protocol_rs::packet::RecipeData> {
        use bedrock_protocol_rs::packet::RecipeData as BedrockRecipeData;

        let Some((_, output)) = recipe_util::translate_to_output(session, &self.output) else {
            return Vec::new();
        };
        let Some(templates) = recipe_util::translate_to_input(session, &self.template) else {
            return Vec::new();
        };
        let Some(bases) = recipe_util::translate_to_input(session, &self.base) else {
            return Vec::new();
        };
        let Some(additions) = recipe_util::translate_to_input(session, &self.addition) else {
            return Vec::new();
        };

        let output = output.to_item_data();
        let mut recipe_data = Vec::new();
        let mut i = 0i32;
        for template in &templates {
            for base in &bases {
                for addition in &additions {
                    // Note: vanilla inputs use aux value of Short.MAX_VALUE - matches Java's
                    // comment; not replicated here as the aux value already comes straight
                    // through from the live item's real translated damage/aux (see
                    // `recipe_util::descriptor_from_bedrock_item`), same simplification already
                    // accepted elsewhere in this codebase for aux-value fidelity.
                    recipe_data.push(BedrockRecipeData {
                        recipe_type: bedrock_protocol_rs::packet::CraftingDataType::SmithingTransform,
                        recipe_id: format!("{}_{}", self.id, i),
                        tag: "smithing_table".to_string(),
                        net_id: (self.net_id + i) as u32,
                        inputs: vec![template.clone(), base.clone(), addition.clone()],
                        outputs: vec![output.clone()],
                        priority: 0,
                        ..Default::default()
                    });
                    i += 1;
                }
            }
        }
        recipe_data
    }
}

impl GeyserRecipe for GeyserSmithingRecipe {
    fn is_shaped(&self) -> bool {
        false // Smithing recipes don't have shape
    }

    fn result(&self) -> &SlotDisplay {
        &self.output
    }
}

/// Stonecutter recipe data
///
/// Ported from: GeyserStonecutterData.java
///
/// The buttonId represents which button in the stonecutter UI
/// should be pressed to produce this output.
#[derive(Debug, Clone)]
pub struct GeyserStonecutterData {
    /// The button ID in the stonecutter UI (0-indexed)
    pub button_id: i32,
    /// The expected output item
    pub output: Option<ItemStackData>,
}

impl GeyserStonecutterData {
    /// Create new stonecutter data
    pub fn new(button_id: i32, output: Option<ItemStackData>) -> Self {
        Self { button_id, output }
    }
}

/// Simple ItemStack data for recipe outputs
#[derive(Debug, Clone)]
pub struct ItemStackData {
    pub item_id: i32,
    pub count: i32,
    pub nbt: Option<Vec<u8>>,
}

impl ItemStackData {
    pub fn new(item_id: i32, count: i32) -> Self {
        Self {
            item_id,
            count,
            nbt: None,
        }
    }

    pub fn with_nbt(item_id: i32, count: i32, nbt: Vec<u8>) -> Self {
        Self {
            item_id,
            count,
            nbt: Some(nbt),
        }
    }
}

/// Enum wrapper for all recipe types
#[derive(Debug, Clone)]
pub enum RecipeData {
    Shaped(GeyserShapedRecipe),
    Shapeless(GeyserShapelessRecipe),
    Smithing(GeyserSmithingRecipe),
}

impl RecipeData {
    pub fn is_shaped(&self) -> bool {
        match self {
            RecipeData::Shaped(_) => true,
            RecipeData::Shapeless(_) => false,
            RecipeData::Smithing(_) => false,
        }
    }

    pub fn result(&self) -> &SlotDisplay {
        match self {
            RecipeData::Shaped(r) => &r.output,
            RecipeData::Shapeless(r) => &r.output,
            RecipeData::Smithing(r) => &r.output,
        }
    }

    /// Convert the cached recipe back into the Bedrock recipe entries that were originally
    /// registered. Used when a clean recipe packet must rebuild the client's complete cache.
    pub fn as_recipe_data(
        &self,
        session: &GeyserSession,
    ) -> Vec<bedrock_protocol_rs::packet::RecipeData> {
        match self {
            RecipeData::Shaped(recipe) => recipe.as_recipe_data(session),
            RecipeData::Shapeless(recipe) => recipe.as_recipe_data(session),
            RecipeData::Smithing(recipe) => recipe.as_recipe_data(session),
        }
    }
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
    crafting_recipes: RwLock<HashMap<i32, RecipeData>>,

    /// Stonecutter recipes by Bedrock network ID
    stonecutter_recipes: RwLock<HashMap<i32, GeyserStonecutterData>>,

    /// Smithing recipes (stored as list, not by ID)
    smithing_recipes: RwLock<Vec<GeyserSmithingRecipe>>,

    /// Counter for generating unique Bedrock recipe network IDs
    next_recipe_net_id: AtomicI32,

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
}

impl RecipeCache {
    /// Create a new recipe cache
    pub fn new() -> Self {
        Self {
            java_to_bedrock_ids: RwLock::new(HashMap::new()),
            crafting_recipes: RwLock::new(HashMap::new()),
            stonecutter_recipes: RwLock::new(HashMap::new()),
            smithing_recipes: RwLock::new(Vec::new()),
            next_recipe_net_id: AtomicI32::new(1),
            has_received_recipes: AtomicBool::new(false),
            clean_recipes_required: AtomicBool::new(true),
        }
    }

    /// Generate the next recipe network ID
    pub fn next_net_id(&self) -> i32 {
        self.next_recipe_net_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Add a mapping from Java recipe ID to Bedrock recipe ID
    pub fn add_java_to_bedrock_mapping(&self, java_id: i32, bedrock_id: String) {
        self.java_to_bedrock_ids
            .write()
            .entry(java_id)
            .or_insert_with(Vec::new)
            .push(bedrock_id);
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

    /// Remove mappings for a Java recipe ID
    pub fn remove_java_recipe(&self, java_id: i32) -> Vec<String> {
        self.java_to_bedrock_ids
            .write()
            .remove(&java_id)
            .unwrap_or_default()
    }

    /// Add a crafting recipe
    pub fn add_crafting_recipe(&self, net_id: i32, recipe: RecipeData) {
        self.crafting_recipes.write().insert(net_id, recipe);
    }

    /// Get a crafting recipe by network ID
    pub fn get_crafting_recipe(&self, net_id: i32) -> Option<RecipeData> {
        self.crafting_recipes.read().get(&net_id).cloned()
    }

    /// Get a snapshot of all currently-known crafting recipes.
    ///
    /// Ported from: `session.getCraftingRecipes().values()`, iterated by
    /// `InventoryUtils.getValidRecipe` to find a recipe matching the player's current
    /// crafting-grid contents.
    pub fn crafting_recipes(&self) -> Vec<RecipeData> {
        self.crafting_recipes.read().values().cloned().collect()
    }

    /// Add a stonecutter recipe
    pub fn add_stonecutter_recipe(&self, net_id: i32, data: GeyserStonecutterData) {
        self.stonecutter_recipes.write().insert(net_id, data);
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

    /// Clear all recipes (e.g., on disconnect or server change)
    pub fn clear(&self) {
        self.java_to_bedrock_ids.write().clear();
        self.crafting_recipes.write().clear();
        self.stonecutter_recipes.write().clear();
        self.smithing_recipes.write().clear();
        self.next_recipe_net_id.store(1, Ordering::Release);
    }

    /// Mark that `JavaUpdateRecipesTranslator` has run at least once this connection.
    ///
    /// Ported from Java's `session.setStonecutterRecipes(stonecutterRecipeMap)`, which
    /// transitions `getStonecutterRecipes()` from `null` to non-null.
    pub fn mark_recipes_received(&self) {
        self.has_received_recipes.store(true, Ordering::Release);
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
    }

    /// Get number of crafting recipes
    pub fn crafting_recipe_count(&self) -> usize {
        self.crafting_recipes.read().len()
    }

    /// Get number of stonecutter recipes
    pub fn stonecutter_recipe_count(&self) -> usize {
        self.stonecutter_recipes.read().len()
    }

    /// Get number of smithing recipes
    pub fn smithing_recipe_count(&self) -> usize {
        self.smithing_recipes.read().len()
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
    fn test_new_slot_display_variants_are_not_empty_and_have_no_simple_item_id() {
        // Sanity check that the protocol-775 (26.1) variants fall through `is_empty`/`item_id`'s
        // wildcard arms rather than being mistaken for `Empty`/`Item`/`ItemStack`.
        let dyed = SlotDisplay::Dyed {
            dye: Box::new(SlotDisplay::Item(1)),
            target: Box::new(SlotDisplay::Item(2)),
        };
        assert!(!dyed.is_empty());
        assert_eq!(dyed.item_id(), None);

        let only_with_component = SlotDisplay::OnlyWithComponent {
            source: Box::new(SlotDisplay::Item(1)),
            component_id: 6,
        };
        assert!(!only_with_component.is_empty());
        assert_eq!(only_with_component.item_id(), None);

        let with_any_potion = SlotDisplay::WithAnyPotion(Box::new(SlotDisplay::Item(1)));
        assert!(!with_any_potion.is_empty());
        assert_eq!(with_any_potion.item_id(), None);
    }

    #[test]
    fn test_shaped_recipe() {
        let ingredients = vec![
            SlotDisplay::Item(1),
            SlotDisplay::Item(2),
            SlotDisplay::Empty,
            SlotDisplay::Item(1),
            SlotDisplay::Item(2),
            SlotDisplay::Empty,
        ];
        let recipe = GeyserShapedRecipe::new(0, 0, 3, 2, ingredients, SlotDisplay::Item(10));

        assert!(recipe.is_shaped());
        assert_eq!(recipe.width, 3);
        assert_eq!(recipe.height, 2);
        assert!(matches!(recipe.result(), SlotDisplay::Item(10)));
    }

    #[test]
    fn test_shapeless_recipe() {
        let ingredients = vec![SlotDisplay::Item(1), SlotDisplay::Item(2)];
        let recipe = GeyserShapelessRecipe::new(0, 0, ingredients, SlotDisplay::Item(10));

        assert!(!recipe.is_shaped());
        assert_eq!(recipe.ingredients.len(), 2);
        assert_eq!(recipe.tag, "crafting_table");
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
    fn test_recipe_cache() {
        let cache = RecipeCache::new();

        // Test net ID generation
        assert_eq!(cache.next_net_id(), 1);
        assert_eq!(cache.next_net_id(), 2);

        // Test java to bedrock mapping
        cache.add_java_to_bedrock_mapping(100, "recipe_1".to_string());
        cache.add_java_to_bedrock_mapping(100, "recipe_2".to_string());
        let ids = cache.get_bedrock_ids(100);
        assert_eq!(ids.len(), 2);

        // Test crafting recipe storage
        let recipe = GeyserShapelessRecipe::new(
            0,
            0,
            vec![SlotDisplay::Item(1)],
            SlotDisplay::Item(2),
        );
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

        cache.add_java_to_bedrock_mapping(42, "recipe_42_0".to_string());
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

        cache.add_java_to_bedrock_mapping(1, "recipe_1_0".to_string());
        cache.add_stonecutter_recipe(5, GeyserStonecutterData::new(0, None));
        cache.mark_recipes_received();
        assert!(cache.has_received_recipes());

        cache.clear_registered_recipes();
        assert!(!cache.has_java_recipe(1));
        assert_eq!(cache.stonecutter_recipe_count(), 0);
        // Still "received" - just empty, matching Java's null-vs-empty-map distinction.
        assert!(cache.has_received_recipes());
    }
}
