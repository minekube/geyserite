//! Version 1 custom block mappings reader.
//!
//! Ported from: org/geysermc/geyser/registry/mappings/versions/block/BlockMappingsReader_v1.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/versions/block/BlockMappingsReader_v1.java

use crate::item::exception::InvalidCustomMappingsFileException;
use crate::level::block::{GeyserCustomBlockComponents, GeyserCustomBlockData, GeyserMaterialInstance};
use crate::level::block::geyser_custom_block_data::CreativeCategory;
use crate::registry::block::BlockRegistries;
use crate::registry::mappings::{CustomBlockMapping, CustomBlockStateMapping, MappingsReader};
use crate::util::block_utils::BlockUtils;
use crate::util::math::MathUtils;
use crate::util::MinecraftKey;
use crate::GeyserImpl;
use geyserite_api::block::custom::component::{
    BoxComponent, CustomBlockComponents, GeometryComponent, MaterialInstance, PlacementConditions,
    PlacementConditionsBlockFilterType as BlockFilterType, PlacementConditionsFace as Face,
    TransformationComponent,
};
use geyserite_api::block::custom::CustomBlockPermutation;
use indexmap::{IndexMap, IndexSet};
use serde_json::{Map as JsonMap, Value as JsonValue};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Reads `blocks` mappings with `format_version: 1`.
pub struct BlockMappingsReaderV1;

impl MappingsReader<String, CustomBlockMapping> for BlockMappingsReaderV1 {
    fn read(&self, file: &Path, mappings: &JsonMap<String, JsonValue>, consumer: &mut dyn FnMut(String, CustomBlockMapping)) {
        for (key, value) in mappings {
            if !value.is_object() {
                continue;
            }
            let identifier = MinecraftKey::parse(key).as_string();
            match self.read_block_mapping_entry(&identifier, value) {
                Ok(mapping) => consumer(identifier, mapping),
                Err(error) => {
                    GeyserImpl::instance().logger().error(&format!(
                        "Error in registering blocks for custom mapping file: {}",
                        file.display()
                    ));
                    GeyserImpl::instance()
                        .logger()
                        .error(&format!("due to entry: {key}: {error}"));
                }
            }
        }
    }
}

