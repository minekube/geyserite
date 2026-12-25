//! Version 1 custom block mappings reader.
//!
//! Ported from: org/geysermc/geyser/registry/mappings/versions/block/BlockMappingsReader_v1.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/versions/block/BlockMappingsReader_v1.java

use crate::level::block::JavaBlock;
use crate::level::block::BlockState;
use crate::item::exception::InvalidCustomMappingsFileException;
use crate::level::block::{GeyserCustomBlockComponents, GeyserCustomBlockData, GeyserMaterialInstance};
use crate::level::block::geyser_custom_block_data::CreativeCategory;
use crate::registry::mappings::mappings_reader::{Context, MappingsReader};
use crate::registry::mappings::CustomBlockMapping;
use crate::level::physics::BoundingBox;
use crate::registry::BlockRegistries;
use crate::util::block_utils::BlockUtils;
use crate::GeyserImpl;
use geyserite_api::block::custom::component::{
    BoxComponent, CustomBlockComponents, GeometryComponent, MaterialInstance, PlacementConditions,
    PlacementConditionsBlockFilterType as BlockFilterType, PlacementConditionsFace as Face,
    TransformationComponent,
};
use geyserite_api::block::custom::CustomBlockPermutation;
use geyserite_api::Identifier;
use indexmap::{IndexMap, IndexSet};
use serde_json::{Map as JsonMap, Value as JsonValue};
use std::collections::{HashMap, HashSet};

/// An error refuses the whole block, like the exceptions of Java
type Result<T, E = InvalidCustomMappingsFileException> = std::result::Result<T, E>;

/// Reads `blocks` mappings with `format_version: 1`.
pub struct BlockMappingsReaderV1;

impl MappingsReader<String, CustomBlockMapping> for BlockMappingsReaderV1 {
    fn read(&self, context: &mut Context<'_, String, CustomBlockMapping>) {
        for (key, value) in context.sorted_mappings() {
            if !value.is_object() {
                continue;
            }
            let result = Identifier::parse(key).map_err(|error| error.to_string()).and_then(|key| {
                let key = key.to_string();
                let mapping = self.read_block_mapping_entry(&key, value);
                context.accept(key, mapping.map_err(|error| error.to_string())?)
            });
            if let Err(error) = result {
                context.report_error(format!("failed registering blocks due to key {key}: {error}"));
            }
        }
    }
}

