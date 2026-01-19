//! Mappings reader version 1
//!
//! Ported from: org/geysermc/geyser/registry/mappings/versions/MappingsReader_v1.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/versions/MappingsReader_v1.java

use crate::item::exception::InvalidCustomMappingsFileException;
use crate::level::block::{GeyserCustomBlockComponents, GeyserMaterialInstance};
use crate::registry::block::BlockRegistries;
use crate::registry::mappings::util::{CustomBlockComponentsMapping, CustomBlockMapping};
use crate::registry::mappings::versions::MappingsReader;
use crate::util::block_utils::BlockUtils;
use crate::util::math::MathUtils;
use crate::util::MinecraftKey;
use crate::GeyserImpl;
use geyserite_api::block::custom::component::{
    BoxComponent, GeometryComponent, MaterialInstance, PlacementConditions,
    PlacementConditionsFace as Face, PlacementConditionsBlockFilterType as BlockFilterType,
    TransformationComponent,
};
use geyserite_api::item::custom::{CustomItemData, CustomItemOptions};
use indexmap::IndexMap as LinkedHashMap;
use serde_json::{Map as JsonMap, Value as JsonValue};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Mappings reader for format version 1
pub struct MappingsReaderV1;

impl MappingsReaderV1 {
    pub fn new() -> Self {
        Self
    }