impl BlockMappingsReaderV1 {
    fn read_block_mapping_entry(
        &self,
        identifier: &str,
        element: &JsonValue,
    ) -> Result<CustomBlockMapping, InvalidCustomMappingsFileException> {
        let object = element
            .as_object()
            .ok_or_else(|| InvalidCustomMappingsFileException::new(format!("Invalid block mappings entry: {element}")))?;
        let name = object
            .get("name")
            .and_then(JsonValue::as_str)
            .filter(|name| !name.is_empty())
            .ok_or_else(|| InvalidCustomMappingsFileException::new("A block entry has no name"))?;
        let included_in_creative_inventory = object
            .get("included_in_creative_inventory")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
        let creative_category = match object.get("creative_category").and_then(JsonValue::as_str) {
            Some(category) if category.eq_ignore_ascii_case("construction") => Some(CreativeCategory::Construction),
            Some(category) if category.eq_ignore_ascii_case("nature") => Some(CreativeCategory::Nature),
            Some(category) if category.eq_ignore_ascii_case("equipment") => Some(CreativeCategory::Equipment),
            Some(category) if category.eq_ignore_ascii_case("items") => Some(CreativeCategory::Items),
            Some(category) if category.eq_ignore_ascii_case("none") => None,
            None => None,
            Some(category) => {
                return Err(InvalidCustomMappingsFileException::new(format!(
                    "Invalid creative category \"{category}\" for block \"{name}\""
                )));
            }
        };
        let creative_group = object.get("creative_group").and_then(JsonValue::as_str).map(str::to_owned);
        let only_override_states = object
            .get("only_override_states")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
        let block_data_builder = GeyserCustomBlockData::builder()
            .name(name.to_owned())
            .included_in_creative_inventory(included_in_creative_inventory)
            .creative_category(creative_category)
            .creative_group(creative_group);
        let registry = BlockRegistries::java_block_state_identifier_to_id()
            .get()
            .ok_or_else(|| InvalidCustomMappingsFileException::new("Java block state registry has not been populated"))?;

        if registry.contains_key(identifier) {
            let components = self.create_custom_block_components_mapping(element, identifier, name)?;
            let data = block_data_builder
                .components(components)
                .build()
                .map_err(InvalidCustomMappingsFileException::new)?;
            let mut states = HashMap::new();
            states.insert(
                identifier.to_owned(),
                CustomBlockStateMapping::new(data.default_block_state().clone(), None),
            );
            return Ok(CustomBlockMapping::new(data, states, identifier, !only_override_states));
        }

        let mut components_by_state = IndexMap::new();
        if let Some(JsonValue::Object(overrides)) = object.get("state_overrides") {
            for (state_suffix, override_value) in overrides {
                let state = format!("{identifier}[{state_suffix}]");
                if !registry.contains_key(&state) {
                    return Err(InvalidCustomMappingsFileException::new(format!(
                        "Unknown Java block state: {state} for state_overrides."
                    )));
                }
                components_by_state.insert(
                    state.clone(),
                    self.create_custom_block_components_mapping(override_value, &state, name)?,
                );
            }
        }
        if components_by_state.is_empty() && only_override_states {
            return Err(InvalidCustomMappingsFileException::new(format!(
                "Block entry for {identifier} has only_override_states set to true, but has no state_overrides."
            )));
        }
        if !only_override_states {
            for state in registry.keys().filter(|state| state.starts_with(&format!("{identifier}["))) {
                if !components_by_state.contains_key(state) {
                    components_by_state.insert(
                        state.clone(),
                        self.create_custom_block_components_mapping(element, state, name)?,
                    );
                }
            }
        }
        if components_by_state.is_empty() {
            return Err(InvalidCustomMappingsFileException::new(format!("Unknown Java block: {identifier}")));
        }
        let first_state = components_by_state.first().unwrap().0;
        let default_components = self.create_custom_block_components_mapping(element, first_state, name)?;
        self.create_custom_block_mapping(block_data_builder.components(default_components), components_by_state, identifier, !only_override_states)
    }

    fn create_custom_block_mapping(
        &self,
        mut builder: crate::level::block::GeyserCustomBlockDataBuilder,
        components_by_state: IndexMap<String, GeyserCustomBlockComponents>,
        identifier: &str,
        override_item: bool,
    ) -> Result<CustomBlockMapping, InvalidCustomMappingsFileException> {
        let mut values_by_property: IndexMap<String, IndexSet<String>> = IndexMap::new();
        let mut state_properties = IndexMap::new();
        let mut permutations = Vec::new();
        for (state, components) in &components_by_state {
            let pairs = Self::split_state_string(state)?;
            let mut conditions = Vec::with_capacity(pairs.len());
            let mut properties = Vec::with_capacity(pairs.len());
            for pair in pairs {
                let (property, value) = pair.split_once('=').ok_or_else(|| {
                    InvalidCustomMappingsFileException::new(format!("Invalid Java block state: {state}"))
                })?;
                values_by_property
                    .entry(property.to_owned())
                    .or_default()
                    .insert(value.to_owned());
                conditions.push(format!("q.block_property('{property}') == '{value}'"));
                properties.push((property.to_owned(), value.to_owned()));
            }
            permutations.push(CustomBlockPermutation::new(components.clone_box(), conditions.join(" && ")));
            state_properties.insert(state.clone(), properties);
        }
        for (property, values) in values_by_property {
            builder = builder.string_property(property, values.into_iter().collect());
        }
        let data = builder
            .permutations(permutations)
            .build()
            .map_err(InvalidCustomMappingsFileException::new)?;
        let mut states = HashMap::new();
        for (state, properties) in state_properties {
            let mut state_builder = data.block_state_builder();
            for (property, value) in properties {
                state_builder = state_builder.string_property(property, value);
            }
            let custom_state = state_builder.build().map_err(InvalidCustomMappingsFileException::new)?;
            states.insert(state, CustomBlockStateMapping::new(custom_state, None));
        }
        Ok(CustomBlockMapping::new(data, states, identifier, override_item))
    }

