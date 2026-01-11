//! Custom item options trait
//!
//! Ported from: org/geysermc/geyser/api/item/custom/CustomItemOptions.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/CustomItemOptions.java

use crate::util::TriState;

/// Different ways to register custom items
///
/// Ported from: org/geysermc/geyser/api/item/custom/CustomItemOptions.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/CustomItemOptions.java
pub trait CustomItemOptions: Send + Sync + std::fmt::Debug {
    /// Gets if the item should be unbreakable
    fn unbreakable(&self) -> TriState;

    /// Gets the item's custom model data predicate
    fn custom_model_data(&self) -> Option<i32>;

    /// Gets the item's damage predicate
    fn damage_predicate(&self) -> Option<i32>;

    /// Gets if this mapping should just translate to the default item.
    /// This is used for the damage predicate of damaged 1 damage 0 that is required to allow the default item to exist.
    fn default_item(&self) -> bool;

    /// Checks if the item has at least one option set
    fn has_custom_item_options(&self) -> bool {
        self.unbreakable() != TriState::NotSet
            || self.custom_model_data().is_some()
            || self.damage_predicate().is_some()
    }
}

/// Builder for CustomItemOptions
pub trait CustomItemOptionsBuilder {
    /// Set unbreakable
    fn unbreakable(&mut self, unbreakable: bool) -> &mut Self;

    /// Set custom model data
    fn custom_model_data(&mut self, custom_model_data: i32) -> &mut Self;

    /// Set damage predicate
    fn damage_predicate(&mut self, damage_predicate: i32) -> &mut Self;

    /// Set default item
    fn default_item(&mut self, default_item: bool) -> &mut Self;

    /// Build the CustomItemOptions
    fn build(&self) -> Box<dyn CustomItemOptions>;
}
