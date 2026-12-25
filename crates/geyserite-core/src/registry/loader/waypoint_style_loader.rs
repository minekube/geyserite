//! Loads standalone custom waypoint-style mappings.
//!
//! Ported from: org.geysermc.geyser.registry.loader.WaypointStyleLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/WaypointStyleLoader.java

use std::collections::HashMap;
use std::sync::Arc;

use geyserite_api::{CustomWaypointStyle, Identifier};

use super::RegistryLoader;
use crate::registry::mappings::mappings_config_reader::MappingsConfigReader;
use crate::registry::mappings::MappingsType;

/// Loads all `waypoint_styles` entries from standalone custom-mapping files.
pub struct WaypointStyleLoader;

impl
    RegistryLoader<
        MappingsType<Identifier, Arc<dyn CustomWaypointStyle>>,
        HashMap<Identifier, Arc<dyn CustomWaypointStyle>>,
    > for WaypointStyleLoader
{
    fn load(
        &self,
        input: MappingsType<Identifier, Arc<dyn CustomWaypointStyle>>,
    ) -> HashMap<Identifier, Arc<dyn CustomWaypointStyle>> {
        let mut mappings = HashMap::new();
        MappingsConfigReader::load_custom_mappings_from_json(&input, &mut |identifier, style| {
            mappings.insert(identifier, style);
            Ok(())
        });
        if !mappings.is_empty() {
            tracing::info!("Registered {} custom waypoint styles", mappings.len());
        }
        mappings
    }
}
