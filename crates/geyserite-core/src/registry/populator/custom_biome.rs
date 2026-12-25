//! Asks extensions for custom biomes
//!
//! Java also defines biomes for those of the server it runs in, which standalone has none of.
//!
//! Ported from: org/geysermc/geyser/registry/populator/CustomBiomeRegistryPopulator.java

use geyserite_api::biome::custom::CustomBiomeDefinition;
use geyserite_api::{EventBus, GeyserDefineCustomBiomesEvent, Identifier};
use indexmap::IndexMap;

use crate::event::GeyserEventBus;

/// The definitions by the Java biomes that they are for
pub fn define(event_bus: &GeyserEventBus) -> IndexMap<Identifier, CustomBiomeDefinition> {
    let mut event = GeyserDefineCustomBiomesEvent::default();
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
    fn extensions_define_biomes() {
        let event_bus = GeyserEventBus::new();
        assert!(define(&event_bus).is_empty());
        event_bus.subscribe(|event: &mut GeyserDefineCustomBiomesEvent| {
            for (java, definition) in custom_biomes(&[("test:java_biome", "test:bedrock_biome")]) {
                event.register(java, definition).unwrap();
            }
        });
        assert_eq!(define(&event_bus), custom_biomes(&[("test:java_biome", "test:bedrock_biome")]));
    }
}
