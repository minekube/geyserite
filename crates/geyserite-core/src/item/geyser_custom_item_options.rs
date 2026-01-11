//! Geyser custom item options implementation
//!
//! Ported from: org/geysermc/geyser/item/GeyserCustomItemOptions.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/GeyserCustomItemOptions.java

use geyserite_api::item::custom::CustomItemOptions;
use geyserite_api::util::TriState;

/// Geyser implementation of CustomItemOptions
///
/// Ported from: org/geysermc/geyser/item/GeyserCustomItemOptions.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/GeyserCustomItemOptions.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeyserCustomItemOptions {
    unbreakable: TriState,
    custom_model_data: Option<i32>,
    damage_predicate: Option<i32>,
    default_item: bool,
}

impl GeyserCustomItemOptions {
    /// Create new custom item options
    pub fn new(
        unbreakable: TriState,
        custom_model_data: Option<i32>,
        damage_predicate: Option<i32>,
        default_item: bool,
    ) -> Self {
        Self {
            unbreakable,
            custom_model_data,
            damage_predicate,
            default_item,
        }
    }

    /// Create a builder for GeyserCustomItemOptions
    pub fn builder() -> Builder {
        Builder::new()
    }
}

impl CustomItemOptions for GeyserCustomItemOptions {
    fn unbreakable(&self) -> TriState {
        self.unbreakable
    }

    fn custom_model_data(&self) -> Option<i32> {
        self.custom_model_data
    }

    fn damage_predicate(&self) -> Option<i32> {
        self.damage_predicate
    }

    fn default_item(&self) -> bool {
        self.default_item
    }
}

/// Builder for GeyserCustomItemOptions
pub struct Builder {
    unbreakable: TriState,
    custom_model_data: Option<i32>,
    damage_predicate: Option<i32>,
    default_item: bool,
}

impl Builder {
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            unbreakable: TriState::NotSet,
            custom_model_data: None,
            damage_predicate: None,
            default_item: false,
        }
    }

    /// Set unbreakable
    pub fn unbreakable(&mut self, unbreakable: bool) -> &mut Self {
        if unbreakable {
            self.unbreakable = TriState::True;
        } else {
            self.unbreakable = TriState::False;
        }
        self
    }

    /// Set custom model data
    pub fn custom_model_data(&mut self, custom_model_data: i32) -> &mut Self {
        self.custom_model_data = Some(custom_model_data);
        self
    }

    /// Set damage predicate
    pub fn damage_predicate(&mut self, damage_predicate: i32) -> &mut Self {
        self.damage_predicate = Some(damage_predicate);
        self
    }

    /// Set default item
    pub fn default_item(&mut self, default_item: bool) -> &mut Self {
        self.default_item = default_item;
        self
    }

    /// Build the CustomItemOptions
    pub fn build(&self) -> GeyserCustomItemOptions {
        GeyserCustomItemOptions::new(
            self.unbreakable,
            self.custom_model_data,
            self.damage_predicate,
            self.default_item,
        )
    }
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}