    fn create_custom_block_components_mapping(
        &self,
        element: &JsonValue,
        state_key: &str,
        name: &str,
    ) -> Result<GeyserCustomBlockComponents, InvalidCustomMappingsFileException> {
        let id = BlockRegistries::java_block_state_identifier_to_id()
            .get()
            .and_then(|registry| registry.get(state_key))
            .copied()
            .unwrap_or(-1);
        let baseline = self.create_box_component_from_id(id);
        let mut builder = GeyserCustomBlockComponents::builder()
            .collision_boxes_unchecked(vec![baseline.clone()])
            .selection_box_unchecked(baseline);
        let Some(node) = element.as_object() else {
            return Ok(builder.build());
        };
        if let Some(selection_box) = node.get("selection_box") {
            if let Some(selection_box) = Self::read_box_component(selection_box) {
                builder = builder.selection_box_unchecked(selection_box);
            }
        }
        let mut collision_boxes = node
            .get("collision_box")
            .and_then(Self::read_box_components)
            .unwrap_or_else(|| vec![self.create_box_component_from_id(id)]);
        if let Some(extended_collision_box) = node
            .get("extended_collision_box")
            .and_then(Self::read_box_component)
        {
            // Java retains this deprecated mapping syntax by translating it to a
            // second collision box above the block, clamped to Bedrock's 24-unit
            // collision height. Keep the same compatibility behavior.
            let mut origin_y = extended_collision_box.origin_y + 16.0;
            let mut size_y = extended_collision_box.size_y;
            if origin_y >= 24.0 {
                origin_y = 16.0;
                size_y = 8.0;
            } else if origin_y + size_y > 24.0 {
                size_y = 24.0 - origin_y;
            }
            collision_boxes.push(BoxComponent::new(
                extended_collision_box.origin_x,
                origin_y,
                extended_collision_box.origin_z,
                extended_collision_box.size_x,
                size_y,
                extended_collision_box.size_z,
            ));
        }
        if collision_boxes.len() > 16 {
            return Err(InvalidCustomMappingsFileException::new(
                "Cannot have more than 16 collision boxes",
            ));
        }
        builder = builder.collision_boxes_unchecked(collision_boxes);
        let destructible = node
            .get("destructible_by_mining")
            .and_then(JsonValue::as_f64)
            .unwrap_or(f64::MAX) as f32;
        builder = builder.destructible_by_mining_unchecked(destructible);
        if let Some(geometry) = node.get("geometry") {
            builder = builder.geometry(Self::create_geometry_component(geometry));
        }
        builder = builder.display_name(node.get("display_name").and_then(JsonValue::as_str).unwrap_or(name).to_owned());
        if let Some(value) = node.get("friction").and_then(JsonValue::as_f64) {
            builder = builder.friction_unchecked(value as f32);
        }
        if let Some(value) = node.get("light_emission").and_then(JsonValue::as_i64) {
            builder = builder.light_emission_unchecked(value as i32);
        }
        if let Some(value) = node.get("light_dampening").and_then(JsonValue::as_i64) {
            builder = builder.light_dampening_unchecked(value as i32);
        }
        builder = builder.place_air(node.get("place_air").and_then(JsonValue::as_bool).unwrap_or(true));
        if let Some(transformation) = node.get("transformation").and_then(JsonValue::as_object) {
            builder = builder.transformation_unchecked(Self::create_transformation_component(transformation));
        }
        if node.contains_key("unit_cube") {
            builder = builder.geometry(GeometryComponent::builder().identifier("minecraft:geometry.full_block".to_owned()).build());
        }
        if let Some(materials) = node.get("material_instances").and_then(JsonValue::as_object) {
            for (key, material) in materials {
                if let Some(material) = material.as_object() {
                    builder = builder.material_instance(key.clone(), Self::create_material_instance_component(material));
                }
            }
        }
        if let Some(conditions) = node
            .get("placement_filter")
            .and_then(JsonValue::as_object)
            .and_then(|filter| filter.get("conditions"))
            .and_then(JsonValue::as_array)
        {
            builder = builder.placement_filter(Self::create_placement_filter_component(conditions));
        }
        if let Some(tags) = node.get("tags").and_then(JsonValue::as_array) {
            builder = builder.tags(tags.iter().filter_map(JsonValue::as_str).map(str::to_owned).collect());
        }
        Ok(builder.build())
    }

