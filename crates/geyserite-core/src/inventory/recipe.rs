//! Recipes in the form of Java, and what Bedrock gets for them
//!
//! Ported from: org/geysermc/geyser/inventory/recipe/GeyserRecipe.java
//! Ported from: org/geysermc/geyser/inventory/recipe/GeyserShapedRecipe.java
//! Ported from: org/geysermc/geyser/inventory/recipe/GeyserShapelessRecipe.java
//! Ported from: org/geysermc/geyser/inventory/recipe/GeyserSmithingRecipe.java
//! Ported from: org/geysermc/geyser/inventory/recipe/GeyserStonecutterData.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory/recipe

use bedrock_protocol_rs::packet::{
    CraftingDataType, RecipeData as BedrockRecipeData, RecipeUnlockingRequirement,
};
use geyserite_protocol_java::data::ItemStackTemplate;
pub use geyserite_protocol_java::packets::clientbound::RecipeDisplayData;
pub use geyserite_protocol_java::packets::clientbound::SlotDisplayData as SlotDisplay;
use uuid::Uuid;

use super::recipe_util::{self, RecipeBudget};
use super::GeyserItemStack;
use crate::registry::java::JavaRegistryProvider;
use crate::session::GeyserSession;
use crate::util::inventory_utils::accepts_as_input;

/// What the client calls a recipe: the number of the recipe on the server, which can be made up for one that
/// was learned from its result, and which of its recipes for Bedrock it is.
pub fn bedrock_recipe_id(java_id: i32, index: usize) -> String {
    format!("{java_id}_{index}")
}

