//! Custom block state builder mapping
//!
//! Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockStateBuilderMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockStateBuilderMapping.java

use crate::block::custom::{BoxComponent, CustomBlockState};

/// Custom block state builder function type
pub type StateBuilderFn = Box<dyn Fn(&CustomBlockState) -> CustomBlockState + Send + Sync>;

/// Custom block state builder mapping
///
/// Contains a builder function for creating custom block states and an optional extended collision box.
///
/// Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockStateBuilderMapping.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockStateBuilderMapping.java
pub struct CustomBlockStateBuilderMapping {
    /// The builder function for the block state
    builder: StateBuilderFn,
    /// The extended collision box of the block (if any)
    extended_collision_box: Option<BoxComponent>,
}

impl CustomBlockStateBuilderMapping {
    /// Create a new custom block state builder mapping
    pub fn new<F>(builder: F) -> Self
    where
        F: Fn(&CustomBlockState) -> CustomBlockState + Send + Sync + 'static,
    {
        Self {
            builder: Box::new(builder),
            extended_collision_box: None,
        }
    }

    /// Create with an extended collision box
    pub fn with_extended_collision<F>(builder: F, extended_collision_box: BoxComponent) -> Self
    where
        F: Fn(&CustomBlockState) -> CustomBlockState + Send + Sync + 'static,
    {
        Self {
            builder: Box::new(builder),
            extended_collision_box: Some(extended_collision_box),
        }
    }

    /// Build a custom block state from a base state
    pub fn build(&self, base: &CustomBlockState) -> CustomBlockState {
        (self.builder)(base)
    }

    /// Get the extended collision box
    pub fn extended_collision_box(&self) -> Option<&BoxComponent> {
        self.extended_collision_box.as_ref()
    }

    /// Check if there's an extended collision box
    pub fn has_extended_collision(&self) -> bool {
        self.extended_collision_box.is_some()
    }
}

impl std::fmt::Debug for CustomBlockStateBuilderMapping {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CustomBlockStateBuilderMapping")
            .field("extended_collision_box", &self.extended_collision_box)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builder_mapping() {
        let mapping = CustomBlockStateBuilderMapping::new(|state| {
            state.clone().with_int("test", 42)
        });

        assert!(!mapping.has_extended_collision());
        assert!(mapping.extended_collision_box().is_none());

        let base = CustomBlockState::new("test_block");
        let built = mapping.build(&base);
        assert!(built.property("test").is_some());
    }

    #[test]
    fn test_with_extended_collision() {
        let collision = BoxComponent::new(0.0, 0.0, 0.0, 16.0, 16.0, 16.0);
        let mapping = CustomBlockStateBuilderMapping::with_extended_collision(
            |state| state.clone(),
            collision,
        );

        assert!(mapping.has_extended_collision());
        assert!(mapping.extended_collision_box().is_some());
    }
}
