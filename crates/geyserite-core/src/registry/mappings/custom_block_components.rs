//! Custom block components mapping
//!
//! Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockComponentsMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockComponentsMapping.java

use crate::block::custom::{BoxComponent, CustomBlockComponents};

/// Custom block components mapping
///
/// Contains custom block components and a potentially null extended collision box.
///
/// Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockComponentsMapping.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockComponentsMapping.java
#[derive(Debug, Clone)]
pub struct CustomBlockComponentsMapping {
    /// The components of the block
    pub components: CustomBlockComponents,
    /// The extended collision box of the block (if any)
    pub extended_collision_box: Option<BoxComponent>,
}

impl CustomBlockComponentsMapping {
    /// Create a new custom block components mapping
    pub fn new(components: CustomBlockComponents) -> Self {
        Self {
            components,
            extended_collision_box: None,
        }
    }

    /// Create with an extended collision box
    pub fn with_extended_collision(
        components: CustomBlockComponents,
        extended_collision_box: BoxComponent,
    ) -> Self {
        Self {
            components,
            extended_collision_box: Some(extended_collision_box),
        }
    }

    /// Get the components
    pub fn components(&self) -> &CustomBlockComponents {
        &self.components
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_components_mapping() {
        let components = CustomBlockComponents::default();
        let mapping = CustomBlockComponentsMapping::new(components);

        assert!(!mapping.has_extended_collision());
        assert!(mapping.extended_collision_box().is_none());
    }

    #[test]
    fn test_with_extended_collision() {
        let components = CustomBlockComponents::default();
        let collision = BoxComponent::new(0.0, 0.0, 0.0, 16.0, 16.0, 16.0);
        let mapping = CustomBlockComponentsMapping::with_extended_collision(components, collision);

        assert!(mapping.has_extended_collision());
        assert!(mapping.extended_collision_box().is_some());
    }
}