    fn create_box_component_from_id(&self, java_id: i32) -> BoxComponent {
        let Some(collision) = BlockUtils::get_collision(java_id) else {
            return BoxComponent::empty_box();
        };
        let boxes = collision.bounding_boxes();
        if boxes.is_empty() {
            return BoxComponent::empty_box();
        }
        let (mut min_x, mut min_y, mut min_z) = (5.0f32, 5.0f32, 5.0f32);
        let (mut max_x, mut max_y, mut max_z) = (-5.0f32, -5.0f32, -5.0f32);
        for bounding_box in boxes {
            let (offset_x, offset_y, offset_z) = (
                bounding_box.size_x() as f32 * 0.5,
                bounding_box.size_y() as f32 * 0.5,
                bounding_box.size_z() as f32 * 0.5,
            );
            min_x = min_x.min(bounding_box.middle_x() as f32 - offset_x);
            min_y = min_y.min(bounding_box.middle_y() as f32 - offset_y);
            min_z = min_z.min(bounding_box.middle_z() as f32 - offset_z);
            max_x = max_x.max(bounding_box.middle_x() as f32 + offset_x);
            max_y = max_y.max(bounding_box.middle_y() as f32 + offset_y);
            max_z = max_z.max(bounding_box.middle_z() as f32 + offset_z);
        }
        min_x = MathUtils::clamp_f32(min_x, 0.0, 1.0);
        min_y = MathUtils::clamp_f32(min_y, 0.0, 1.0);
        min_z = MathUtils::clamp_f32(min_z, 0.0, 1.0);
        max_x = MathUtils::clamp_f32(max_x, 0.0, 1.0);
        max_y = MathUtils::clamp_f32(max_y, 0.0, 1.0);
        max_z = MathUtils::clamp_f32(max_z, 0.0, 1.0);
        BoxComponent::new(
            16.0 * (1.0 - max_x) - 8.0,
            16.0 * min_y,
            16.0 * min_z - 8.0,
            16.0 * (max_x - min_x),
            16.0 * (max_y - min_y),
            16.0 * (max_z - min_z),
        )
    }

    fn read_box_component(element: &JsonValue) -> Option<BoxComponent> {
        let object = element.as_object()?;
        let origin = object.get("origin")?.as_array()?;
        let size = object.get("size")?.as_array()?;
        Some(BoxComponent::new(
            origin.get(0)?.as_f64()? as f32,
            origin.get(1)?.as_f64()? as f32,
            origin.get(2)?.as_f64()? as f32,
            size.get(0)?.as_f64()? as f32,
            size.get(1)?.as_f64()? as f32,
            size.get(2)?.as_f64()? as f32,
        ))
    }

    /// Reads Java's accepted single-object or array collision-box syntax.
    fn read_box_components(element: &JsonValue) -> Option<Vec<BoxComponent>> {
        match element {
            JsonValue::Object(_) => Self::read_box_component(element).map(|box_component| vec![box_component]),
            JsonValue::Array(values) => {
                let boxes: Vec<_> = values.iter().filter_map(Self::read_box_component).collect();
                (!boxes.is_empty()).then_some(boxes)
            }
            _ => None,
        }
    }

