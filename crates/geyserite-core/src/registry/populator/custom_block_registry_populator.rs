//! Custom-block staged registry population.
//!
//! Ported from: org/geysermc/geyser/registry/populator/CustomBlockRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/CustomBlockRegistryPopulator.java

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use parking_lot::RwLock;

use crate::level::block::{GeyserCustomBlockData, GeyserCustomBlockState};
use crate::level::block::geyser_custom_block_data::CreativeCategory;
use crate::registry::mappings::mappings_config_reader::MappingsConfigReader;
use crate::registry::mappings::MappingsType;
use crate::registry::BlockRegistries;
use crate::GeyserImpl;
use geyserite_api::block::custom::component::{BoxComponent, CustomBlockComponents};
use geyserite_api::block::custom::property::{PropertyType, PropertyValue};
use valence_nbt as vnbt;

#[derive(Default)]
struct CustomBlockRegistry {
    blocks: Vec<Arc<GeyserCustomBlockData>>,
    vanilla_state_overrides: HashMap<i32, GeyserCustomBlockState>,
    populated_stages: Vec<Stage>,
}

fn registry() -> &'static RwLock<CustomBlockRegistry> {
    static REGISTRY: OnceLock<RwLock<CustomBlockRegistry>> = OnceLock::new();
    REGISTRY.get_or_init(|| RwLock::new(CustomBlockRegistry::default()))
}

/// Population stages used by [`CustomBlockRegistryPopulator`]. Their ordering is deliberately
/// kept identical to `BlockRegistries.populate()` in Java Geyser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Definition,
    VanillaRegistration,
    NonVanillaRegistration,
    CustomRegistration,
}

/// Registers mapping-defined custom blocks and their Java-state substitutions.
pub struct CustomBlockRegistryPopulator;

impl CustomBlockRegistryPopulator {
    /// Runs one Java-equivalent population stage.
    pub fn populate(stage: Stage) {
        if !GeyserImpl::instance().config().gameplay().enable_custom_content() {
            tracing::debug!(?stage, "Custom content disabled; skipping custom block population");
            return;
        }

        match stage {
            Stage::Definition => {
                // Standalone has no extension lifecycle callback. Resetting here has the same
                // effect as Java's fresh definition collection before that callback is fired.
                *registry().write() = CustomBlockRegistry::default();
            }
            Stage::VanillaRegistration => Self::load_mapping_defined_blocks(),
            // Non-vanilla Java block-state registrations require a Java server extension to
            // supply GeyserNonVanillaCustomBlockData. Standalone has no such producer, but this
            // stage must remain in sequence before the palette is assembled.
            Stage::NonVanillaRegistration | Stage::CustomRegistration => {}
        }
        registry().write().populated_stages.push(stage);
    }

    fn load_mapping_defined_blocks() {
        let Some(state_ids) = BlockRegistries::java_block_state_identifier_to_id().get() else {
            tracing::error!("Java block-state registry was not initialized before custom mappings");
            return;
        };

        let mut mappings = Vec::new();
        MappingsConfigReader::load_custom_mappings_from_json(&MappingsType::blocks(), &mut |_, mapping| {
            mappings.push(mapping);
        });

        let mut custom_blocks = Vec::new();
        let mut overrides = HashMap::new();
        for mapping in mappings {
            if !custom_blocks
                .iter()
                .any(|block: &Arc<GeyserCustomBlockData>| block.identifier() == mapping.data.identifier())
            {
                custom_blocks.push(Arc::clone(&mapping.data));
            }
            for (java_state, state_mapping) in mapping.states {
                let Some(java_id) = state_ids.get(&java_state).copied() else {
                    // The reader normally validates this; retain Java's defensive behavior for
                    // mappings supplied by a future reader implementation.
                    tracing::warn!(%java_state, "Skipping custom mapping for unknown Java block state");
                    continue;
                };
                if overrides.insert(java_id, state_mapping.state).is_some() {
                    tracing::warn!(java_id, "Multiple custom mappings target the same Java block state; the later file wins");
                }
            }
        }

        let mut registry = registry().write();
        registry.blocks = custom_blocks;
        registry.vanilla_state_overrides = overrides;
    }

    /// Java runtime state ID -> custom Bedrock state substitutions assembled during the vanilla
    /// registration stage. The palette builder consumes this before serializing StartGame data.
    pub(crate) fn vanilla_state_overrides() -> HashMap<i32, GeyserCustomBlockState> {
        registry().read().vanilla_state_overrides.clone()
    }

