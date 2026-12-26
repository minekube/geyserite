//! Default components of items that name an entry of a registry
//!
//! Ported from:
//! - org/geysermc/geyser/item/components/resolvable/ResolvableComponent.java
//! - org/geysermc/geyser/item/components/resolvable/ResolvableHolderComponent.java
//! - org/geysermc/geyser/item/components/resolvable/ResolvableHolderReferenceComponent.java
//! - org/geysermc/geyser/item/components/resolvable/ResolvableHolderSetComponent.java
//! - org/geysermc/geyser/item/components/resolvable/ResolvableRepairable.java
//! - org/geysermc/geyser/item/components/resolvable/ResolvableToolProperties.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/components/resolvable
//!
//! Redstone is the trim material `minecraft:redstone`, for example. The server decides which ID the
//! entries of its registries have, so we only know the value once a session got the registries.

use geyserite_api::item::custom::v2::component::java::JavaTool;
use geyserite_api::util::Holders;
use geyserite_protocol_java::data::component::{ToolData, ToolRule};
use geyserite_protocol_java::data::{
    DataComponentType, DataComponentValue, HolderSet, InstrumentHolder, JukeboxSongHolder,
    TrimMaterialHolder,
};

use crate::registry::java::{JavaRegistries, JavaRegistryKey, JavaRegistryProvider};

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvableComponent {
    component: DataComponentType,
    reference: Reference,
}

#[derive(Debug, Clone, PartialEq)]
enum Reference {
    /// The server may also send the entry itself instead of its ID
    Holder { registry: String, entry: String },
    /// Always an ID
    Id { registry: String, entry: String },
    /// Empty without a registry
    Set { registry: Option<String>, entries: Vec<String> },
    /// With what an item of a mod can be repaired
    Items(Holders),
    /// Has the blocks that an item of a mod mines faster
    Tool(JavaTool),
}

impl ResolvableComponent {
    /// Reads an entry of `resolvable_item_data_components.json`
    ///
    /// Ported from: `DataComponentRegistryPopulator.parseComponent`
    pub fn parse(json: serde_json::Value) -> Result<Self, String> {
        #[derive(serde::Deserialize)]
        #[serde(tag = "type", rename_all = "snake_case")]
        enum Kind {
            Holder { allows_direct_over_network: bool, registry: String, reference: String },
            HolderSet {
                registry: Option<String>,
                #[serde(default)]
                references: Vec<String>,
            },
        }

        let component = json["component"].as_str().unwrap_or_default();
        let component = DataComponentType::from_key(component)
            .ok_or_else(|| format!("unknown component \"{component}\""))?;
        let reference = match serde_json::from_value(json).map_err(|error| error.to_string())? {
            Kind::Holder { allows_direct_over_network, registry, reference: entry } => {
                match allows_direct_over_network {
                    true => Reference::Holder { registry, entry },
                    false => Reference::Id { registry, entry },
                }
            }
            Kind::HolderSet { registry, references } => {
                Reference::Set { registry, entries: references }
            }
        };
        // Finds out at the start if we don't know what to do with it
        let registry = match &reference {
            Reference::Holder { registry, .. } | Reference::Id { registry, .. } => Some(registry),
            Reference::Set { registry, .. } => registry.as_ref(),
            Reference::Items(_) | Reference::Tool(_) => None,
        };
        if let Some(registry) = registry.filter(|registry| !JavaRegistries::is_known(registry)) {
            return Err(format!("unknown registry {registry}"));
        }
        let component = Self { component, reference };
        component.value(0).ok_or_else(|| format!("{:?} is no holder", component.component))?;
        Ok(component)
    }

    /// Ported from: org/geysermc/geyser/item/components/resolvable/ResolvableRepairable.java
    pub fn repairable(items: Holders) -> Self {
        Self { component: DataComponentType::Repairable, reference: Reference::Items(items) }
    }

    /// Ported from: org/geysermc/geyser/item/components/resolvable/ResolvableToolProperties.java
    pub fn tool(tool: JavaTool) -> Self {
        Self { component: DataComponentType::Tool, reference: Reference::Tool(tool) }
    }

    pub fn component(&self) -> DataComponentType {
        self.component
    }

    /// The value with the IDs of the session, `None` if the server doesn't have the entry
    ///
    /// Ported from: `ResolvableComponent.resolve`
    pub fn resolve(&self, registries: &JavaRegistryProvider) -> Option<DataComponentValue> {
        let id = |registry: &str, entry: &String| registries.keys(registry)?.id(entry);
        match &self.reference {
            Reference::Holder { registry, entry } | Reference::Id { registry, entry } => {
                self.value(id(registry, entry)?)
            }
            Reference::Set { registry: None, .. } => {
                Some(DataComponentValue::HolderSet(HolderSet::Direct(Vec::new())))
            }
            Reference::Set { registry: Some(registry), entries } => {
                let ids = entries.iter().map(|entry| id(registry, entry));
                Some(DataComponentValue::HolderSet(HolderSet::Direct(ids.collect::<Option<_>>()?)))
            }
            Reference::Items(items) => {
                let items = holder_set(items, registries, JavaRegistries::ITEM)?;
                Some(DataComponentValue::HolderSet(items))
            }
            Reference::Tool(tool) => {
                let rules = tool.rules.iter().map(|rule| {
                    Some(ToolRule {
                        blocks: holder_set(&rule.blocks, registries, JavaRegistries::BLOCK)?,
                        speed: Some(rule.speed),
                        correct_for_drops: None,
                    })
                });
                Some(DataComponentValue::Tool(Box::new(ToolData {
                    rules: rules.collect::<Option<_>>()?,
                    default_mining_speed: tool.default_mining_speed,
                    damage_per_block: 0,
                    can_destroy_blocks_in_creative: tool.can_destroy_blocks_in_creative,
                })))
            }
        }
    }