    fn create_geometry_component(element: &JsonValue) -> GeometryComponent {
        if let Some(identifier) = element.as_str() {
            return GeometryComponent::builder().identifier(identifier.to_owned()).build();
        }
        let object = element.as_object().unwrap();
        let mut builder = GeometryComponent::builder();
        if let Some(identifier) = object.get("identifier").and_then(JsonValue::as_str) {
            builder = builder.identifier(identifier.to_owned());
        }
        if let Some(visibility) = object.get("bone_visibility").and_then(JsonValue::as_object) {
            let values = visibility
                .iter()
                .filter_map(|(key, value)| match value {
                    JsonValue::Bool(value) => Some((key.clone(), if *value { "1" } else { "0" }.to_owned())),
                    JsonValue::String(value) => Some((key.clone(), value.clone())),
                    _ => None,
                })
                .collect();
            builder = builder.bone_visibility(Some(values));
        }
        builder.build()
    }

    fn create_transformation_component(object: &JsonMap<String, JsonValue>) -> TransformationComponent {
        let read_i32 = |key: &str| -> [i32; 3] {
            object.get(key).and_then(JsonValue::as_array).map(|values| [
                values.get(0).and_then(JsonValue::as_i64).unwrap_or(0) as i32,
                values.get(1).and_then(JsonValue::as_i64).unwrap_or(0) as i32,
                values.get(2).and_then(JsonValue::as_i64).unwrap_or(0) as i32,
            ]).unwrap_or([0; 3])
        };
        let read_f32 = |key: &str, default: f32| -> [f32; 3] {
            object.get(key).and_then(JsonValue::as_array).map(|values| [
                values.get(0).and_then(JsonValue::as_f64).unwrap_or(default as f64) as f32,
                values.get(1).and_then(JsonValue::as_f64).unwrap_or(default as f64) as f32,
                values.get(2).and_then(JsonValue::as_f64).unwrap_or(default as f64) as f32,
            ]).unwrap_or([default; 3])
        };
        let rotation = read_i32("rotation");
        let scale = read_f32("scale", 1.0);
        let translation = read_f32("translation", 0.0);
        TransformationComponent::new(
            rotation[0], rotation[1], rotation[2], scale[0], scale[1], scale[2],
            translation[0], translation[1], translation[2],
        )
    }

    fn create_material_instance_component(object: &JsonMap<String, JsonValue>) -> MaterialInstance {
        GeyserMaterialInstance::builder()
            .texture(object.get("texture").and_then(JsonValue::as_str).map(str::to_owned))
            .render_method(Some(object.get("render_method").and_then(JsonValue::as_str).unwrap_or("opaque").to_owned()))
            .face_dimming(object.get("face_dimming").and_then(JsonValue::as_bool).unwrap_or(true))
            .ambient_occlusion(object.get("ambient_occlusion").and_then(JsonValue::as_bool).unwrap_or(true))
            .build()
    }

    fn create_placement_filter_component(values: &[JsonValue]) -> Vec<PlacementConditions> {
        values.iter().filter_map(JsonValue::as_object).map(|condition| {
            let faces = condition.get("allowed_faces").and_then(JsonValue::as_array).into_iter().flatten()
                .filter_map(JsonValue::as_str).filter_map(|face| face.to_uppercase().parse::<Face>().ok()).collect::<HashSet<_>>();
            let mut filters = IndexMap::new();
            for filter in condition.get("block_filter").and_then(JsonValue::as_array).into_iter().flatten() {
                if let Some(tag) = filter.as_object().and_then(|object| object.get("tags")).and_then(JsonValue::as_str) {
                    filters.insert(tag.to_owned(), BlockFilterType::Tag);
                } else if let Some(block) = filter.as_str() {
                    filters.insert(block.to_owned(), BlockFilterType::Block);
                }
            }
            PlacementConditions::new(faces, filters)
        }).collect()
    }

    fn split_state_string(state: &str) -> Result<Vec<&str>, InvalidCustomMappingsFileException> {
        let open = state.find('[').ok_or_else(|| InvalidCustomMappingsFileException::new(format!("Invalid Java block state: {state}")))?;
        let states = state.get(open + 1..state.len().saturating_sub(1))
            .ok_or_else(|| InvalidCustomMappingsFileException::new(format!("Invalid Java block state: {state}")))?;
        Ok(states.split(',').collect())
    }
}

