//! Custom block state mapping
//!
//! Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockStateMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockStateMapping.java

use geyserite_api::block::custom::{BoxComponent, CustomBlockState};

/// Custom block state mapping
///
/// Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockStateMapping.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockStateMapping.java
#[derive(Debug, Clone)]
pub struct CustomBlockStateMapping {
    pub state: CustomBlockState,
    pub extended_collision_box: Option<BoxComponent>,
}

impl CustomBlockStateMapping {
    pub fn new(state: CustomBlockState, extended_collision_box: Option<BoxComponent>) -> Self {
        Self {
            state,
            extended_collision_box,
        }
    }
}