impl BlockMappingsReaderV1 {
    fn read_block_mapping_entry(
        &self,
        identifier: &str,
        element: &JsonValue,
    ) -> Result<CustomBlockMapping> {
        let object = element
            .as_object()
            .ok_or_else(|| InvalidCustomMappingsFileException::new(format!("Invalid block mappings entry: {element}")))?;
        let name = object.get("name").map(as_string).transpose()?.filter(|name| !name.is_empty());
        let name = &*name.ok_or_else(|| InvalidCustomMappingsFileException::new("A block entry has no name"))?;
        let flag = |key| object.get(key).map_or(Ok(false), as_bool);
        let included_in_creative_inventory = flag("included_in_creative_inventory")?;
        let creative_category = object.get("creative_category").map(as_string).transpose()?;
        let creative_category = creative_category.map(|category| {
            CreativeCategory::from_name(&category.to_lowercase()).ok_or_else(|| {
                InvalidCustomMappingsFileException::new(format!(
                    "Invalid creative category \"{category}\" for block \"{name}\""
                ))
            })
        });
        let creative_category = creative_category.transpose()?;
        let creative_group = object.get("creative_group").map(as_string).transpose()?;
        let only_override_states = flag("only_override_states")?;
        let block_data_builder = GeyserCustomBlockData::builder()
            .name(name.to_owned())
            .included_in_creative_inventory(included_in_creative_inventory)
            .creative_category(creative_category)
            .creative_group(creative_group);

        if BlockState::by_identifier(identifier).is_some() {
            let components = self.create_custom_block_components_mapping(element, identifier, name)?;
            let data = block_data_builder
                .components(components)
                .build()
                .map_err(InvalidCustomMappingsFileException::new)?;
            return Ok(CustomBlockMapping {
                states: HashMap::from([(identifier.to_owned(), data.default_block_state().clone())]),
                data,
                java_identifier: identifier.to_owned(),
                override_item: !only_override_states,
            });
        }

        let mut components_by_state = IndexMap::new();
        if let Some(JsonValue::Object(overrides)) = object.get("state_overrides") {
            for (state_suffix, override_value) in overrides {
                let state = format!("{identifier}[{state_suffix}]");
                if BlockState::by_identifier(&state).is_none() {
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
            let block = JavaBlock::by_identifier(identifier)
                .filter(|block| block.identifier() == identifier);
            for state in block.into_iter().flat_map(JavaBlock::states) {
                let state = state.to_string();
                if !components_by_state.contains_key(&state) {
                    let components =
                        self.create_custom_block_components_mapping(element, &state, name)?;
                    components_by_state.insert(state, components);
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
    ) -> Result<CustomBlockMapping> {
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
            states.insert(state, custom_state);
        }
        Ok(CustomBlockMapping { data, states, java_identifier: identifier.to_owned(), override_item })
    }

    fn create_custom_block_components_mapping(
        &self,
        element: &JsonValue,
        state_key: &str,
        name: &str,
    ) -> Result<GeyserCustomBlockComponents> {
        let invalid = |error: String| InvalidCustomMappingsFileException::new(error);
        let id = BlockState::by_identifier(state_key).map_or(-1, |state| state.java_id());
        let mut collision_boxes = Self::create_collision_boxes(id);
        let mut builder = GeyserCustomBlockComponents::builder()
            .selection_box(Self::create_selection_box(id))
            .map_err(invalid)?;
        let Some(node) = element.as_object() else {
            return Ok(builder.collision_boxes(collision_boxes).map_err(invalid)?.build());
        };
        if let Some(selection_box) = Self::read_box_component(node.get("selection_box"))? {
            builder = builder.selection_box(selection_box).map_err(invalid)?;
        }
        if let Some(custom) = Self::read_box_components(node.get("collision_box"))? {
            collision_boxes = custom;
        }
        if let Some(extended) = Self::read_box_component(node.get("extended_collision_box"))? {
            GeyserImpl::instance().logger().warning("Extended collision boxes are deprecated and will be removed in a future version. Please increase the height using collision boxes instead.");
            // It was the box above the block. Now it is one more box, which can't be higher than
            // half a block above it.
            let mut origin_y = extended.origin_y + 16.0;
            let mut size_y = extended.size_y;
            if origin_y >= 24.0 {
                origin_y = 16.0;
                size_y = 8.0;
            } else if origin_y + size_y > 24.0 {
                size_y = 24.0 - origin_y;
            }
            add_box(&mut collision_boxes, BoxComponent { origin_y, size_y, ..extended });
        }
        builder = builder.collision_boxes(collision_boxes).map_err(invalid)?;
        // The highest number by default, so that we can tell how long it takes ourselves
        let destructible = node.get("destructible_by_mining").map_or(Ok(f32::MAX), as_f32)?;
        builder = builder.destructible_by_mining(destructible).map_err(invalid)?;
        if let Some(geometry) = node.get("geometry") {
            builder = builder.geometry(Self::create_geometry_component(geometry)?);
        }
        let display_name = node.get("display_name").map_or_else(|| Ok(name.to_owned()), as_string)?;
        builder = builder.display_name(display_name);
        if let Some(value) = node.get("friction") {
            builder = builder.friction(as_f32(value)?).map_err(invalid)?;
        }
        if let Some(value) = node.get("light_emission") {
            builder = builder.light_emission(as_i32(value)?).map_err(invalid)?;
        }
        if let Some(value) = node.get("light_dampening") {
            builder = builder.light_dampening(as_i32(value)?).map_err(invalid)?;
        }
        builder = builder.place_air(node.get("place_air").map_or(Ok(true), as_bool)?);
        builder = builder.interactable(node.get("interactable").map_or(Ok(false), as_bool)?);
        if let Some(value) = node.get("transformation") {
            let transformation = Self::create_transformation_component(value)?;
            builder = builder.transformation(transformation).map_err(invalid)?;
        }
        if node.contains_key("unit_cube") {
            builder = builder.geometry(GeometryComponent::builder().identifier("minecraft:geometry.full_block".to_owned()).build());
        }
        if let Some(materials) = node.get("material_instances").and_then(JsonValue::as_object) {
            for (key, material) in materials {
                if let Some(material) = material.as_object() {
                    builder = builder.material_instance(key.clone(), Self::create_material_instance_component(material)?);
                }
            }
        }
        if let Some(conditions) = node
            .get("placement_filter")
            .and_then(JsonValue::as_object)
            .and_then(|filter| filter.get("conditions"))
            .and_then(JsonValue::as_array)
        {
            builder = builder.placement_filter(Self::create_placement_filter_component(conditions)?);
        }
        if let Some(tags) = node.get("tags").and_then(JsonValue::as_array) {
            builder = builder.tags(tags.iter().map(as_string).collect::<Result<_>>()?);
        }
        Ok(builder.build())
    }

    /// One box around the outline of the block. Blocks such as plants have one but no collision.
    fn create_selection_box(java_id: i32) -> BoxComponent {
        let shapes = BlockRegistries::shapes().get();
        let boxes = shapes.and_then(|shapes| shapes.get(usize::try_from(java_id).ok()?));
        let corners = boxes.into_iter().flat_map(|boxes| boxes.iter()).map(corners);
        corners
            .reduce(|(min, max), (other_min, other_max)| {
                let each = |f: fn(f32, f32) -> f32, a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|i| f(a[i], b[i]));
                (each(f32::min, min, other_min), each(f32::max, max, other_max))
            })
            .map_or(BoxComponent::EMPTY_BOX, |corners| bedrock_box(corners, 1.0))
    }

    /// Every box of the collision by itself, so that players can walk up custom stairs
    fn create_collision_boxes(java_id: i32) -> Vec<BoxComponent> {
        let mut boxes = Vec::new();
        if let Some(collision) = BlockUtils::get_collision(java_id) {
            for bounding_box in collision.bounding_boxes() {
                add_box(&mut boxes, bedrock_box(corners(bounding_box), 1.5));
            }
        }
        if boxes.is_empty() {
            boxes.push(BoxComponent::EMPTY_BOX);
        }
        boxes
    }

    fn read_box_component(element: Option<&JsonValue>) -> Result<Option<BoxComponent>> {
        let Some(object) = element.and_then(JsonValue::as_object) else { return Ok(None) };
        let (Some(origin), Some(size)) = (object.get("origin"), object.get("size")) else {
            return Ok(None);
        };
        let [origin_x, origin_y, origin_z] = as_three(origin, as_f32)?;
        let [size_x, size_y, size_z] = as_three(size, as_f32)?;
        Ok(Some(BoxComponent { origin_x, origin_y, origin_z, size_x, size_y, size_z }))
    }

    /// One box or a list of boxes, `None` if there isn't any
    fn read_box_components(element: Option<&JsonValue>) -> Result<Option<Vec<BoxComponent>>> {
        let elements = match element {
            Some(JsonValue::Array(elements)) => elements.as_slice(),
            Some(element) => std::slice::from_ref(element),
            None => &[],
        };
        let mut boxes = Vec::new();
        for element in elements {
            if let Some(read) = Self::read_box_component(Some(element))? {
                add_box(&mut boxes, read);
            }
        }
        Ok(Some(boxes).filter(|boxes| !boxes.is_empty()))
    }

    fn create_geometry_component(element: &JsonValue) -> Result<GeometryComponent> {
        let Some(object) = element.as_object() else {
            return Ok(GeometryComponent::builder().identifier(as_string(element)?).build());
        };
        // Java only fails later, and then none of the custom blocks are there
        let identifier = object.get("identifier").ok_or_else(|| not_a(element, "a geometry with an identifier"))?;
        let mut builder = GeometryComponent::builder().identifier(as_string(identifier)?);
        if let Some(visibility) = object.get("bone_visibility").and_then(JsonValue::as_object) {
            let values = visibility.iter().map(|(bone, value)| {
                let value = match value {
                    JsonValue::Bool(value) => if *value { "1" } else { "0" }.to_owned(),
                    molang => as_string(molang)?,
                };
                Ok((bone.clone(), value))
            });
            builder = builder.bone_visibility(Some(values.collect::<Result<_>>()?));
        }
        Ok(builder
            .culling(object.get("culling").map(as_string).transpose()?)
            .culling_layer(object.get("culling_layer").map(as_string).transpose()?)
            .build())
    }

    fn create_transformation_component(element: &JsonValue) -> Result<TransformationComponent> {
        let object = element.as_object().ok_or_else(|| not_a(element, "an object"))?;
        let numbers = |key, default| {
            object.get(key).map_or(Ok([default; 3]), |values| as_three(values, as_f32))
        };
        let [rx, ry, rz] =
            object.get("rotation").map_or(Ok([0; 3]), |values| as_three(values, as_i32))?;
        let [sx, sy, sz] = numbers("scale", 1.0)?;
        let [tx, ty, tz] = numbers("translation", 0.0)?;
        Ok(TransformationComponent::new(rx, ry, rz, sx, sy, sz, tx, ty, tz))
    }

    fn create_material_instance_component(object: &JsonMap<String, JsonValue>) -> Result<MaterialInstance> {
        let render_method = object.get("render_method").map_or_else(|| Ok("opaque".to_owned()), as_string)?;
        let flag = |key| object.get(key).map_or(Ok(false), as_bool);
        let ambient_occlusion = match object.get("ambient_occlusion") {
            None | Some(JsonValue::Bool(true)) => 1.0,
            // It was only on or off in older formats of Bedrock
            Some(JsonValue::Bool(false)) => 0.0,
            Some(exponent) => as_f32(exponent)?,
        };
        Ok(GeyserMaterialInstance::builder()
            .texture(object.get("texture").map(as_string).transpose()?)
            .render_method(Some(render_method))
            .face_dimming(object.get("face_dimming").map_or(Ok(true), as_bool)?)
            .ambient_occlusion_exponent(ambient_occlusion)
            .map_err(InvalidCustomMappingsFileException::new)?
            .tint_method(object.get("tint_method").map(as_string).transpose()?)
            .isotropic(flag("isotropic")?)
            .texture_variation(flag("texture_variation")?)
            .alpha_masked_tint(flag("alpha_masked_tint")?)
            .build())
    }

    fn create_placement_filter_component(values: &[JsonValue]) -> Result<Vec<PlacementConditions>> {
        let conditions = values.iter().filter_map(JsonValue::as_object).map(|condition| {
            let list = |key| condition.get(key).and_then(JsonValue::as_array).into_iter().flatten();
            let faces = list("allowed_faces")
                .map(|face| as_string(face)?.parse::<Face>().map_err(InvalidCustomMappingsFileException::new))
                .collect::<Result<HashSet<_>>>()?;
            let mut filters = IndexMap::new();
            for filter in list("block_filter") {
                if let Some(tags) = filter.get("tags") {
                    filters.insert(as_string(tags)?, BlockFilterType::Tag);
                } else if let Some(block) = filter.as_str() {
                    filters.insert(block.to_owned(), BlockFilterType::Block);
                }
            }
            Ok(PlacementConditions::new(faces, filters))
        });
        conditions.collect()
    }

    fn split_state_string(state: &str) -> Result<Vec<&str>> {
        let open = state.find('[').ok_or_else(|| InvalidCustomMappingsFileException::new(format!("Invalid Java block state: {state}")))?;
        let states = state.get(open + 1..state.len().saturating_sub(1))
            .ok_or_else(|| InvalidCustomMappingsFileException::new(format!("Invalid Java block state: {state}")))?;
        Ok(states.split(',').collect())
    }
}

/// Java collects the boxes in a set
fn add_box(boxes: &mut Vec<BoxComponent>, new: BoxComponent) {
    if !boxes.contains(&new) {
        boxes.push(new);
    }
}

type Corners = ([f32; 3], [f32; 3]);

fn corners(java: &BoundingBox) -> Corners {
    let middle = [java.middle_x(), java.middle_y(), java.middle_z()];
    let offset = [java.size_x(), java.size_y(), java.size_z()].map(|size| size * 0.5);
    ([0, 1, 2].map(|i| (middle[i] - offset[i]) as f32), [0, 1, 2].map(|i| (middle[i] + offset[i]) as f32))
}

/// Bedrock doesn't allow boxes outside of the block, only collisions can be a bit higher
fn bedrock_box((min, max): Corners, highest: f32) -> BoxComponent {
    let [min_x, min_y, min_z] = min.map(|it| it.clamp(0.0, 1.0));
    let (max_x, max_y, max_z) =
        (max[0].clamp(0.0, 1.0), max[1].clamp(0.0, highest), max[2].clamp(0.0, 1.0));
    BoxComponent {
        // For some odd reason X is mirrored on Bedrock
        origin_x: 16.0 * (1.0 - max_x) - 8.0,
        origin_y: 16.0 * min_y,
        origin_z: 16.0 * min_z - 8.0,
        size_x: 16.0 * (max_x - min_x),
        size_y: 16.0 * (max_y - min_y),
        size_z: 16.0 * (max_z - min_z),
    }
}

// The getters of Java's JSON library. They also read numbers and booleans in quotes, and numbers
// with decimals as an integer.

fn not_a(value: &JsonValue, expected: &str) -> InvalidCustomMappingsFileException {
    InvalidCustomMappingsFileException::new(format!("Expected {expected}, but got {value}"))
}

fn as_string(value: &JsonValue) -> Result<String> {
    match value {
        JsonValue::String(value) => Ok(value.clone()),
        JsonValue::Number(_) | JsonValue::Bool(_) => Ok(value.to_string()),
        _ => Err(not_a(value, "a text")),
    }
}

fn as_bool(value: &JsonValue) -> Result<bool> {
    match value {
        JsonValue::Bool(value) => Ok(*value),
        _ => Ok(as_string(value)?.eq_ignore_ascii_case("true")),
    }
}

fn as_f32(value: &JsonValue) -> Result<f32> {
    let number = match value {
        JsonValue::Number(value) => value.as_f64().map(|it| it as f32),
        JsonValue::String(value) => value.trim().parse().ok(),
        _ => None,
    };
    number.ok_or_else(|| not_a(value, "a number"))
}

fn as_i32(value: &JsonValue) -> Result<i32> {
    let number = match value {
        JsonValue::Number(value) => value.as_f64().map(|it| it as i32),
        JsonValue::String(value) => value.parse().ok(),
        _ => None,
    };
    number.ok_or_else(|| not_a(value, "a number"))
}

fn as_three<T>(value: &JsonValue, read: fn(&JsonValue) -> Result<T>) -> Result<[T; 3]> {
    match value.as_array().map(Vec::as_slice) {
        Some([x, y, z, ..]) => Ok([read(x)?, read(y)?, read(z)?]),
        _ => Err(not_a(value, "three numbers")),
    }
}

#[cfg(test)]
mod tests {
    use super::{BlockMappingsReaderV1, CustomBlockMapping};
    use crate::level::block::JavaBlock;
    use geyserite_api::block::custom::component::{BoxComponent, CustomBlockComponents};
    use crate::level::block::geyser_custom_block_data::CreativeCategory;
    use crate::registry::mappings::mappings_config_reader::MappingsConfigReader;
    use crate::registry::mappings::mappings_reader::read_all;
    use crate::registry::mappings::MappingsType;
    use serde_json::json;

    #[test]
    fn reads_a_single_state_block_and_its_creative_fields() {
        crate::registry::Registries::load();
        let mappings = json!({
            "stone": {
                "name": "stone",
                "included_in_creative_inventory": true,
                "creative_category": "construction",
                "creative_group": "itemGroup.name.test"
            }
        });
        let (mut received, _) = read_all(&BlockMappingsReaderV1, &mappings);
        assert_eq!(received.len(), 1);
        let (identifier, mapping) = received.pop().unwrap();
        assert_eq!(identifier, "minecraft:stone");
        assert!(mapping.data.included_in_creative_inventory());
        assert_eq!(mapping.data.creative_category(), Some(CreativeCategory::Construction));
        assert_eq!(mapping.data.creative_group(), Some("itemGroup.name.test"));
        assert!(mapping.states.contains_key("minecraft:stone"));
        assert!(mapping.override_item);
    }

    #[test]
    fn a_geometry_needs_an_identifier() {
        crate::registry::Registries::load();
        let read = |geometry| {
            let block = json!({ "name": "stone", "geometry": geometry });
            BlockMappingsReaderV1.read_block_mapping_entry("minecraft:stone", &block).is_ok()
        };
        assert!(read(json!("geometry.test")));
        assert!(read(json!({ "identifier": "geometry.test", "culling": "test:rules" })));
        assert!(!read(json!({ "culling": "test:rules" })));
    }

    #[test]
    fn all_creative_categories_are_known() {
        crate::registry::Registries::load();
        let read = |category: &str| {
            let block = json!({ "name": "stone", "creative_category": category });
            let mapping = BlockMappingsReaderV1.read_block_mapping_entry("minecraft:stone", &block);
            mapping.ok().map(|mapping| mapping.data.creative_category())
        };
        for category in CreativeCategory::VALUES {
            assert_eq!(read(category.internal_name()), Some(Some(category)));
        }
        assert_eq!(read("ITEM_COMMAND_ONLY"), Some(Some(CreativeCategory::ItemCommandOnly)));
        assert_eq!(read("weapons"), None);
    }

    #[test]
    fn reads_collision_box_arrays_and_deprecated_extended_collision() {
        crate::registry::Registries::load();
        let components = BlockMappingsReaderV1
            .create_custom_block_components_mapping(
                &json!({
                    "collision_box":[
                        {"origin":[-8, 0, -8], "size":[8, 16, 16]},
                        {"origin":[0, 0, -8], "size":[8, 16, 16]}
                    ],
                    "extended_collision_box":{"origin":[-8, 0, -8], "size":[16, 8, 16]}
                }),
                "minecraft:stone",
                "stone",
            )
            .unwrap();
        assert_eq!(components.collision_boxes().len(), 3);
        assert_eq!(components.collision_boxes()[2].origin_y, 16.0);
    }

    #[test]
    fn looks_and_interactions_are_read() {
        let components = |components: serde_json::Value| {
            BlockMappingsReaderV1.create_custom_block_components_mapping(&components, "minecraft:stone", "test")
        };
        let read = components(json!({
            "interactable": true,
            "geometry": { "identifier": "geometry.test", "culling": "test:rules", "culling_layer": "test:layer" },
            "material_instances": {
                "*": {},
                "up": {
                    "texture": "top", "render_method": "blend", "tint_method": "grass",
                    "face_dimming": false, "ambient_occlusion": 2.5, "isotropic": true,
                    "texture_variation": true, "alpha_masked_tint": true
                },
                "down": { "ambient_occlusion": false }
            }
        }))
        .unwrap();
        assert!(read.interactable());
        let geometry = read.geometry().unwrap();
        assert_eq!((geometry.culling(), geometry.culling_layer()), (Some("test:rules"), Some("test:layer")));

        let up = &read.material_instances()["up"];
        assert_eq!((up.render_method(), up.tint_method()), (Some("blend"), Some("grass")));
        assert!(!up.face_dimming() && up.isotropic() && up.texture_variation() && up.alpha_masked_tint());
        let any = &read.material_instances()["*"];
        assert_eq!((any.render_method(), any.tint_method()), (Some("opaque"), None));
        assert!(any.face_dimming() && !any.isotropic() && !any.texture_variation() && !any.alpha_masked_tint());
        let occlusion = ["*", "up", "down"].map(|face| read.material_instances()[face].ambient_occlusion_exponent());
        assert_eq!(occlusion, [1.0, 2.5, 0.0]);

        assert!(!components(json!({})).unwrap().interactable());
        let material = json!({ "material_instances": { "*": { "ambient_occlusion": 11 } } });
        assert!(components(material).is_err());
    }

    fn read(mappings: serde_json::Value) -> Vec<CustomBlockMapping> {
        crate::registry::Registries::load();
        let (received, _) = read_all(&BlockMappingsReaderV1, &mappings);
        received.into_iter().map(|(_, mapping)| mapping).collect()
    }

    /// The boxes of a Java state that a mapping doesn't say anything about
    fn default_boxes(state: &str) -> (BoxComponent, Vec<BoxComponent>) {
        crate::registry::Registries::load();
        let components = BlockMappingsReaderV1
            .create_custom_block_components_mapping(&json!({}), state, "test")
            .unwrap();
        (*components.selection_box().unwrap(), components.collision_boxes().to_vec())
    }

    #[test]
    fn custom_blocks_have_the_shape_of_the_java_block() {
        let (outline, collision) = default_boxes(
            "minecraft:oak_stairs[facing=north,half=bottom,shape=straight,waterlogged=false]",
        );
        assert_eq!(outline, BoxComponent::FULL_BOX);
        assert_eq!(collision.len(), 2, "you can walk up: {collision:?}");
        assert!(collision.contains(&BoxComponent::new(-8.0, 0.0, -8.0, 16.0, 8.0, 16.0)));

        let (outline, collision) = default_boxes(
            "minecraft:oak_fence[east=false,north=false,south=false,waterlogged=false,west=false]",
        );
        assert_eq!(collision, [BoxComponent::new(-2.0, 0.0, -2.0, 4.0, 24.0, 4.0)]);
        assert_eq!(outline, BoxComponent::new(-2.0, 0.0, -2.0, 4.0, 16.0, 4.0));

        // Players walk through flowers, but still have to be able to click them
        let (outline, collision) = default_boxes("minecraft:poppy");
        assert_eq!(collision, [BoxComponent::EMPTY_BOX]);
        assert!(outline.size_y > 8.0, "{outline:?}");
    }

    #[test]
    fn bedrock_accepts_the_shape_of_every_java_block() {
        crate::registry::Registries::load();
        for state in JavaBlock::all().iter().flat_map(JavaBlock::states).map(|it| it.to_string()) {
            BlockMappingsReaderV1
                .create_custom_block_components_mapping(&json!({}), &state, "test")
                .unwrap_or_else(|error| panic!("{state}: {error}"));
        }
    }

    #[test]
    fn numbers_can_have_decimals_or_quotes() {
        let mapping = read(json!({"stone": {
            "name": "stone",
            "light_emission": 7.0,
            "light_dampening": "3",
            "friction": "0.5",
            "transformation": {"rotation": [90.0, 0, -90], "scale": [1, 2, 0.5]}
        }}))
        .remove(0);
        let components = mapping.data.components().unwrap();
        assert_eq!((components.light_emission(), components.light_dampening()), (Some(7), Some(3)));
        assert_eq!(components.friction(), Some(0.5));
        let transformation = components.transformation().unwrap();
        assert_eq!((transformation.rx, transformation.ry, transformation.rz), (90, 0, -90));
        assert_eq!((transformation.sx, transformation.sy, transformation.sz), (1.0, 2.0, 0.5));
    }

    #[test]
    fn a_block_with_a_mistake_is_refused_but_not_the_others() {
        let mistakes = [
            json!({"collision_box": {"origin": [-8, 0, -8], "size": [17, 16, 16]}}),
            json!({"selection_box": {"origin": [-8, 0, -8], "size": [16, 24, 16]}}),
            json!({"selection_box": {"origin": [-8, 0], "size": [16, 16, 16]}}),
            json!({"transformation": {"rotation": [45, 0, 0]}}),
            json!({"light_emission": 16}),
            json!({"friction": 1.5}),
            json!({"friction": "slippery"}),
            json!({"placement_filter": {"conditions": [{"allowed_faces": ["side"]}]}}),
            json!({"geometry": null}),
        ];
        for mistake in mistakes {
            let mut stone = mistake.clone();
            stone["name"] = json!("stone");
            let read = read(json!({"stone": stone, "dirt": {"name": "dirt"}}));
            let names: Vec<_> = read.iter().map(|it| it.data.identifier().to_string()).collect();
            assert_eq!(names, ["geyser_custom:dirt"], "{mistake}");
        }
    }

    #[test]
    fn temporary_custom_mapping_file_produces_a_block_override() {
        crate::registry::Registries::load();
        let directory = std::env::temp_dir().join(format!(
            "geyserite-custom-block-mapping-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(
            directory.join("mapping.json"),
            r#"{"format_version":1,"blocks":{"stone":{"name":"from_temp_mapping","collision_box":[{"origin":[-8,0,-8],"size":[16,8,16]},{"origin":[-4,8,-4],"size":[8,8,8]}]}}}"#,
        )
        .unwrap();
        let mut mappings = Vec::new();
        MappingsConfigReader::load_custom_mappings_from_directory(
            &MappingsType::blocks(),
            &directory,
            &mut |identifier, mapping| {
                mappings.push((identifier, mapping));
                Ok(())
            },
        );
        std::fs::remove_dir_all(&directory).unwrap();

        assert_eq!(mappings.len(), 1);
        assert_eq!(mappings[0].0, "minecraft:stone");
        assert_eq!(mappings[0].1.data.identifier(), "geyser_custom:from_temp_mapping");
        assert_eq!(mappings[0].1.data.components().unwrap().collision_boxes().len(), 2);
    }
}