    /// Custom block definitions that must be emitted through StartGame block properties.
    pub(crate) fn registered_blocks() -> Vec<Arc<GeyserCustomBlockData>> {
        registry().read().blocks.clone()
    }

    /// Produces Java's `BlockPropertyData` NBT payload (without its identifier). This is kept
    /// alongside staged registration so palette entries and the declaration cannot diverge.
    pub(crate) fn block_property_data(block: &GeyserCustomBlockData, block_id: i32) -> vnbt::Compound {
        let permutations = block
            .permutations()
            .iter()
            .map(|permutation| {
                let mut entry = vnbt::Compound::new();
                entry.insert(
                    "components".to_string(),
                    vnbt::Value::Compound(Self::components_nbt(permutation.components.as_ref())),
                );
                entry.insert("condition".to_string(), vnbt::Value::String(permutation.condition.clone()));
                entry
            })
            .collect();
        let properties = block
            .properties()
            .values()
            .map(|property| {
                let mut entry = vnbt::Compound::new();
                entry.insert("name".to_string(), vnbt::Value::String(property.name().to_string()));
                let values = match property.property_type() {
                    PropertyType::Boolean => vnbt::List::Byte(vec![0, 1]),
                    PropertyType::Integer => vnbt::List::Int(
                        property.values().iter().filter_map(|value| match value {
                            PropertyValue::Integer(value) => Some(*value),
                            _ => None,
                        }).collect(),
                    ),
                    PropertyType::String => vnbt::List::String(
                        property.values().iter().filter_map(|value| match value {
                            PropertyValue::String(value) => Some(value.clone()),
                            _ => None,
                        }).collect(),
                    ),
                };
                entry.insert("enum".to_string(), vnbt::Value::List(values));
                entry
            })
            .collect();
        let mut menu_category = vnbt::Compound::new();
        menu_category.insert(
            "category".to_string(),
            vnbt::Value::String(match block.creative_category() {
                Some(CreativeCategory::Construction) => "construction",
                Some(CreativeCategory::Nature) => "nature",
                Some(CreativeCategory::Equipment) => "equipment",
                Some(CreativeCategory::Items) => "items",
                None => "none",
            }.to_string()),
        );
        menu_category.insert("group".to_string(), vnbt::Value::String(block.creative_group().unwrap_or_default().to_string()));
        menu_category.insert("is_hidden_in_commands".to_string(), vnbt::Value::Byte(0));
        let mut vanilla_data = vnbt::Compound::new();
        vanilla_data.insert("block_id".to_string(), vnbt::Value::Int(block_id));
        let mut result = vnbt::Compound::new();
        result.insert(
            "components".to_string(),
            vnbt::Value::Compound(block.components().map(|components| Self::components_nbt(components)).unwrap_or_default()),
        );
        result.insert("menu_category".to_string(), vnbt::Value::Compound(menu_category));
        result.insert("molangVersion".to_string(), vnbt::Value::Int(1));
        result.insert("permutations".to_string(), vnbt::Value::List(vnbt::List::Compound(permutations)));
        result.insert("properties".to_string(), vnbt::Value::List(vnbt::List::Compound(properties)));
        result.insert("vanilla_block_data".to_string(), vnbt::Value::Compound(vanilla_data));
        result
    }