    /// Read item mappings from JSON (version 1 format)
    pub fn read_item_mappings_v1<F>(
        &self,
        file: &Path,
        mappings_root: &JsonMap<String, JsonValue>,
        consumer: &mut F,
    ) where
        F: FnMut(String, Box<dyn CustomItemData>),
    {
        if let Some(JsonValue::Object(items_node)) = mappings_root.get("items") {
            for (key, value) in items_node {
                if let JsonValue::Array(array) = value {
                    for data in array {
                        if let JsonValue::Object(obj) = data {
                            match self.read_item_mapping_entry(obj) {
                                Ok(custom_item_data) => {
                                    consumer(key.clone(), custom_item_data);
                                }
                                Err(e) => {
                                    GeyserImpl::instance().logger().error(&format!(
                                        "Error in registering items for custom mapping file: {:?}: {}",
                                        file, e
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Read block mappings from JSON (version 1 format)
    pub fn read_block_mappings_v1<F>(
        &self,
        file: &Path,
        mappings_root: &JsonMap<String, JsonValue>,
        consumer: &mut F,
    ) where
        F: FnMut(String, CustomBlockMapping),
    {
        if let Some(JsonValue::Object(blocks_node)) = mappings_root.get("blocks") {
            for (key, value) in blocks_node {
                if let JsonValue::Object(json_object) = value {
                    let identifier = MinecraftKey::parse(key).as_string();
                    match self.read_block_mapping_entry(&identifier, json_object) {
                        Ok(custom_block_mapping) => {
                            consumer(identifier, custom_block_mapping);
                        }
                        Err(e) => {
                            GeyserImpl::instance().logger().error(&format!(
                                "Error in registering blocks for custom mapping file: {:?}",
                                file
                            ));
                            GeyserImpl::instance().logger().error(&format!("due to entry: {}: {}", key, e));
                        }
                    }
                }
            }
        }
    }

    /// Read custom item options from JSON node
    fn read_item_custom_item_options(&self, node: &JsonMap<String, JsonValue>) -> Box<dyn CustomItemOptions> {
        let mut builder = crate::item::GeyserCustomItemOptions::builder();

        if let Some(JsonValue::Number(n)) = node.get("custom_model_data") {
            if let Some(i) = n.as_i64() {
                builder.custom_model_data(i as i32);
            }
        }

        if let Some(JsonValue::Number(n)) = node.get("damage_predicate") {
            if let Some(i) = n.as_i64() {
                builder.damage_predicate(i as i32);
            }
        }

        if let Some(JsonValue::Bool(b)) = node.get("unbreakable") {
            builder.unbreakable(*b);
        }

        if let Some(JsonValue::Bool(b)) = node.get("default") {
            builder.default_item(*b);
        }

        Box::new(builder.build())
    }

    /// Read a single item mapping entry
    fn read_item_mapping_entry(
        &self,
        node: &JsonMap<String, JsonValue>,
    ) -> Result<Box<dyn CustomItemData>, InvalidCustomMappingsFileException> {
        let name = node
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| InvalidCustomMappingsFileException::new("An item entry has no name"))?;

        if name.is_empty() {
            return Err(InvalidCustomMappingsFileException::new("An item entry has no name"));
        }

        let mut builder = crate::item::GeyserCustomItemData::builder();
        builder.name(name.to_string());
        builder.custom_item_options(self.read_item_custom_item_options(node));

        if let Some(JsonValue::String(s)) = node.get("display_name") {
            builder.display_name(s.clone());
        }

        if let Some(JsonValue::String(s)) = node.get("icon") {
            builder.icon(s.clone());
        }

        if let Some(JsonValue::Number(n)) = node.get("creative_category") {
            if let Some(i) = n.as_i64() {
                builder.creative_category(i as i32);
            }
        }

        if let Some(JsonValue::String(s)) = node.get("creative_group") {
            builder.creative_group(Some(s.clone()));
        }

        if let Some(JsonValue::Bool(b)) = node.get("allow_offhand") {
            builder.allow_offhand(*b);
        }

        if let Some(JsonValue::Bool(b)) = node.get("display_handheld") {
            builder.display_handheld(*b);
        }

        if let Some(JsonValue::Number(n)) = node.get("texture_size") {
            if let Some(i) = n.as_i64() {
                builder.texture_size(i as i32);
            }
        }

        if let Some(JsonValue::Object(render_offsets_node)) = node.get("render_offsets") {
            builder.render_offsets(Some(Self::parse_render_offsets(render_offsets_node)));
        }

        if let Some(JsonValue::Array(tags)) = node.get("tags") {
            let tags_set: HashSet<String> = tags
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            builder.tags(Some(tags_set));
        }

        let item_data = builder.build().map_err(|e| InvalidCustomMappingsFileException::new(e))?;
        Ok(Box::new(item_data))
    }

    /// Read a block mapping entry
    ///
    /// Parses a block mapping entry from JSON and creates a CustomBlockMapping.
    fn read_block_mapping_entry(
        &self,
        identifier: &str,
        node: &JsonMap<String, JsonValue>,
    ) -> Result<CustomBlockMapping, InvalidCustomMappingsFileException> {
        let name = node
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| InvalidCustomMappingsFileException::new("A block entry has no name"))?;

        if name.is_empty() {
            return Err(InvalidCustomMappingsFileException::new("A block entry has no name"));
        }

        // Build the custom block data using GeyserCustomBlockDataBuilder
        let mut custom_block_data_builder = crate::level::block::GeyserCustomBlockData::builder()
            .name(name.to_string());

        // Check if only_override_states is set
        let only_override_states = node
            .get("only_override_states")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        // Build a map of state -> components
        let mut components_map = LinkedHashMap::new();

        // Get state_overrides if present
        if let Some(JsonValue::Object(state_overrides)) = node.get("state_overrides") {
            for (state_key, state_value) in state_overrides {
                let state_string = format!("{}[{}]", identifier, state_key);
                if let Some(JsonValue::Object(_)) = Some(state_value) {
                    let mapping = self.create_custom_block_components_mapping(
                        Some(state_value),
                        &state_string,
                        name,
                    );
                    components_map.insert(state_string, mapping);
                }
            }
        }

        // If only_override_states is false, add components for any remaining Java block states
        if !only_override_states {
            if let Some(registry) = BlockRegistries::java_block_state_identifier_to_id().get() {
                let prefix = format!("{}[", identifier);
                for state_key in registry.keys() {
                    if state_key.starts_with(&prefix) && !components_map.contains_key(state_key) {
                        let mapping = self.create_custom_block_components_mapping(
                            None,
                            state_key,
                            name,
                        );
                        components_map.insert(state_key.clone(), mapping);
                    }
                }
            }
        }

        if components_map.is_empty() {
            return Err(InvalidCustomMappingsFileException::new(&format!(
                "Unknown Java block: {}",
                identifier
            )));
        }

        // Get first state and use its components as the default
        if let Some(first_state) = components_map.keys().next().cloned() {
            let first_components_mapping = self.create_custom_block_components_mapping(
                node.get("components"),
                &first_state,
                name,
            );
            custom_block_data_builder = custom_block_data_builder
                .components(first_components_mapping.components);
        }

        self.create_custom_block_mapping(
            custom_block_data_builder,
            components_map,
            identifier,
            !only_override_states,
        )
    }

    /// Create custom block mapping with permutations
    ///
    /// Creates permutations for each block state and builds the final CustomBlockMapping.
    fn create_custom_block_mapping(
        &self,
        mut custom_block_data_builder: crate::level::block::GeyserCustomBlockDataBuilder,
        components_map: LinkedHashMap<String, CustomBlockComponentsMapping>,
        identifier: &str,
        override_item: bool,
    ) -> Result<CustomBlockMapping, InvalidCustomMappingsFileException> {
        use geyserite_api::block::custom::component::CustomBlockComponents; // for clone_box
        use geyserite_api::block::custom::CustomBlockPermutation;
        use indexmap::IndexSet as LinkedHashSet;
        use std::collections::HashMap;

        // Map of property name -> set of values for that property
        let mut values_map: HashMap<String, LinkedHashSet<String>> = HashMap::new();

        let mut permutations = Vec::new();
        // Store (properties, extended_collision_box) for each state
        let mut block_state_builders: HashMap<String, (HashMap<String, String>, Option<BoxComponent>)> = HashMap::new();

        // For each Java block state, extract property values, create permutation and state builder
        for (state, components_mapping) in &components_map {
            let pairs = self.split_state_string(state);

            let mut conditions = Vec::new();
            let mut properties = HashMap::new();

            for pair in &pairs {
                if let Some((property, value)) = pair.split_once('=') {
                    // Add value to the property's value set
                    values_map
                        .entry(property.to_string())
                        .or_default()
                        .insert(value.to_string());

                    // Create Molang condition
                    conditions.push(format!("q.block_property('{}') == '{}'", property, value));

                    // Store the property for the state builder
                    properties.insert(property.to_string(), value.to_string());
                }
            }

            // Create permutation with components and condition
            let condition = conditions.join(" && ");
            permutations.push(CustomBlockPermutation::new(
                components_mapping.components.clone_box(),
                condition,
            ));

            // Store builder data for this state
            block_state_builders.insert(
                state.clone(),
                (properties, components_mapping.extended_collision_box.clone()),
            );
        }

        // Add string properties to the block data builder
        for (property_name, values) in &values_map {
            let values_vec: Vec<String> = values.iter().cloned().collect();
            custom_block_data_builder = custom_block_data_builder
                .string_property(property_name.clone(), values_vec);
        }

        // Build the custom block data with permutations
        custom_block_data_builder = custom_block_data_builder.permutations(permutations);

        let custom_block_data = custom_block_data_builder
            .build()
            .map_err(|e| InvalidCustomMappingsFileException::new(&e))?;

        // Build CustomBlockStates for each Java block state
        let mut states = HashMap::new();
        for (state_key, (properties, extended_collision_box)) in block_state_builders {
            // Build the custom block state using the builder
            let mut state_builder = custom_block_data.block_state_builder();
            for (property_name, value) in properties {
                state_builder = state_builder.string_property(property_name, value);
            }

            match state_builder.build() {
                Ok(custom_block_state) => {
                    states.insert(
                        state_key,
                        crate::registry::mappings::CustomBlockStateMapping::new(
                            custom_block_state,
                            extended_collision_box,
                        ),
                    );
                }
                Err(e) => {
                    // Log error but continue - some states may have missing properties
                    GeyserImpl::instance().logger().warning(&format!(
                        "Failed to build custom block state: {}",
                        e
                    ));
                }
            }
        }

        Ok(CustomBlockMapping::new(
            custom_block_data,
            states,
            identifier,
            override_item,
        ))
    }

    /// Create custom block components mapping
    ///
    /// Creates a mapping of custom block components from JSON configuration.
    fn create_custom_block_components_mapping(
        &self,
        element: Option<&JsonValue>,
        state_key: &str,
        name: &str,
    ) -> CustomBlockComponentsMapping {
        let id = BlockRegistries::java_block_state_identifier_to_id()
            .get()
            .and_then(|m| m.get(state_key).copied())
            .unwrap_or(-1);

        let box_component = self.create_box_component_from_id(id);
        let extended_box_component = self.create_extended_box_component(id);

        let mut builder = GeyserCustomBlockComponents::builder()
            .collision_box_unchecked(box_component.clone())
            .selection_box_unchecked(box_component);

        let node = match element {
            Some(JsonValue::Object(obj)) => obj,
            _ => return CustomBlockComponentsMapping::new(builder.build(), extended_box_component),
        };

        if let Some(selection_box) = node.get("selection_box") {
            if let Some(box_comp) = self.create_box_component_from_json(selection_box) {
                builder = builder.selection_box_unchecked(box_comp);
            }
        }

        if let Some(collision_box) = node.get("collision_box") {
            if let Some(box_comp) = self.create_box_component_from_json(collision_box) {
                builder = builder.collision_box_unchecked(box_comp);
            }
        }

        let mut extended_collision_box = extended_box_component;
        if let Some(extended_box) = node.get("extended_collision_box") {
            if let Some(box_comp) = self.create_box_component_from_json(extended_box) {
                extended_collision_box = Some(box_comp);
            }
        }

        let destructible_by_mining = node
            .get("destructible_by_mining")
            .and_then(|v| v.as_f64())
            .unwrap_or(f64::MAX) as f32;
        builder = builder.destructible_by_mining_unchecked(destructible_by_mining);

        if let Some(geometry) = node.get("geometry") {
            if let Some(s) = geometry.as_str() {
                builder = builder.geometry(
                    GeometryComponent::builder()
                        .identifier(s.to_string())
                        .build(),
                );
            } else if let Some(geom_obj) = geometry.as_object() {
                let mut geom_builder = GeometryComponent::builder();
                if let Some(id_val) = geom_obj.get("identifier").and_then(|v| v.as_str()) {
                    geom_builder = geom_builder.identifier(id_val.to_string());
                }
                if let Some(bone_vis) = geom_obj.get("bone_visibility").and_then(|v| v.as_object()) {
                    let mut bone_visibility_map = HashMap::new();
                    for (key, value) in bone_vis {
                        let val = if let Some(b) = value.as_bool() {
                            if b { "1" } else { "0" }.to_string()
                        } else if let Some(s) = value.as_str() {
                            s.to_string()
                        } else {
                            continue;
                        };
                        bone_visibility_map.insert(key.clone(), val);
                    }
                    geom_builder = geom_builder.bone_visibility(Some(bone_visibility_map));
                }
                builder = builder.geometry(geom_builder.build());
            }
        }

        let display_name = node
            .get("display_name")
            .and_then(|v| v.as_str())
            .unwrap_or(name)
            .to_string();
        builder = builder.display_name(display_name);

        if let Some(n) = node.get("friction").and_then(|v| v.as_f64()) {
            builder = builder.friction_unchecked(n as f32);
        }

        if let Some(i) = node.get("light_emission").and_then(|v| v.as_i64()) {
            builder = builder.light_emission_unchecked(i as i32);
        }

        if let Some(i) = node.get("light_dampening").and_then(|v| v.as_i64()) {
            builder = builder.light_dampening_unchecked(i as i32);
        }

        let place_air = node.get("place_air").and_then(|v| v.as_bool()).unwrap_or(true);
        builder = builder.place_air(place_air);

        if let Some(transformation) = node.get("transformation").and_then(|v| v.as_object()) {
            let mut rotation_x = 0;
            let mut rotation_y = 0;
            let mut rotation_z = 0;
            let mut scale_x = 1.0f32;
            let mut scale_y = 1.0f32;
            let mut scale_z = 1.0f32;
            let mut transform_x = 0.0f32;
            let mut transform_y = 0.0f32;
            let mut transform_z = 0.0f32;

            if let Some(rotation) = transformation.get("rotation").and_then(|v| v.as_array()) {
                if rotation.len() >= 3 {
                    rotation_x = rotation[0].as_i64().unwrap_or(0) as i32;
                    rotation_y = rotation[1].as_i64().unwrap_or(0) as i32;
                    rotation_z = rotation[2].as_i64().unwrap_or(0) as i32;
                }
            }
            if let Some(scale) = transformation.get("scale").and_then(|v| v.as_array()) {
                if scale.len() >= 3 {
                    scale_x = scale[0].as_f64().unwrap_or(1.0) as f32;
                    scale_y = scale[1].as_f64().unwrap_or(1.0) as f32;
                    scale_z = scale[2].as_f64().unwrap_or(1.0) as f32;
                }
            }
            if let Some(translation) = transformation.get("translation").and_then(|v| v.as_array()) {
                if translation.len() >= 3 {
                    transform_x = translation[0].as_f64().unwrap_or(0.0) as f32;
                    transform_y = translation[1].as_f64().unwrap_or(0.0) as f32;
                    transform_z = translation[2].as_f64().unwrap_or(0.0) as f32;
                }
            }
            builder = builder.transformation_unchecked(TransformationComponent::new(
                rotation_x, rotation_y, rotation_z, scale_x, scale_y, scale_z,
                transform_x, transform_y, transform_z,
            ));
        }

        if node.contains_key("unit_cube") {
            builder = builder.geometry(
                GeometryComponent::builder()
                    .identifier("minecraft:geometry.full_block".to_string())
                    .build(),
            );
        }

        if let Some(material_instances) = node.get("material_instances").and_then(|v| v.as_object()) {
            for (key, value) in material_instances {
                if let Some(value_obj) = value.as_object() {
                    let material_instance = self.create_material_instance_component(value_obj);
                    builder = builder.material_instance(key.clone(), material_instance);
                }
            }
        }

        if let Some(placement_filter) = node.get("placement_filter").and_then(|v| v.as_object()) {
            if let Some(conditions) = placement_filter.get("conditions").and_then(|v| v.as_array()) {
                let filter = self.create_placement_filter_component(conditions);
                builder = builder.placement_filter(filter);
            }
        }

        if let Some(tags) = node.get("tags").and_then(|v| v.as_array()) {
            let tags_set: HashSet<String> = tags
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            builder = builder.tags(tags_set);
        }

        CustomBlockComponentsMapping::new(builder.build(), extended_collision_box)
    }

    /// Create box component from Java block ID
    ///
    /// Creates a BoxComponent based on a Java block's collision
    fn create_box_component_from_id(&self, java_id: i32) -> BoxComponent {
        self.create_box_component_with_translation(java_id, 0.0)
    }

    /// Create box component with height translation
    ///
    /// Creates a BoxComponent based on a Java block's collision with height translation
    fn create_box_component_with_translation(&self, java_id: i32, height_translation: f32) -> BoxComponent {
        // Some blocks (e.g. plants) have no collision box
        let block_collision = match BlockUtils::get_collision(java_id) {
            Some(collision) => collision,
            None => return BoxComponent::empty_box(),
        };

        if block_collision.bounding_boxes().is_empty() {
            return BoxComponent::empty_box();
        }

        let mut min_x = 5.0f32;
        let mut min_y = 5.0f32;
        let mut min_z = 5.0f32;
        let mut max_x = -5.0f32;
        let mut max_y = -5.0f32;
        let mut max_z = -5.0f32;

        for bounding_box in block_collision.bounding_boxes() {
            let offset_x = bounding_box.size_x() * 0.5;
            let offset_y = bounding_box.size_y() * 0.5;
            let offset_z = bounding_box.size_z() * 0.5;

            min_x = min_x.min((bounding_box.middle_x() - offset_x) as f32);
            min_y = min_y.min((bounding_box.middle_y() - offset_y) as f32);
            min_z = min_z.min((bounding_box.middle_z() - offset_z) as f32);

            max_x = max_x.max((bounding_box.middle_x() + offset_x) as f32);
            max_y = max_y.max((bounding_box.middle_y() + offset_y) as f32);
            max_z = max_z.max((bounding_box.middle_z() + offset_z) as f32);
        }

        min_x = MathUtils::clamp_f32(min_x, 0.0, 1.0);
        min_y = MathUtils::clamp_f32(min_y + height_translation, 0.0, 1.0);
        min_z = MathUtils::clamp_f32(min_z, 0.0, 1.0);
        max_x = MathUtils::clamp_f32(max_x, 0.0, 1.0);
        max_y = MathUtils::clamp_f32(max_y + height_translation, 0.0, 1.0);
        max_z = MathUtils::clamp_f32(max_z, 0.0, 1.0);

        BoxComponent::new(
            16.0 * (1.0 - max_x) - 8.0, // For some odd reason X is mirrored on Bedrock
            16.0 * min_y,
            16.0 * min_z - 8.0,
            16.0 * (max_x - min_x),
            16.0 * (max_y - min_y),
            16.0 * (max_z - min_z),
        )
    }

    /// Create extended box component
    ///
    /// Creates the BoxComponent for an extended collision box based on a Java block's collision.
    /// Returns None if the block's collision box would not exceed 16 y units.
    fn create_extended_box_component(&self, java_id: i32) -> Option<BoxComponent> {
        let block_collision = BlockUtils::get_collision(java_id)?;

        for bounding_box in block_collision.bounding_boxes() {
            let max_y = 0.5 * bounding_box.size_y() + bounding_box.middle_y();
            if max_y > 1.0 {
                return Some(self.create_box_component_with_translation(java_id, -1.0));
            }
        }

        None
    }

    /// Create box component from JSON
    fn create_box_component_from_json(&self, element: &JsonValue) -> Option<BoxComponent> {
        if let JsonValue::Object(node) = element {
            if let (Some(JsonValue::Array(origin)), Some(JsonValue::Array(size))) =
                (node.get("origin"), node.get("size"))
            {
                if origin.len() >= 3 && size.len() >= 3 {
                    let origin_x = origin[0].as_f64()? as f32;
                    let origin_y = origin[1].as_f64()? as f32;
                    let origin_z = origin[2].as_f64()? as f32;
                    let size_x = size[0].as_f64()? as f32;
                    let size_y = size[1].as_f64()? as f32;
                    let size_z = size[2].as_f64()? as f32;
                    return Some(BoxComponent::new(
                        origin_x, origin_y, origin_z, size_x, size_y, size_z,
                    ));
                }
            }
        }
        None
    }

    /// Create material instance from JSON
    fn create_material_instance_component(&self, node: &JsonMap<String, JsonValue>) -> MaterialInstance {
        let texture = node.get("texture").and_then(|v| v.as_str()).map(|s| s.to_string());

        let render_method = node
            .get("render_method")
            .and_then(|v| v.as_str())
            .unwrap_or("opaque")
            .to_string();

        let face_dimming = node
            .get("face_dimming")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let ambient_occlusion = node
            .get("ambient_occlusion")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        GeyserMaterialInstance::builder()
            .texture(texture)
            .render_method(Some(render_method))
            .face_dimming(face_dimming)
            .ambient_occlusion(ambient_occlusion)
            .build()
    }

    /// Create placement filter from JSON
    fn create_placement_filter_component(&self, node: &Vec<JsonValue>) -> Vec<PlacementConditions> {
        let mut conditions = Vec::new();

        for json in node {
            if let JsonValue::Object(condition) = json {
                let mut faces = HashSet::new();
                if let Some(JsonValue::Array(allowed_faces)) = condition.get("allowed_faces") {
                    for face in allowed_faces {
                        if let Some(s) = face.as_str() {
                            if let Ok(f) = s.to_uppercase().parse::<Face>() {
                                faces.insert(f);
                            }
                        }
                    }
                }

                let mut block_filters = LinkedHashMap::new();
                if let Some(JsonValue::Array(block_filter)) = condition.get("block_filter") {
                    for filter in block_filter {
                        if let JsonValue::Object(obj) = filter {
                            if let Some(JsonValue::String(tags)) = obj.get("tags") {
                                block_filters.insert(tags.clone(), BlockFilterType::Tag);
                            }
                        } else if let Some(s) = filter.as_str() {
                            block_filters.insert(s.to_string(), BlockFilterType::Block);
                        }
                    }
                }

                conditions.push(PlacementConditions::new(faces, block_filters));
            }
        }

        conditions
    }

    /// Split state string into property=value pairs
    fn split_state_string(&self, state: &str) -> Vec<String> {
        if let Some(open_bracket) = state.find('[') {
            let states = &state[open_bracket + 1..state.len() - 1];
            return states.split(',').map(|s| s.to_string()).collect();
        }
        Vec::new()
    }

    /// Convert JSON object to HashMap
    fn from_json_object(obj: &JsonMap<String, JsonValue>) -> HashMap<String, serde_json::Value> {
        obj.iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    /// Parse render offsets from JSON
    fn parse_render_offsets(obj: &JsonMap<String, JsonValue>) -> geyserite_api::item::custom::CustomRenderOffsets {
        use geyserite_api::item::custom::CustomRenderOffsets;

        let main_hand = obj.get("main_hand")
            .and_then(|v| v.as_object())
            .map(Self::parse_hand);

        let offhand = obj.get("offhand")
            .and_then(|v| v.as_object())
            .map(Self::parse_hand);

        CustomRenderOffsets::new(main_hand, offhand)
    }

    /// Parse hand offset data
    fn parse_hand(obj: &JsonMap<String, JsonValue>) -> geyserite_api::item::custom::Hand {
        use geyserite_api::item::custom::Hand;

        let first_person = obj.get("first_person")
            .and_then(|v| v.as_object())
            .map(Self::parse_offset);

        let third_person = obj.get("third_person")
            .and_then(|v| v.as_object())
            .map(Self::parse_offset);

        Hand::new(first_person, third_person)
    }

    /// Parse offset (position, rotation, scale)
    fn parse_offset(obj: &JsonMap<String, JsonValue>) -> geyserite_api::item::custom::Offset {
        use geyserite_api::item::custom::Offset;

        let position = obj.get("position")
            .and_then(|v| v.as_array())
            .and_then(Self::parse_xyz);

        let rotation = obj.get("rotation")
            .and_then(|v| v.as_array())
            .and_then(Self::parse_xyz);

        let scale = obj.get("scale")
            .and_then(|v| v.as_array())
            .and_then(Self::parse_xyz);

        Offset::new(position, rotation, scale)
    }

    /// Parse XYZ array into OffsetXYZ
    fn parse_xyz(arr: &Vec<JsonValue>) -> Option<geyserite_api::item::custom::OffsetXYZ> {
        use geyserite_api::item::custom::OffsetXYZ;

        if arr.len() >= 3 {
            let x = arr[0].as_f64()? as f32;
            let y = arr[1].as_f64()? as f32;
            let z = arr[2].as_f64()? as f32;
            Some(OffsetXYZ::new(x, y, z))
        } else {
            None
        }
    }
}

impl MappingsReader for MappingsReaderV1 {
    fn read_item_mappings(
        &self,
        file: &Path,
        mappings_root: &JsonValue,
        consumer: &mut dyn FnMut(&str, Box<dyn geyserite_api::item::custom::CustomItemData>),
    ) {
        if let Some(obj) = mappings_root.as_object() {
            // Use internal v1 reader and convert the consumer
            self.read_item_mappings_v1(file, obj, &mut |key: String, data: Box<dyn CustomItemData>| {
                // The internal CustomItemData is the same trait, just boxed differently
                consumer(&key, data);
            });
        }
    }

    fn read_block_mappings(
        &self,
        file: &Path,
        mappings_root: &JsonValue,
        consumer: &mut dyn FnMut(&str, CustomBlockMapping),
    ) {
        if let Some(obj) = mappings_root.as_object() {
            self.read_block_mappings_v1(file, obj, &mut |key, val| consumer(&key, val));
        }
    }

    fn read_item_mapping_entry(&self, node: &JsonValue) -> Result<Box<dyn geyserite_api::item::custom::CustomItemData>, crate::item::exception::InvalidCustomMappingsFileException> {
        if let Some(obj) = node.as_object() {
            self.read_item_mapping_entry(obj)
        } else {
            Err(crate::item::exception::InvalidCustomMappingsFileException::new("Expected JSON object"))
        }
    }

    fn read_block_mapping_entry(&self, identifier: &str, node: &JsonValue) -> Result<CustomBlockMapping, crate::item::exception::InvalidCustomMappingsFileException> {
        if let Some(obj) = node.as_object() {
            self.read_block_mapping_entry(identifier, obj)
        } else {
            Err(crate::item::exception::InvalidCustomMappingsFileException::new("Expected JSON object"))
        }
    }
}
