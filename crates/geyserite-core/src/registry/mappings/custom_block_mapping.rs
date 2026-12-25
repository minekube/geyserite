//! A custom block of a mappings file and the Java states it is shown for
//!
//! Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockMapping.java

use std::collections::HashMap;
use std::sync::Arc;

use crate::level::block::{GeyserCustomBlockData, GeyserCustomBlockState};

#[derive(Debug, Clone)]
pub struct CustomBlockMapping {
    pub data: Arc<GeyserCustomBlockData>,
    /// By the Java state, such as `minecraft:oak_log[axis=x]`
    pub states: HashMap<String, GeyserCustomBlockState>,
    pub java_identifier: String,
    /// Whether the item of the Java block is shown as the custom block too
    pub override_item: bool,
}