    fn components_nbt(components: &dyn CustomBlockComponents) -> vnbt::Compound {
        let mut result = vnbt::Compound::new();
        if let Some(display_name) = components.display_name() {
            let mut value = vnbt::Compound::new();
            value.insert("value".to_string(), vnbt::Value::String(display_name.to_string()));
            result.insert("minecraft:display_name".to_string(), vnbt::Value::Compound(value));
        }
        if let Some(selection_box) = components.selection_box() {
            result.insert("minecraft:selection_box".to_string(), vnbt::Value::Compound(Self::box_nbt(selection_box)));
        }
        if !components.collision_boxes().is_empty() {
            result.insert(
                "minecraft:collision_box".to_string(),
                vnbt::Value::Compound(Self::collision_boxes_nbt(components.collision_boxes())),
            );
        }
        if let Some(geometry) = components.geometry() {
            let mut value = vnbt::Compound::new();
            value.insert("identifier".to_string(), vnbt::Value::String(geometry.identifier().to_string()));
            if let Some(bones) = geometry.bone_visibility() {
                let mut visibility = vnbt::Compound::new();
                for (name, value) in bones {
                    visibility.insert(name.clone(), vnbt::Value::String(value.clone()));
                }
                value.insert("bone_visibility".to_string(), vnbt::Value::Compound(visibility));
            }
            result.insert("minecraft:geometry".to_string(), vnbt::Value::Compound(value));
        }
        if !components.material_instances().is_empty() {
            let mut materials = vnbt::Compound::new();
            for (name, material) in components.material_instances() {
                let mut entry = vnbt::Compound::new();
                entry.insert("ambient_occlusion".to_string(), vnbt::Value::Byte(material.ambient_occlusion() as i8));
                entry.insert("isotropic".to_string(), vnbt::Value::Byte(material.isotropic() as i8));
                entry.insert("packed_bools".to_string(), vnbt::Value::Byte(material.face_dimming() as i8));
                if let Some(render_method) = material.render_method() {
                    entry.insert("render_method".to_string(), vnbt::Value::String(render_method.to_string()));
                }
                if let Some(tint_method) = material.tint_method() {
                    entry.insert("tint_method".to_string(), vnbt::Value::String(tint_method.to_string()));
                }
                if let Some(texture) = material.texture() {
                    entry.insert("texture".to_string(), vnbt::Value::String(texture.to_string()));
                }
                materials.insert(name.clone(), vnbt::Value::Compound(entry));
            }
            let mut material_instances = vnbt::Compound::new();
            material_instances.insert("mappings".to_string(), vnbt::Value::Compound(vnbt::Compound::new()));
            material_instances.insert("materials".to_string(), vnbt::Value::Compound(materials));
            result.insert("minecraft:material_instances".to_string(), vnbt::Value::Compound(material_instances));
        }
        if let Some(placement_filter) = components.placement_filter() {
            let conditions = placement_filter.iter().map(|condition| {
                let allowed_faces = condition.allowed_faces().iter().fold(0u8, |faces, face| {
                    faces | match face {
                        geyserite_api::block::custom::component::Face::Down => 1,
                        geyserite_api::block::custom::component::Face::Up => 2,
                        geyserite_api::block::custom::component::Face::North => 4,
                        geyserite_api::block::custom::component::Face::South => 8,
                        geyserite_api::block::custom::component::Face::West => 16,
                        geyserite_api::block::custom::component::Face::East => 32,
                    }
                });
                let filters = condition.block_filters().iter().map(|(value, kind)| {
                    let mut filter = vnbt::Compound::new();
                    match kind {
                        geyserite_api::block::custom::component::BlockFilterType::Block => {
                            filter.insert("name".to_string(), vnbt::Value::String(value.clone()));
                        }
                        geyserite_api::block::custom::component::BlockFilterType::Tag => {
                            filter.insert("tags".to_string(), vnbt::Value::String(value.clone()));
                            filter.insert("tags_version".to_string(), vnbt::Value::Int(6));
                        }
                    }
                    filter
                }).collect();
                let mut entry = vnbt::Compound::new();
                entry.insert("allowed_faces".to_string(), vnbt::Value::Byte(allowed_faces as i8));
                entry.insert("block_filters".to_string(), vnbt::Value::List(vnbt::List::Compound(filters)));
                entry
            }).collect();
            let mut value = vnbt::Compound::new();
            value.insert("conditions".to_string(), vnbt::Value::List(vnbt::List::Compound(conditions)));
            result.insert("minecraft:placement_filter".to_string(), vnbt::Value::Compound(value));
        }
        if let Some(value) = components.destructible_by_mining() {
            result.insert("minecraft:destructible_by_mining".to_string(), vnbt::Value::Compound(vnbt::Compound::from_iter([("value".to_string(), vnbt::Value::Float(value))])));
        }
        if let Some(value) = components.friction() {
            result.insert("minecraft:friction".to_string(), vnbt::Value::Compound(vnbt::Compound::from_iter([("value".to_string(), vnbt::Value::Float(value))])));
        }
        if let Some(value) = components.light_emission() {
            result.insert("minecraft:light_emission".to_string(), vnbt::Value::Compound(vnbt::Compound::from_iter([("emission".to_string(), vnbt::Value::Byte(value as i8))])));
        }
        if let Some(value) = components.light_dampening() {
            result.insert("minecraft:light_dampening".to_string(), vnbt::Value::Compound(vnbt::Compound::from_iter([("lightLevel".to_string(), vnbt::Value::Byte(value as i8))])));
        }
        if let Some(value) = components.transformation() {
            let mut transformation = vnbt::Compound::new();
            transformation.insert("RX".to_string(), vnbt::Value::Int(value.rx / 90));
            transformation.insert("RY".to_string(), vnbt::Value::Int(value.ry / 90));
            transformation.insert("RZ".to_string(), vnbt::Value::Int(value.rz / 90));
            transformation.insert("SX".to_string(), vnbt::Value::Float(value.sx));
            transformation.insert("SY".to_string(), vnbt::Value::Float(value.sy));
            transformation.insert("SZ".to_string(), vnbt::Value::Float(value.sz));
            transformation.insert("TX".to_string(), vnbt::Value::Float(value.tx));
            transformation.insert("TY".to_string(), vnbt::Value::Float(value.ty));
            transformation.insert("TZ".to_string(), vnbt::Value::Float(value.tz));
            result.insert("minecraft:transformation".to_string(), vnbt::Value::Compound(transformation));
        }
        if components.place_air() {
            result.insert("minecraft:on_player_placing".to_string(), vnbt::Value::Compound(vnbt::Compound::from_iter([("triggerType".to_string(), vnbt::Value::String("geyser:place_event".to_string()))])));
        }
        for tag in components.tags() {
            result.insert(format!("tag:{tag}"), vnbt::Value::Compound(vnbt::Compound::new()));
        }
        result
    }

