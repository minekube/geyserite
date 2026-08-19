//! Recipe data structures for Java to Bedrock translation
//!
//! Ported from: org/geysermc/geyser/inventory/recipe/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory/recipe
//!
//! These structures store compact recipe data used when translating between
//! Java and Bedrock recipe systems.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering};

use parking_lot::RwLock;

/// Slot display - represents an ingredient or result slot
///
/// Ported from: MCProtocolLib's SlotDisplay types
#[derive(Debug, Clone)]
pub enum SlotDisplay {
    /// Empty slot (no ingredient required)
    Empty,
    /// Single item by ID
    Item(i32),
    /// ItemStack with count and NBT
    ItemStack {
        item_id: i32,
        count: i32,
        nbt: Option<Vec<u8>>,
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
        width: i32,
        height: i32,
        ingredients: Vec<SlotDisplay>,
        output: SlotDisplay,
    ) -> Self {
        Self {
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
    /// Required ingredients (any position)
    pub ingredients: Vec<SlotDisplay>,
    /// Recipe output
    pub output: SlotDisplay,
}

impl GeyserShapelessRecipe {
    /// Create a new shapeless recipe
    pub fn new(ingredients: Vec<SlotDisplay>, output: SlotDisplay) -> Self {
        Self {
            ingredients,
            output,
        }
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

/// Smithing table recipe (1.20+)
///
/// Ported from: GeyserSmithingRecipe.java
///
/// TODO: blocked on `GeyserItemStack::as_ingredient()` (Java's `GeyserItemStack.asIngredient()`,
/// upstream commit b641d78923d2a02a9daf3598226668659f043127 "Fix dynamic recipe input ingredient
/// matching (#6165)") not existing yet, and `JavaContainerSetSlotTranslator`'s equivalent
/// smithing-recipe population logic not being wired up to build `GeyserSmithingRecipe` from live
/// item stacks. Java's fix: `asIngredient()` takes a stack of size 1 and returns a plain
/// `ItemSlotDisplay(id)` (no components) when the stack has no data-component patch, instead of
/// always wrapping in a full `ItemStackSlotDisplay` - this avoids false ingredient mismatches on
/// Bedrock's recipe-matching logic for otherwise-vanilla items. Port this once the ingredient
/// population pipeline for smithing/crafting recipes exists.
#[derive(Debug, Clone)]
pub struct GeyserSmithingRecipe {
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
        template: SlotDisplay,
        base: SlotDisplay,
        addition: SlotDisplay,
        output: SlotDisplay,
    ) -> Self {
        Self {
            template,
            base,
            addition,
            output,
        }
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
    fn test_shaped_recipe() {
        let ingredients = vec![
            SlotDisplay::Item(1),
            SlotDisplay::Item(2),
            SlotDisplay::Empty,
            SlotDisplay::Item(1),
            SlotDisplay::Item(2),
            SlotDisplay::Empty,
        ];
        let recipe = GeyserShapedRecipe::new(3, 2, ingredients, SlotDisplay::Item(10));

        assert!(recipe.is_shaped());
        assert_eq!(recipe.width, 3);
        assert_eq!(recipe.height, 2);
        assert!(matches!(recipe.result(), SlotDisplay::Item(10)));
    }

    #[test]
    fn test_shapeless_recipe() {
        let ingredients = vec![SlotDisplay::Item(1), SlotDisplay::Item(2)];
        let recipe = GeyserShapelessRecipe::new(ingredients, SlotDisplay::Item(10));

        assert!(!recipe.is_shaped());
        assert_eq!(recipe.ingredients.len(), 2);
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
            vec![SlotDisplay::Item(1)],
            SlotDisplay::Item(2),
        );
        cache.add_crafting_recipe(1, RecipeData::Shapeless(recipe));
        assert!(cache.get_crafting_recipe(1).is_some());
        assert!(cache.get_crafting_recipe(2).is_none());
    }
}