#[cfg(test)]
mod tests {
    use super::BlockMappingsReaderV1;
    use crate::level::block::geyser_custom_block_data::CreativeCategory;
    use crate::registry::block::BlockRegistries;
    use crate::registry::mappings::mappings_config_reader::MappingsConfigReader;
    use crate::registry::mappings::{MappingsReader, MappingsType};
    use serde_json::json;
    use std::collections::HashMap;
    use std::path::Path;

    #[test]
    fn reads_a_single_state_block_and_its_creative_fields() {
        BlockRegistries::java_block_state_identifier_to_id().get_or_init(|| {
            HashMap::from([("minecraft:test_block".to_owned(), 1)])
        });
        let mappings = json!({
            "test_block": {
                "name": "test_block",
                "included_in_creative_inventory": true,
                "creative_category": "construction",
                "creative_group": "itemGroup.name.test"
            }
        });
        let mut received = Vec::new();
        BlockMappingsReaderV1.read(Path::new("test.json"), mappings.as_object().unwrap(), &mut |key, value| {
            received.push((key, value));
        });
        assert_eq!(received.len(), 1);
        let (identifier, mapping) = received.pop().unwrap();
        assert_eq!(identifier, "minecraft:test_block");
        assert!(mapping.data.included_in_creative_inventory());
        assert_eq!(mapping.data.creative_category(), Some(CreativeCategory::Construction));
        assert_eq!(mapping.data.creative_group(), Some("itemGroup.name.test"));
        assert!(mapping.states.contains_key("minecraft:test_block"));
        assert!(mapping.override_item);
    }

    #[test]
    fn reads_collision_box_arrays_and_deprecated_extended_collision() {
        BlockRegistries::java_block_state_identifier_to_id().get_or_init(|| {
            HashMap::from([("minecraft:test_block".to_owned(), 1)])
        });
        let components = BlockMappingsReaderV1
            .create_custom_block_components_mapping(
                &json!({
                    "collision_box":[
                        {"origin":[-8, 0, -8], "size":[8, 16, 16]},
                        {"origin":[0, 0, -8], "size":[8, 16, 16]}
                    ],
                    "extended_collision_box":{"origin":[-8, 0, -8], "size":[16, 8, 16]}
                }),
                "minecraft:test_block",
                "test_block",
            )
            .unwrap();
        use geyserite_api::block::custom::component::CustomBlockComponents;
        assert_eq!(components.collision_boxes().len(), 3);
        assert_eq!(components.collision_boxes()[2].origin_y, 16.0);
    }

    #[test]
    fn temporary_custom_mapping_file_produces_a_block_override() {
        BlockRegistries::java_block_state_identifier_to_id().get_or_init(|| {
            HashMap::from([("minecraft:test_block".to_owned(), 1)])
        });
        let directory = std::env::temp_dir().join(format!(
            "geyserite-custom-block-mapping-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(
            directory.join("mapping.json"),
            r#"{"format_version":1,"blocks":{"test_block":{"name":"from_temp_mapping","collision_box":[{"origin":[-8,0,-8],"size":[16,8,16]},{"origin":[-4,8,-4],"size":[8,8,8]}]}}}"#,
        )
        .unwrap();
        let mut mappings = Vec::new();
        MappingsConfigReader::load_custom_mappings_from_directory(
            &MappingsType::blocks(),
            &directory,
            &mut |identifier, mapping| mappings.push((identifier, mapping)),
        );
        std::fs::remove_dir_all(&directory).unwrap();

        assert_eq!(mappings.len(), 1);
        assert_eq!(mappings[0].0, "minecraft:test_block");
        assert_eq!(mappings[0].1.data.identifier(), "geyser_custom:from_temp_mapping");
        use geyserite_api::block::custom::component::CustomBlockComponents;
        assert_eq!(mappings[0].1.data.components().unwrap().collision_boxes().len(), 2);
    }
}
