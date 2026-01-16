//! Mappings reader version 1
//!
//! Ported from: org/geysermc/geyser/registry/mappings/versions/MappingsReader_v1.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/versions/MappingsReader_v1.java

use crate::item::exception::InvalidCustomMappingsFileException;
use crate::level::block::{GeyserCustomBlockComponents, GeyserCustomBlockData, GeyserGeometryComponent, GeyserMaterialInstance};
use crate::level::physics::BoundingBox;
use crate::registry::BlockRegistries;
use crate::registry::mappings::util::{CustomBlockComponentsMapping, CustomBlockMapping, CustomBlockStateBuilderMapping, CustomBlockStateMapping};
use crate::registry::mappings::versions::MappingsReader;
use crate::translator::collision::BlockCollision;
use crate::util::{BlockUtils, MathUtils, MinecraftKey};
use crate::GeyserImpl;
use geyserite_api::block::custom::component::{
    BoxComponent, CustomBlockComponents, GeometryComponent, MaterialInstance, PlacementConditions,
    PlacementConditionsFace as Face, PlacementConditionsBlockFilterType as BlockFilterType, TransformationComponent,
};
use geyserite_api::block::custom::{CustomBlockData, CustomBlockPermutation, CustomBlockState};
use geyserite_api::item::custom::{CustomItemData, CustomItemOptions};
use geyserite_api::util::CreativeCategory;
use indexmap::{IndexMap as LinkedHashMap, IndexSet as LinkedHashSet};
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
                    let identifier = MinecraftKey::key(key).as_string();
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
                builder = builder.custom_model_data(i as i32);
            }
        }

        if let Some(JsonValue::Number(n)) = node.get("damage_predicate") {
            if let Some(i) = n.as_i64() {
                builder = builder.damage_predicate(i as i32);
            }
        }

        if let Some(JsonValue::Bool(b)) = node.get("unbreakable") {
            builder = builder.unbreakable(*b);
        }

        if let Some(JsonValue::Bool(b)) = node.get("default") {
            builder = builder.default_item(*b);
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

        let mut builder = crate::item::GeyserCustomItemData::builder()
            .name(name.to_string())
            .custom_item_options(self.read_item_custom_item_options(node));

        if let Some(JsonValue::String(s)) = node.get("display_name") {
            builder = builder.display_name(s.clone());
        }

        if let Some(JsonValue::String(s)) = node.get("icon") {
            builder = builder.icon(s.clone());
        }

        if let Some(JsonValue::Number(n)) = node.get("creative_category") {
            if let Some(i) = n.as_i64() {
                builder = builder.creative_category(i as i32);
            }
        }

        if let Some(JsonValue::String(s)) = node.get("creative_group") {
            builder = builder.creative_group(s.clone());
        }

        if let Some(JsonValue::Bool(b)) = node.get("allow_offhand") {
            builder = builder.allow_offhand(*b);
        }

        if let Some(JsonValue::Bool(b)) = node.get("display_handheld") {
            builder = builder.display_handheld(*b);
        }

        if let Some(JsonValue::Number(n)) = node.get("texture_size") {
            if let Some(i) = n.as_i64() {
                builder = builder.texture_size(i as i32);
            }
        }

        if let Some(JsonValue::Object(tmp_node)) = node.get("render_offsets") {
            builder = builder.render_offsets(Self::from_json_object(tmp_node));
        }

        if let Some(JsonValue::Array(tags)) = node.get("tags") {
            let tags_set: HashSet<String> = tags
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            builder = builder.tags(tags_set);
        }

        let item_data = builder.build().map_err(|e| InvalidCustomMappingsFileException::new(e))?;
        Ok(Box::new(item_data))
    }

    /// Read a block mapping entry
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

        let included_in_creative_inventory = node
            .get("included_in_creative_inventory")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let mut creative_category = CreativeCategory::None;
        if let Some(JsonValue::String(category_name)) = node.get("creative_category") {
            creative_category = CreativeCategory::from_name(category_name)
                .ok_or_else(|| {
                    InvalidCustomMappingsFileException::new(&format!(
                        "Invalid creative category \"{}\" for block \"{}\"",
                        category_name, name
                    ))
                })?;
        }

        let creative_group = node
            .get("creative_group")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let only_override_states = node
            .get("only_override_states")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let mut custom_block_data_builder = GeyserCustomBlockData::builder()
            .name(name.to_string())
            .included_in_creative_inventory(included_in_creative_inventory)
            .creative_category(Some(creative_category))
            .creative_group(Some(creative_group));

        if BlockRegistries::java_block_state_identifier_to_id()
            .get()
            .contains_key(identifier)
        {
            // Single block state
            let components_mapping = self.create_custom_block_components_mapping(
                Some(&JsonValue::Object(node.clone())),
                identifier,
                name,
            );
            let block_data = custom_block_data_builder
                .components(components_mapping.components)
                .build();
            let mut states = HashMap::new();
            states.insert(
                identifier.to_string(),
                CustomBlockStateMapping::new(
                    block_data.default_block_state(),
                    components_mapping.extended_collision_box,
                ),
            );
            return Ok(CustomBlockMapping::new(
                block_data,
                states,
                identifier.to_string(),
                !only_override_states,
            ));
        }

        let mut components_map: LinkedHashMap<String, CustomBlockComponentsMapping> = LinkedHashMap::new();

        if let Some(JsonValue::Object(state_overrides)) = node.get("state_overrides") {
            for (override_key, override_value) in state_overrides {
                let state = format!("{}[{}]", identifier, override_key);
                if !BlockRegistries::java_block_state_identifier_to_id()
                    .get()
                    .contains_key(&state)
                {
                    return Err(InvalidCustomMappingsFileException::new(&format!(
                        "Unknown Java block state: {} for state_overrides.",
                        state
                    )));
                }
                components_map.insert(
                    state.clone(),
                    self.create_custom_block_components_mapping(Some(override_value), &state, name),
                );
            }
        }

        if components_map.is_empty() && only_override_states {
            return Err(InvalidCustomMappingsFileException::new(&format!(
                "Block entry for {} has only_override_states set to true, but has no state_overrides.",
                identifier
            )));
        }

        if !only_override_states {
            // Create components for remaining block states
            let prefix = format!("{}[", identifier);
            for state in BlockRegistries::java_block_state_identifier_to_id()
                .get()
                .keys()
            {
                if state.starts_with(&prefix) && !components_map.contains_key(state) {
                    components_map.insert(
                        state.clone(),
                        self.create_custom_block_components_mapping(None, state, name),
                    );
                }
            }
        }

        if components_map.is_empty() {
            return Err(InvalidCustomMappingsFileException::new(&format!(
                "Unknown Java block: {}",
                identifier
            )));
        }

        // Use first state's hitbox as default
        let first_state = components_map.keys().next().unwrap().clone();
        let first_components_mapping = self.create_custom_block_components_mapping(
            Some(&JsonValue::Object(node.clone())),
            &first_state,
            name,
        );
        custom_block_data_builder = custom_block_data_builder.components(first_components_mapping.components);

        self.create_custom_block_mapping(custom_block_data_builder, components_map, identifier, !only_override_states)
    }

    /// Create custom block mapping with permutations
    fn create_custom_block_mapping(
        &self,
        mut custom_block_data_builder: GeyserCustomBlockData::Builder,
        components_map: LinkedHashMap<String, CustomBlockComponentsMapping>,
        identifier: &str,
        override_item: bool,
    ) -> Result<CustomBlockMapping, InvalidCustomMappingsFileException> {
        let mut values_map: HashMap<String, LinkedHashSet<String>> = HashMap::new();
        let mut permutations = Vec::new();
        let mut block_state_builders: HashMap<String, CustomBlockStateBuilderMapping> = HashMap::new();

        for (state, entry) in &components_map {
            let pairs = self.split_state_string(state);
            let mut conditions = Vec::new();

            for pair in &pairs {
                let parts: Vec<&str> = pair.split('=').collect();
                if parts.len() != 2 {
                    continue;
                }
                let property = parts[0];
                let value = parts[1];

                values_map
                    .entry(property.to_string())
                    .or_insert_with(LinkedHashSet::new)
                    .insert(value.to_string());

                conditions.push(format!("q.block_property('{}') == '{}'", property, value));
            }

            permutations.push(CustomBlockPermutation::new(
                entry.components.clone_box(),
                conditions.join(" && "),
            ));

            // Create block state builder
            let mut props = HashMap::new();
            for pair in &pairs {
                let parts: Vec<&str> = pair.split('=').collect();
                if parts.len() == 2 {
                    props.insert(parts[0].to_string(), parts[1].to_string());
                }
            }
            block_state_builders.insert(
                state.clone(),
                CustomBlockStateBuilderMapping::new(props, entry.extended_collision_box.clone()),
            );
        }

        for (key, value) in values_map {
            custom_block_data_builder = custom_block_data_builder.string_property(key, value.into_iter().collect());
        }

        custom_block_data_builder = custom_block_data_builder.permutations(permutations);
        let custom_block_data = custom_block_data_builder.build();

        let states: HashMap<String, CustomBlockStateMapping> = block_state_builders
            .into_iter()
            .map(|(k, v)| {
                let block_state = custom_block_data.block_state_builder()
                    .with_properties(v.properties)
                    .build();
                (k, CustomBlockStateMapping::new(block_state, v.extended_collision_box))
            })
            .collect();

        Ok(CustomBlockMapping::new(
            custom_block_data,
            states,
            identifier.to_string(),
            override_item,
        ))
    }

    /// Create custom block components mapping
    fn create_custom_block_components_mapping(
        &self,
        element: Option<&JsonValue>,
        state_key: &str,
        name: &str,
    ) -> CustomBlockComponentsMapping {
        let id = BlockRegistries::java_block_state_identifier_to_id()
            .get()
            .get(state_key)
            .copied()
            .unwrap_or(-1);

        let box_component = self.create_box_component_from_id(id);
        let extended_box_component = self.create_extended_box_component(id);

        let mut builder = GeyserCustomBlockComponents::builder()
            .collision_box(box_component.clone())
            .selection_box(box_component);

        let node = match element {
            Some(JsonValue::Object(obj)) => obj,
            _ => return CustomBlockComponentsMapping::new(builder.build(), extended_box_component),
        };

        if let Some(selection_box) = node.get("selection_box") {
            if let Some(box_comp) = self.create_box_component_from_json(selection_box) {
                builder = builder.selection_box(box_comp);
            }
        }

        if let Some(collision_box) = node.get("collision_box") {
            if let Some(box_comp) = self.create_box_component_from_json(collision_box) {
                builder = builder.collision_box(box_comp);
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
        builder = builder.destructible_by_mining(Some(destructible_by_mining));

        if let Some(geometry) = node.get("geometry") {
            if let Some(s) = geometry.as_str() {
                builder = builder.geometry(Some(
                    GeyserGeometryComponent::builder()
                        .identifier(s.to_string())
                        .build(),
                ));
            } else if let Some(JsonValue::Object(geom_obj)) = geometry.as_object() {
                let mut geom_builder = GeyserGeometryComponent::builder();
                if let Some(JsonValue::String(id)) = geom_obj.get("identifier") {
                    geom_builder = geom_builder.identifier(id.clone());
                }
                if let Some(JsonValue::Object(bone_vis)) = geom_obj.get("bone_visibility") {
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
                    geom_builder = geom_builder.bone_visibility(bone_visibility_map);
                }
                builder = builder.geometry(Some(geom_builder.build()));
            }
        }

        let display_name = node
            .get("display_name")
            .and_then(|v| v.as_str())
            .unwrap_or(name)
            .to_string();
        builder = builder.display_name(Some(display_name));

        if let Some(JsonValue::Number(n)) = node.get("friction") {
            if let Some(f) = n.as_f64() {
                builder = builder.friction(Some(f as f32));
            }
        }

        if let Some(JsonValue::Number(n)) = node.get("light_emission") {
            if let Some(i) = n.as_i64() {
                builder = builder.light_emission(Some(i as i32));
            }
        }

        if let Some(JsonValue::Number(n)) = node.get("light_dampening") {
            if let Some(i) = n.as_i64() {
                builder = builder.light_dampening(Some(i as i32));
            }
        }

        let place_air = node.get("place_air").and_then(|v| v.as_bool()).unwrap_or(true);
        builder = builder.place_air(place_air);

        if let Some(JsonValue::Object(transformation)) = node.get("transformation") {
            let mut rotation_x = 0;
            let mut rotation_y = 0;
            let mut rotation_z = 0;
            let mut scale_x = 1.0;
            let mut scale_y = 1.0;
            let mut scale_z = 1.0;
            let mut transform_x = 0.0;
            let mut transform_y = 0.0;
            let mut transform_z = 0.0;

            if let Some(JsonValue::Array(rotation)) = transformation.get("rotation") {
                if rotation.len() >= 3 {
                    rotation_x = rotation[0].as_i64().unwrap_or(0) as i32;
                    rotation_y = rotation[1].as_i64().unwrap_or(0) as i32;
                    rotation_z = rotation[2].as_i64().unwrap_or(0) as i32;
                }
            }
            if let Some(JsonValue::Array(scale)) = transformation.get("scale") {
                if scale.len() >= 3 {
                    scale_x = scale[0].as_f64().unwrap_or(1.0) as f32;
                    scale_y = scale[1].as_f64().unwrap_or(1.0) as f32;
                    scale_z = scale[2].as_f64().unwrap_or(1.0) as f32;
                }
            }
            if let Some(JsonValue::Array(translation)) = transformation.get("translation") {
                if translation.len() >= 3 {
                    transform_x = translation[0].as_f64().unwrap_or(0.0) as f32;
                    transform_y = translation[1].as_f64().unwrap_or(0.0) as f32;
                    transform_z = translation[2].as_f64().unwrap_or(0.0) as f32;
                }
            }
            builder = builder.transformation(Some(TransformationComponent::new(
                rotation_x, rotation_y, rotation_z, scale_x, scale_y, scale_z,
                transform_x, transform_y, transform_z,
            )));
        }

        if node.contains_key("unit_cube") {
            builder = builder.geometry(Some(
                GeometryComponent::builder()
                    .identifier("minecraft:geometry.full_block".to_string())
                    .build(),
            ));
        }

        if let Some(JsonValue::Object(material_instances)) = node.get("material_instances") {
            for (key, value) in material_instances {
                if let JsonValue::Object(value_obj) = value {
                    let material_instance = self.create_material_instance_component(value_obj);
                    builder = builder.material_instance(key.clone(), material_instance);
                }
            }
        }

        if let Some(JsonValue::Object(placement_filter)) = node.get("placement_filter") {
            if let Some(JsonValue::Array(conditions)) = placement_filter.get("conditions") {
                let filter = self.create_placement_filter_component(conditions);
                builder = builder.placement_filter(Some(filter));
            }
        }

        if let Some(JsonValue::Array(tags)) = node.get("tags") {
            let tags_set: HashSet<String> = tags
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            builder = builder.tags(tags_set);
        }

        CustomBlockComponentsMapping::new(builder.build(), extended_collision_box)
    }

    /// Create box component from Java block ID
    fn create_box_component_from_id(&self, java_id: i32) -> BoxComponent {
        self.create_box_component_with_translation(java_id, 0.0)
    }

    /// Create box component with height translation
    fn create_box_component_with_translation(&self, java_id: i32, height_translation: f32) -> BoxComponent {
        let block_collision = BlockUtils::get_collision(java_id);
        if block_collision.is_none() || block_collision.as_ref().unwrap().bounding_boxes().is_empty() {
            return BoxComponent::empty_box();
        }

        let mut min_x = 5.0f32;
        let mut min_y = 5.0f32;
        let mut min_z = 5.0f32;
        let mut max_x = -5.0f32;
        let mut max_y = -5.0f32;
        let mut max_z = -5.0f32;

        for bounding_box in block_collision.unwrap().bounding_boxes() {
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

        min_x = MathUtils::clamp(min_x, 0.0, 1.0);
        min_y = MathUtils::clamp(min_y + height_translation, 0.0, 1.0);
        min_z = MathUtils::clamp(min_z, 0.0, 1.0);
        max_x = MathUtils::clamp(max_x, 0.0, 1.0);
        max_y = MathUtils::clamp(max_y + height_translation, 0.0, 1.0);
        max_z = MathUtils::clamp(max_z, 0.0, 1.0);

        BoxComponent::new(
            16.0 * (1.0 - max_x) - 8.0,
            16.0 * min_y,
            16.0 * min_z - 8.0,
            16.0 * (max_x - min_x),
            16.0 * (max_y - min_y),
            16.0 * (max_z - min_z),
        )
    }

    /// Create extended box component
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
            .render_method(render_method)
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
}

impl MappingsReader for MappingsReaderV1 {
    fn read_item_mappings(
        &self,
        file: &Path,
        mappings_root: &JsonValue,
        consumer: &mut dyn FnMut(&str, Box<dyn geyserite_api::item::custom::CustomItemData>),
    ) {
        // TODO: Implement conversion between CustomItemData types
        // self.read_item_mappings_v1(file, mappings_root.as_object().unwrap(), consumer);
        todo!("MappingsReaderV1::read_item_mappings needs type conversion")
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
        todo!("MappingsReaderV1::read_item_mapping_entry needs CustomItemData trait object")
    }

    fn read_block_mapping_entry(&self, identifier: &str, node: &JsonValue) -> Result<CustomBlockMapping, crate::item::exception::InvalidCustomMappingsFileException> {
        if let Some(obj) = node.as_object() {
            self.read_block_mapping_entry(identifier, obj)
        } else {
            Err(crate::item::exception::InvalidCustomMappingsFileException::new("Expected JSON object"))
        }
    }
}
