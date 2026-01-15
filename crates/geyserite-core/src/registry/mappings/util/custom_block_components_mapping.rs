//! Custom block components mapping
//!
//! Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockComponentsMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockComponentsMapping.java

use crate::level::block::GeyserCustomBlockComponents;
use geyserite_api::block::custom::BoxComponent;

/// Custom block components mapping
///
/// Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockComponentsMapping.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockComponentsMapping.java
#[derive(Debug, Clone)]
pub struct CustomBlockComponentsMapping {
    pub components: GeyserCustomBlockComponents,
    pub extended_collision_box: Option<BoxComponent>,
}

impl CustomBlockComponentsMapping {
    pub fn new(
        components: GeyserCustomBlockComponents,
        extended_collision_box: Option<BoxComponent>,
    ) -> Self {
        Self {
            components,
            extended_collision_box,
        }
    }
}
