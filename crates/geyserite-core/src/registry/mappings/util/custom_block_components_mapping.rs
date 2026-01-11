//! Custom block components mapping
//!
//! Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockComponentsMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockComponentsMapping.java

use geyserite_api::block::custom::CustomBlockComponents;

/// Custom block components mapping
///
/// Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockComponentsMapping.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockComponentsMapping.java
#[derive(Debug, Clone)]
pub struct CustomBlockComponentsMapping {
    pub components: CustomBlockComponents,
    pub extended_collision_box: Option<geyserite_api::block::custom::BoxComponent>,
}

impl CustomBlockComponentsMapping {
    pub fn new(
        components: CustomBlockComponents,
        extended_collision_box: Option<geyserite_api::block::custom::BoxComponent>,
    ) -> Self {
        Self {
            components,
            extended_collision_box,
        }
    }
}