/// A crafting recipe where the place of each ingredient matters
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

    /// Convert to Bedrock `RecipeData`, expanding ambiguous ingredient positions into one or
    /// more concrete recipes (see [`recipe_util::combinations`]).
    ///
    /// Ported from: `GeyserShapedRecipe.asRecipeData(GeyserSession)`.
    pub fn as_recipe_data(
        &self,
        session: &GeyserSession,
        id: i32,
        net_id: i32,
        budget: &mut RecipeBudget,
    ) -> Vec<BedrockRecipeData> {
        let Some((combos, output)) = recipe_util::combinations(session, &self.output, &self.ingredients, budget) else {
            return Vec::new();
        };

        combos
            .into_iter()
            .enumerate()
            .map(|(i, inputs)| {
                let mut recipe =
                    BedrockRecipeData::shaped(self.width, self.height, inputs, vec![output.clone()], Uuid::new_v4());
                recipe.recipe_id = bedrock_recipe_id(id, i);
                recipe.tag = "crafting_table".to_string();
                recipe.priority = 0;
                recipe.net_id = (net_id + i as i32) as u32;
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
    /// Required ingredients (any position)
    pub ingredients: Vec<SlotDisplay>,
    /// Recipe output
    pub output: SlotDisplay,
    /// Bedrock crafting station tag.
    pub tag: &'static str,
}

impl GeyserShapelessRecipe {
    /// Create a new shapeless recipe
    pub fn new(ingredients: Vec<SlotDisplay>, output: SlotDisplay) -> Self {
        Self::new_with_tag(ingredients, output, "crafting_table")
    }

    /// Create a shapeless recipe for a specific Bedrock crafting station.
    ///
    /// Ported from the 26.2 `GeyserShapelessRecipe` furnace constructor/tag field.
    pub fn new_with_tag(
        ingredients: Vec<SlotDisplay>,
        output: SlotDisplay,
        tag: &'static str,
    ) -> Self {
        Self {
            ingredients,
            output,
            tag,
        }
    }

    /// Convert to Bedrock `RecipeData`, expanding ambiguous ingredient positions into one or
    /// more concrete recipes (see [`recipe_util::combinations`]).
    ///
    /// Ported from: `GeyserShapelessRecipe.asRecipeData(GeyserSession)`.
    pub fn as_recipe_data(
        &self,
        session: &GeyserSession,
        id: i32,
        net_id: i32,
        budget: &mut RecipeBudget,
    ) -> Vec<BedrockRecipeData> {
        let Some((combos, output)) = recipe_util::combinations(session, &self.output, &self.ingredients, budget) else {
            return Vec::new();
        };

        combos
            .into_iter()
            .enumerate()
            .map(|(i, inputs)| {
                let mut recipe = BedrockRecipeData::shapeless(inputs, vec![output.clone()], Uuid::new_v4());
                recipe.recipe_id = bedrock_recipe_id(id, i);
                recipe.tag = self.tag.to_string();
                recipe.priority = 0;
                recipe.net_id = (net_id + i as i32) as u32;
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
    pub template: SlotDisplay,
    /// For example diamond armor
    pub base: SlotDisplay,
    /// For example a netherite ingot
    pub addition: SlotDisplay,
    /// `None` for a trim, as the client makes these results itself
    pub output: Option<SlotDisplay>,
}

impl GeyserSmithingRecipe {
    /// Ported from: `TrimRecipes.addSmithingRecipe`
    pub fn from_display(display: RecipeDisplayData) -> Option<Self> {
        let RecipeDisplayData::Smithing { template, base, addition, result, .. } = display else { return None };
        let is_trim = matches!(result, SlotDisplay::SmithingTrim { .. });
        Some(Self { template, base, addition, output: (!is_trim).then_some(result) })
    }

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
    pub fn as_recipe_data(
        &self,
        session: &GeyserSession,
        id: i32,
        net_id: i32,
        budget: &mut RecipeBudget,
    ) -> Vec<BedrockRecipeData> {
        let (recipe_type, outputs) = match &self.output {
            None => (CraftingDataType::SmithingTrim, Vec::new()),
            Some(output) => {
                if !budget.translate_item() {
                    return Vec::new();
                }
                let Some((_, output)) = recipe_util::translate_to_output(session, output) else {
                    return Vec::new();
                };
                (CraftingDataType::SmithingTransform, vec![output.to_item_data()])
            }
        };
        let mut translate = |display| {
            let mut items = recipe_util::translate_to_input(session, display, budget)?;
            recipe_util::remove_repeated(&mut items);
            Some(items)
        };
        let (Some(bases), Some(templates), Some(additions)) =
            (translate(&self.base), translate(&self.template), translate(&self.addition))
        else {
            return Vec::new();
        };

        // Java has no limit here. The rest would look as if the client knew it, so this one is high: vanilla
        // has up to 30 pieces of armor, but one template and one material.
        let max = RecipeBudget::combinations(3, &outputs);
        let combinations = templates.len().saturating_mul(bases.len()).saturating_mul(additions.len());
        if combinations > max {
            tracing::debug!("Leaving out {} of {combinations} combinations of a smithing recipe", combinations - max);
        }
        let mut recipe_data = Vec::new();
        for template in &templates {
            for base in &bases {
                for addition in &additions {
                    if recipe_data.len() == max {
                        return recipe_data;
                    }
                    let i = recipe_data.len();
                    // Note: vanilla inputs use aux value of Short.MAX_VALUE
                    recipe_data.push(BedrockRecipeData {
                        recipe_type,
                        recipe_id: bedrock_recipe_id(id, i),
                        tag: "smithing_table".to_string(),
                        net_id: (net_id + i as i32) as u32,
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
    /// `None` for a recipe that isn't crafted. The client crashes when there are no furnace recipes,
    /// which have to be shapeless.
    pub fn from_display(display: RecipeDisplayData, furnace: FurnaceRecipeType) -> Option<Self> {
        Some(match display {
            RecipeDisplayData::Shaped { width, height, ingredients, result, .. } => {
                Self::Shaped(GeyserShapedRecipe::new(width, height, ingredients, result))
            }
            RecipeDisplayData::Shapeless { ingredients, result, .. } => {
                Self::Shapeless(GeyserShapelessRecipe::new(ingredients, result))
            }
            RecipeDisplayData::Furnace { ingredient, result, .. } => {
                Self::Shapeless(GeyserShapelessRecipe::new_with_tag(vec![ingredient], result, furnace.tag()))
            }
            RecipeDisplayData::Smithing { .. } | RecipeDisplayData::Stonecutter { .. } => return None,
        })
    }

    pub fn result(&self) -> &SlotDisplay {
        match self {
            RecipeData::Shaped(r) => &r.output,
            RecipeData::Shapeless(r) => &r.output,
        }
    }

    /// The recipes that Bedrock gets for this one
    pub fn as_recipe_data(
        &self,
        session: &GeyserSession,
        id: i32,
        net_id: i32,
        budget: &mut RecipeBudget,
    ) -> Vec<BedrockRecipeData> {
        match self {
            RecipeData::Shaped(recipe) => recipe.as_recipe_data(session, id, net_id, budget),
            RecipeData::Shapeless(recipe) => recipe.as_recipe_data(session, id, net_id, budget),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shapeless_recipe_uses_custom_station_tag() {
        let recipe = GeyserShapelessRecipe::new_with_tag(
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
}
