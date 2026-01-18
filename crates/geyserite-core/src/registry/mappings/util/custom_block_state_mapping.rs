//! Custom block state mapping
//!
//! Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockStateMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockStateMapping.java

use crate::level::block::GeyserCustomBlockState;
use geyserite_api::block::custom::component::BoxComponent;

/// Custom block state mapping
///
/// Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockStateMapping.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockStateMapping.java
#[derive(Debug, Clone)]
pub struct CustomBlockStateMapping {
    pub state: GeyserCustomBlockState,
    pub extended_collision_box: Option<BoxComponent>,
}

impl CustomBlockStateMapping {
    pub fn new(state: GeyserCustomBlockState, extended_collision_box: Option<BoxComponent>) -> Self {
        Self {
            state,
            extended_collision_box,
        }
    }
}