    fn box_nbt(component: &BoxComponent) -> vnbt::Compound {
        let mut result = vnbt::Compound::new();
        result.insert("enabled".to_string(), vnbt::Value::Byte((!component.is_empty()) as i8));
        result.insert("origin".to_string(), vnbt::Value::List(vnbt::List::Float(vec![component.origin_x, component.origin_y, component.origin_z])));
        result.insert("size".to_string(), vnbt::Value::List(vnbt::List::Float(vec![component.size_x, component.size_y, component.size_z])));
        result
    }

    fn collision_boxes_nbt(components: &[BoxComponent]) -> vnbt::Compound {
        let mut boxes = Vec::new();
        for component in components.iter().filter(|component| !component.is_empty()) {
            let min_x = 8.0 + component.origin_x;
            let min_y = component.origin_y;
            let min_z = 8.0 + component.origin_z;
            let mut entry = vnbt::Compound::new();
            entry.insert("minX".to_string(), vnbt::Value::Float(min_x));
            entry.insert("minY".to_string(), vnbt::Value::Float(min_y));
            entry.insert("minZ".to_string(), vnbt::Value::Float(min_z));
            entry.insert("maxX".to_string(), vnbt::Value::Float(min_x + component.size_x));
            entry.insert("maxY".to_string(), vnbt::Value::Float(min_y + component.size_y));
            entry.insert("maxZ".to_string(), vnbt::Value::Float(min_z + component.size_z));
            boxes.push(entry);
        }
        let mut result = vnbt::Compound::new();
        result.insert("enabled".to_string(), vnbt::Value::Byte((!boxes.is_empty()) as i8));
        result.insert("boxes".to_string(), vnbt::Value::List(vnbt::List::Compound(boxes)));
        result
    }

    #[cfg(test)]
    pub(crate) fn populated_stages() -> Vec<Stage> {
        registry().read().populated_stages.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::block::{GeyserCustomBlockComponents, GeyserCustomBlockData};
    use geyserite_api::block::custom::component::BoxComponent;

    #[test]
    fn records_java_stage_order() {
        for stage in [
            Stage::Definition,
            Stage::NonVanillaRegistration,
            Stage::VanillaRegistration,
            Stage::CustomRegistration,
        ] {
            CustomBlockRegistryPopulator::populate(stage);
        }
        assert_eq!(
            CustomBlockRegistryPopulator::populated_stages(),
            vec![
                Stage::Definition,
                Stage::NonVanillaRegistration,
                Stage::VanillaRegistration,
                Stage::CustomRegistration,
            ]
        );
    }

    #[test]
    fn block_property_payload_retains_every_collision_box() {
        let components = GeyserCustomBlockComponents::builder()
            .collision_boxes(vec![
                BoxComponent::new(-8.0, 0.0, -8.0, 16.0, 8.0, 16.0),
                BoxComponent::new(-4.0, 8.0, -4.0, 8.0, 8.0, 8.0),
            ])
            .unwrap()
            .build();
        let block = GeyserCustomBlockData::builder()
            .name("two_boxes".to_string())
            .components(components)
            .build()
            .unwrap();
        let payload = CustomBlockRegistryPopulator::block_property_data(&block, 7);
        let boxes = payload
            .get("components")
            .and_then(|value| match value { vnbt::Value::Compound(value) => value.get("minecraft:collision_box"), _ => None })
            .and_then(|value| match value { vnbt::Value::Compound(value) => value.get("boxes"), _ => None })
            .and_then(|value| match value { vnbt::Value::List(vnbt::List::Compound(value)) => Some(value), _ => None })
            .expect("custom block property data must contain collision boxes");
        assert_eq!(boxes.len(), 2);
    }
}
