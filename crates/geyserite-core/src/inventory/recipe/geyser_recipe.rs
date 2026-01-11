//! Geyser recipe interface
//!
//! Ported from: org/geysermc/geyser/inventory/recipe/GeyserRecipe.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/recipe/GeyserRecipe.java

/// Geyser recipe trait
///
/// Ported from: org/geysermc/geyser/inventory/recipe/GeyserRecipe.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/recipe/GeyserRecipe.java
pub trait GeyserRecipe {
    fn is_shapeless(&self) -> bool;
}
