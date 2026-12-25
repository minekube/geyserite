//! Loads the custom biomes of mappings files and extensions
//!
//! Java also defines biomes for those of the server it runs in, which standalone has none of.
//!
//! Ported from: org/geysermc/geyser/registry/populator/CustomBiomeRegistryPopulator.java

use std::path::Path;

use geyserite_api::biome::custom::CustomBiomeDefinition;
use geyserite_api::{EventBus, GeyserDefineCustomBiomesEvent, Identifier};
use indexmap::IndexMap;

use crate::event::GeyserEventBus;
use crate::registry::mappings::mappings_config_reader::MappingsConfigReader;
use crate::registry::mappings::MappingsType;

/// The definitions by the Java biomes that they are for
pub fn define(custom_mappings: &Path, event_bus: &GeyserEventBus) -> IndexMap<Identifier, CustomBiomeDefinition> {
    let mut event = GeyserDefineCustomBiomesEvent::default();
    MappingsConfigReader::load_custom_mappings_from_directory(
        &MappingsType::biomes(),
        custom_mappings,
        &mut |java, definition| event.register(java, definition).map_err(|error| error.to_string()),
    );
    event_bus.fire(&mut event);
    let definitions = event.into_definitions();
    if !definitions.is_empty() {
        tracing::info!("Registered {} custom biomes", definitions.len());
    }
    definitions
}

#[cfg(test)]
mod tests {
    use geyserite_api::EventRegistrar;

    use super::*;
    use crate::session::cache::custom_biome_cache::tests::custom_biomes;

    #[test]
    fn mappings_files_come_before_extensions() {
        let folder = tempfile::tempdir().unwrap();
        let event_bus = GeyserEventBus::new();
        assert!(define(folder.path(), &event_bus).is_empty());

        // The second one has a Bedrock identifier that is in use
        let mappings = r#"{ "format_version": 1, "biomes": {
            "test:a": { "geyser": { "bedrock_identifier": "test:one" } },
            "test:b": { "geyser": { "bedrock_identifier": "test:one" } }
        } }"#;
        std::fs::write(folder.path().join("biomes.json"), mappings).unwrap();
        event_bus.subscribe(|event: &mut GeyserDefineCustomBiomesEvent| {
            let results = custom_biomes(&[("test:a", "test:two"), ("test:c", "test:three")])
                .into_iter()
                .map(|(java, definition)| event.register(java, definition).is_ok());
            assert_eq!(results.collect::<Vec<_>>(), [false, true]);
        });
        let expected = custom_biomes(&[("test:a", "test:one"), ("test:c", "test:three")]);
        assert_eq!(define(folder.path(), &event_bus), expected);
    }
}
