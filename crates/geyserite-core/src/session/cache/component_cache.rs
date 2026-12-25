//! The default components of items whose values depend on the registries of the server
//!
//! Ported from: org/geysermc/geyser/session/cache/ComponentCache.java
//! Ported from: org/geysermc/geyser/item/components/resolvable/ResolvableComponentGetter.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/ComponentCache.java

use std::collections::HashMap;

use geyserite_protocol_java::data::DataComponents;

use crate::registry::java::JavaRegistryProvider;
use crate::registry::populator::data_component_registry_populator::resolvable_components;
use crate::registry::populator::item_id_order::JAVA_ITEM_ID_ORDER;
use crate::registry::r#type::NonVanillaItem;

#[derive(Debug, Default)]
pub struct ComponentCache {
    /// By Java identifier
    resolved: HashMap<&'static str, DataComponents>,
}

impl ComponentCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Has to be called once the server has sent its registries
    ///
    /// Ported from: `ComponentCache.resolveComponents`
    pub fn resolve_components(&mut self, registries: &JavaRegistryProvider) {
        self.resolved.clear();
        let vanilla = JAVA_ITEM_ID_ORDER.iter().copied().zip(0..);
        let non_vanilla = NonVanillaItem::all().into_iter().map(|item| (item.identifier.as_str(), item.java_id));
        for (identifier, java_id) in vanilla.chain(non_vanilla) {
            let components = resolvable_components(java_id);
            if components.is_empty() {
                continue;
            }
            let mut resolved = DataComponents::new();
            for component in components {
                if let Some(value) = component.resolve(registries) {
                    resolved.put(component.component(), value);
                }
            }
            self.resolved.insert(identifier, resolved);
        }
    }

    /// Ported from: `ComponentCache.getResolvedComponents`
    pub fn get_resolved_components(&self, java_identifier: &str) -> Option<&DataComponents> {
        self.resolved.get(java_identifier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::cache::registry::JavaRegistryTagCache;
    use geyserite_protocol_java::data::TrimMaterialHolder;

    #[test]
    fn components_follow_the_registries() {
        crate::registry::populator::DataComponentRegistryPopulator::load_resolvable_components();
        let mut cache = ComponentCache::new();
        assert!(cache.get_resolved_components("minecraft:redstone").is_none());

        let registries = JavaRegistryTagCache::default();
        let (iron, redstone) = (("minecraft:iron", None), ("minecraft:redstone", None));
        for (id, materials) in [(1, [iron.clone(), redstone.clone()]), (0, [redstone, iron])] {
            registries.set_for_test(&[("minecraft:trim_material", &materials)]);
            cache.resolve_components(&registries.get());
            let redstone = cache.get_resolved_components("minecraft:redstone").unwrap();
            let expected = TrimMaterialHolder::RegistryId(id);
            assert_eq!(redstone.get_provides_trim_material(), Some(&expected));
        }
        assert!(cache.get_resolved_components("minecraft:dirt").is_none());
    }
}
