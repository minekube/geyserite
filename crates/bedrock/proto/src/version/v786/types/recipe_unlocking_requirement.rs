use bedrockrs_macros::ProtoCodec;
use super::super::types::RecipeIngredient;

#[derive(ProtoCodec, Clone, Debug)]
pub struct RecipeUnlockingRequirement {
    context: UnlockingContext
}

impl RecipeUnlockingRequirement {
    /// Create with a specific context
    pub fn new(context: UnlockingContext) -> Self {
        Self { context }
    }

    /// Create an always unlocked requirement
    pub fn always_unlocked() -> Self {
        Self {
            context: UnlockingContext::AlwaysUnlocked,
        }
    }

    /// Create with no unlocking requirements (specific ingredients)
    pub fn with_ingredients(ingredients: Vec<RecipeIngredient>) -> Self {
        Self {
            context: UnlockingContext::None {
                unlocking_ingredients: ingredients,
            },
        }
    }
}

#[derive(ProtoCodec, Clone, Debug)]
#[enum_repr(i8)]
#[repr(i8)]
pub enum UnlockingContext {
    None {
        #[vec_repr(i32)]
        #[vec_endianness(var)]
        unlocking_ingredients: Vec<RecipeIngredient>
    } = 0,
    AlwaysUnlocked = 1,
    PlayerInWater = 2,
    PlayerHasManyItems = 3,
}