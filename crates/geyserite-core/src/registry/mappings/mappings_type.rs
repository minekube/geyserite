//! Typed custom mapping definitions and their supported format readers.
//!
//! Ported from: org/geysermc/geyser/registry/mappings/MappingsType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/MappingsType.java

use crate::registry::mappings::versions::biome::BiomeMappingsReaderV1;
use crate::registry::mappings::versions::block::BlockMappingsReaderV1;
use crate::registry::mappings::versions::item::{ItemMappingsReaderV1, ItemMappingsReaderV2};
use crate::registry::mappings::versions::skull::SkullMappingsReaderV1;
use crate::registry::mappings::versions::waypoint::WaypointStyleMappingsReaderV1;
use crate::registry::mappings::{CustomBlockMapping, MappingsReader};
use geyserite_api::event::lifecycle::SkullTextureType;
use geyserite_api::{CustomBiomeDefinition, CustomWaypointStyle, Identifier};
use std::collections::HashMap;
use std::sync::Arc;

/// One custom-mapping section and the readers it supports by format version.
pub struct MappingsType<K, V> {
    name: &'static str,
    readers: HashMap<i32, Box<dyn MappingsReader<K, V>>>,
}

impl<K, V> MappingsType<K, V> {
    pub(crate) fn new(
        name: &'static str,
        readers: impl IntoIterator<Item = (i32, Box<dyn MappingsReader<K, V>>)>,
    ) -> Self {
        Self { name, readers: readers.into_iter().collect() }
    }

    /// Mapping section name, such as `blocks`.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Reader for a supported format version.
    pub fn reader(&self, format_version: i32) -> Option<&dyn MappingsReader<K, V>> {
        self.readers.get(&format_version).map(Box::as_ref)
    }
}

impl MappingsType<Identifier, CustomBiomeDefinition> {
    /// The Bedrock biomes for Java biomes
    pub fn biomes() -> Self {
        Self::new("biomes", [(1, Box::new(BiomeMappingsReaderV1) as _)])
    }
}

impl MappingsType<String, CustomBlockMapping> {
    /// The version 1 custom block mappings type.
    pub fn blocks() -> Self {
        Self::new("blocks", [(1, Box::new(BlockMappingsReaderV1) as _)])
    }
}

impl MappingsType<SkullTextureType, Vec<String>> {
    /// The player heads that are custom blocks for Bedrock
    pub fn skulls() -> Self {
        Self::new("skulls", [(1, Box::new(SkullMappingsReaderV1) as _)])
    }
}

impl MappingsType<Identifier, Arc<dyn CustomWaypointStyle>> {
    /// The version 1 custom waypoint-style mappings type.
    pub fn waypoint_styles() -> Self {
        Self::new("waypoint_styles", [(1, Box::new(WaypointStyleMappingsReaderV1) as _)])
    }
}

impl MappingsType<Identifier, Arc<dyn geyserite_api::CustomItemDefinition>> {
    /// The legacy and current custom-item mapping schemas.
    pub fn items() -> Self {
        Self::new(
            "items",
            [(1, Box::new(ItemMappingsReaderV1) as _), (2, Box::new(ItemMappingsReaderV2) as _)],
        )
    }
}