    fn value(&self, id: i32) -> Option<DataComponentValue> {
        Some(match (&self.reference, self.component) {
            (Reference::Holder { .. }, DataComponentType::ProvidesTrimMaterial) => {
                DataComponentValue::ProvidesTrimMaterial(Box::new(TrimMaterialHolder::RegistryId(id)))
            }
            (Reference::Holder { .. }, DataComponentType::Instrument) => {
                DataComponentValue::Instrument(Box::new(InstrumentHolder::RegistryId(id)))
            }
            (Reference::Holder { .. }, DataComponentType::JukeboxPlayable) => {
                DataComponentValue::JukeboxPlayable(Box::new(JukeboxSongHolder::RegistryId(id)))
            }
            (Reference::Holder { .. } | Reference::Items(_) | Reference::Tool(_), _) => return None,
            (Reference::Id { .. }, _) => DataComponentValue::Int(id),
            (Reference::Set { .. }, _) => DataComponentValue::HolderSet(HolderSet::Direct(vec![id])),
        })
    }
}

/// `None` if one of the entries doesn't exist
///
/// Ported from: `HoldersImpl.toHolderSet`
fn holder_set<T>(
    holders: &Holders,
    registries: &JavaRegistryProvider,
    registry: JavaRegistryKey<T>,
) -> Option<HolderSet> {
    Some(match holders {
        Holders::Entries(entries) => {
            let ids = entries.iter().map(|entry| registries.registry(registry).id(&entry.to_string()));
            HolderSet::Direct(ids.collect::<Option<_>>()?)
        }
        Holders::Tag(tag) => HolderSet::Tag(tag.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::cache::registry::JavaRegistryTagCache;
    use serde_json::json;

    fn trim_material(direct: bool, component: &str) -> Result<ResolvableComponent, String> {
        ResolvableComponent::parse(json!({
            "type": "holder",
            "allows_direct_over_network": direct,
            "component": component,
            "registry": "minecraft:trim_material",
            "reference": "minecraft:redstone",
        }))
    }

    fn registries(registry: &str, entries: &[(&str, Option<nbtx::Value>)]) -> JavaRegistryProvider {
        let cache = JavaRegistryTagCache::default();
        cache.set_for_test(&[(registry, entries)]);
        cache.get()
    }

    #[test]
    fn an_entry_has_the_id_of_the_session() {
        let registries = registries("minecraft:trim_material", &[("iron", None), ("redstone", None)]);
        let holder = trim_material(true, "minecraft:provides_trim_material").unwrap();
        assert_eq!(holder.component(), DataComponentType::ProvidesTrimMaterial);
        let expected = DataComponentValue::ProvidesTrimMaterial(Box::new(TrimMaterialHolder::RegistryId(1)));
        assert_eq!(holder.resolve(&registries), Some(expected));
        let id = trim_material(false, "minecraft:chicken/variant").unwrap();
        assert_eq!(id.resolve(&registries), Some(DataComponentValue::Int(1)));
        // An entry that the server doesn't have is left out
        assert_eq!(holder.resolve(&JavaRegistryProvider::default()), None);
        assert_eq!(id.resolve(&JavaRegistryProvider::default()), None);
    }

    #[test]
    fn a_set_has_all_its_entries() {
        let set = |registry| {
            let references = ["minecraft:cat", "minecraft:13"];
            let mut json = json!({"component": "repairable", "references": references});
            json["type"] = "holder_set".into();
            json["registry"] = registry;
            ResolvableComponent::parse(json).unwrap()
        };
        let registries = registries("minecraft:jukebox_song", &[("13", None), ("cat", None)]);
        let ids = |ids| Some(DataComponentValue::HolderSet(HolderSet::Direct(ids)));
        let songs = set("minecraft:jukebox_song".into());
        assert_eq!(songs.resolve(&registries), ids(vec![1, 0]));
        assert_eq!(songs.resolve(&JavaRegistryProvider::default()), None);
        assert_eq!(set(serde_json::Value::Null).resolve(&registries), ids(vec![]));
    }

    #[test]
    fn components_we_do_not_know_are_an_error() {
        assert!(trim_material(true, "minecraft:new").is_err());
        assert!(trim_material(true, "minecraft:damage_type").is_err());
        assert!(ResolvableComponent::parse(json!({"component": "damage", "type": "new"})).is_err());
        let set = json!({"component": "repairable", "type": "holder_set", "registry": "minecraft:new"});
        assert!(ResolvableComponent::parse(set).unwrap_err().contains("minecraft:new"));
    }
}
