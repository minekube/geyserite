//! Geyser implementation of custom block components
//!
//! Ported from: org/geysermc/geyser/level/block/GeyserCustomBlockComponents.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserCustomBlockComponents.java

use geyserite_api::block::custom::component::{
    BoxComponent, CustomBlockComponents, GeometryComponent, MaterialInstance, PlacementConditions,
    TransformationComponent,
};
use std::collections::{HashMap, HashSet};

/// Geyser implementation of CustomBlockComponents
#[derive(Debug, Clone)]
pub struct GeyserCustomBlockComponents {
    selection_box: Option<BoxComponent>,
    collision_boxes: Vec<BoxComponent>,
    display_name: Option<String>,
    geometry: Option<GeometryComponent>,
    material_instances: HashMap<String, MaterialInstance>,
    placement_filter: Option<Vec<PlacementConditions>>,
    destructible_by_mining: Option<f32>,
    friction: Option<f32>,
    light_emission: Option<i32>,
    light_dampening: Option<i32>,
    transformation: Option<TransformationComponent>,
    place_air: bool,
    tags: HashSet<String>,
}

impl GeyserCustomBlockComponents {
    /// Create a new builder
    pub fn builder() -> GeyserCustomBlockComponentsBuilder {
        GeyserCustomBlockComponentsBuilder::default()
    }
}

impl CustomBlockComponents for GeyserCustomBlockComponents {
    fn selection_box(&self) -> Option<&BoxComponent> {
        self.selection_box.as_ref()
    }

    fn collision_box(&self) -> Option<&BoxComponent> {
        self.collision_boxes.iter().find(|box_component| !box_component.is_empty())
    }

    fn collision_boxes(&self) -> &[BoxComponent] {
        &self.collision_boxes
    }

    fn display_name(&self) -> Option<&str> {
        self.display_name.as_deref()
    }

    fn geometry(&self) -> Option<&GeometryComponent> {
        self.geometry.as_ref()
    }

    fn material_instances(&self) -> &HashMap<String, MaterialInstance> {
        &self.material_instances
    }

    fn placement_filter(&self) -> Option<&[PlacementConditions]> {
        self.placement_filter.as_deref()
    }

    fn destructible_by_mining(&self) -> Option<f32> {
        self.destructible_by_mining
    }

    fn friction(&self) -> Option<f32> {
        self.friction
    }

    fn light_emission(&self) -> Option<i32> {
        self.light_emission
    }

    fn light_dampening(&self) -> Option<i32> {
        self.light_dampening
    }

    fn transformation(&self) -> Option<&TransformationComponent> {
        self.transformation.as_ref()
    }

    #[allow(deprecated)]
    fn unit_cube(&self) -> bool {
        self.geometry
            .as_ref()
            .map(|g| g.identifier() == "minecraft:geometry.full_block")
            .unwrap_or(false)
    }

    fn place_air(&self) -> bool {
        self.place_air
    }

    fn tags(&self) -> &HashSet<String> {
        &self.tags
    }

    fn clone_box(&self) -> Box<dyn CustomBlockComponents> {
        Box::new(self.clone())
    }
}

/// Builder for GeyserCustomBlockComponents
#[derive(Debug, Default)]
pub struct GeyserCustomBlockComponentsBuilder {
    selection_box: Option<BoxComponent>,
    collision_boxes: Vec<BoxComponent>,
    display_name: Option<String>,
    geometry: Option<GeometryComponent>,
    material_instances: HashMap<String, MaterialInstance>,
    placement_filter: Option<Vec<PlacementConditions>>,
    destructible_by_mining: Option<f32>,
    friction: Option<f32>,
    light_emission: Option<i32>,
    light_dampening: Option<i32>,
    transformation: Option<TransformationComponent>,
    unit_cube: bool,
    place_air: bool,
    tags: HashSet<String>,
}

impl GeyserCustomBlockComponentsBuilder {
    /// Validate and set selection box
    pub fn selection_box(mut self, selection_box: BoxComponent) -> Result<Self, String> {
        Self::validate_box(&selection_box, false)?;
        self.selection_box = Some(selection_box);
        Ok(self)
    }

    /// Validate and set collision box
    pub fn collision_box(mut self, collision_box: BoxComponent) -> Result<Self, String> {
        Self::validate_box(&collision_box, true)?;
        self.collision_boxes = vec![collision_box];
        Ok(self)
    }

    /// Sets all collision boxes, up to Bedrock's limit of sixteen.
    pub fn collision_boxes(mut self, collision_boxes: Vec<BoxComponent>) -> Result<Self, String> {
        if collision_boxes.len() > 16 {
            return Err("Cannot have more than 16 collision boxes".to_string());
        }
        for collision_box in &collision_boxes {
            Self::validate_box(collision_box, true)?;
        }
        self.collision_boxes = collision_boxes;
        Ok(self)
    }

    /// Set display name
    pub fn display_name(mut self, display_name: String) -> Self {
        self.display_name = Some(display_name);
        self
    }

    /// Set geometry
    pub fn geometry(mut self, geometry: GeometryComponent) -> Self {
        self.geometry = Some(geometry);
        self
    }

    /// Add a material instance
    pub fn material_instance(mut self, name: String, material_instance: MaterialInstance) -> Self {
        self.material_instances.insert(name, material_instance);
        self
    }

    /// Set placement filter
    pub fn placement_filter(mut self, placement_filter: Vec<PlacementConditions>) -> Self {
        self.placement_filter = Some(placement_filter);
        self
    }

    /// Set destructible by mining
    pub fn destructible_by_mining(mut self, destructible_by_mining: f32) -> Result<Self, String> {
        if destructible_by_mining < 0.0 {
            return Err("Destructible by mining must be non-negative".to_string());
        }
        self.destructible_by_mining = Some(destructible_by_mining);
        Ok(self)
    }

    /// Set friction
    pub fn friction(mut self, friction: f32) -> Result<Self, String> {
        if friction < 0.0 || friction > 1.0 {
            return Err("Friction must be in the range 0-1".to_string());
        }
        self.friction = Some(friction);
        Ok(self)
    }

    /// Set light emission
    pub fn light_emission(mut self, light_emission: i32) -> Result<Self, String> {
        if light_emission < 0 || light_emission > 15 {
            return Err("Light emission must be in the range 0-15".to_string());
        }
        self.light_emission = Some(light_emission);
        Ok(self)
    }

    /// Set light dampening
    pub fn light_dampening(mut self, light_dampening: i32) -> Result<Self, String> {
        if light_dampening < 0 || light_dampening > 15 {
            return Err("Light dampening must be in the range 0-15".to_string());
        }
        self.light_dampening = Some(light_dampening);
        Ok(self)
    }

    /// Set transformation
    pub fn transformation(mut self, transformation: TransformationComponent) -> Result<Self, String> {
        if transformation.rx % 90 != 0 || transformation.ry % 90 != 0 || transformation.rz % 90 != 0 {
            return Err("Rotation of transformation must be a multiple of 90 degrees".to_string());
        }
        self.transformation = Some(transformation);
        Ok(self)
    }

    /// Set unit cube (deprecated)
    #[deprecated(note = "Use geometry() with minecraft:geometry.full_block instead")]
    pub fn unit_cube(mut self, unit_cube: bool) -> Self {
        self.unit_cube = unit_cube;
        self
    }

    /// Set place air
    pub fn place_air(mut self, place_air: bool) -> Self {
        self.place_air = place_air;
        self
    }

    /// Set tags
    pub fn tags(mut self, tags: HashSet<String>) -> Self {
        self.tags = tags;
        self
    }

    // ========== Unchecked setters for internal use ==========
    // These methods skip validation and are used by the mappings system
    // where the data is already validated or known to be safe.

    /// Set selection box without validation (internal use)
    pub fn selection_box_unchecked(mut self, selection_box: BoxComponent) -> Self {
        self.selection_box = Some(selection_box);
        self
    }

    /// Set collision box without validation (internal use)
    pub fn collision_box_unchecked(mut self, collision_box: BoxComponent) -> Self {
        self.collision_boxes = vec![collision_box];
        self
    }

    /// Sets all collision boxes without validation for mapping data that Java
    /// Geyser accepts and normalizes during registration.
    pub fn collision_boxes_unchecked(mut self, collision_boxes: Vec<BoxComponent>) -> Self {
        self.collision_boxes = collision_boxes;
        self
    }

    /// Set destructible by mining without validation (internal use)
    pub fn destructible_by_mining_unchecked(mut self, destructible_by_mining: f32) -> Self {
        self.destructible_by_mining = Some(destructible_by_mining);
        self
    }

    /// Set friction without validation (internal use)
    pub fn friction_unchecked(mut self, friction: f32) -> Self {
        self.friction = Some(friction);
        self
    }

    /// Set light emission without validation (internal use)
    pub fn light_emission_unchecked(mut self, light_emission: i32) -> Self {
        self.light_emission = Some(light_emission);
        self
    }

    /// Set light dampening without validation (internal use)
    pub fn light_dampening_unchecked(mut self, light_dampening: i32) -> Self {
        self.light_dampening = Some(light_dampening);
        self
    }

    /// Set transformation without validation (internal use)
    pub fn transformation_unchecked(mut self, transformation: TransformationComponent) -> Self {
        self.transformation = Some(transformation);
        self
    }

    /// Build the CustomBlockComponents
    pub fn build(self) -> GeyserCustomBlockComponents {
        // If unit_cube is set and geometry is None, set default full block geometry
        let geometry = if self.unit_cube && self.geometry.is_none() {
            Some(GeometryComponent::new("minecraft:geometry.full_block".to_string(), None))
        } else {
            self.geometry
        };

        GeyserCustomBlockComponents {
            selection_box: self.selection_box,
            collision_boxes: self.collision_boxes,
            display_name: self.display_name,
            geometry,
            material_instances: self.material_instances,
            placement_filter: self.placement_filter,
            destructible_by_mining: self.destructible_by_mining,
            friction: self.friction,
            light_emission: self.light_emission,
            light_dampening: self.light_dampening,
            transformation: self.transformation,
            place_air: self.place_air,
            tags: self.tags,
        }
    }

    /// Validate box bounds
    fn validate_box(box_component: &BoxComponent, collision: bool) -> Result<(), String> {
        if box_component.size_x < 0.0 || box_component.size_y < 0.0 || box_component.size_z < 0.0 {
            return Err("Box size must be non-negative".to_string());
        }

        let min_x = box_component.origin_x + 8.0;
        let min_y = box_component.origin_y;
        let min_z = box_component.origin_z + 8.0;
        let max_x = min_x + box_component.size_x;
        let max_y = min_y + box_component.size_y;
        let max_z = min_z + box_component.size_z;

        if collision {
            // Since 1.21.130, max y of collisions is 24
            if min_x < 0.0 || min_y < 0.0 || min_z < 0.0 || max_x > 16.0 || max_y > 24.0 || max_z > 16.0 {
                return Err(format!(
                    "Collision box bounds must be within (0, 0, 0) and (16, 24, 16). Received: ({}, {}, {}) to ({}, {}, {})",
                    min_x, min_y, min_z, max_x, max_y, max_z
                ));
            }
        } else {
            if min_x < 0.0 || min_y < 0.0 || min_z < 0.0 || max_x > 16.0 || max_y > 16.0 || max_z > 16.0 {
                return Err(format!(
                    "Box bounds must be within (0, 0, 0) and (16, 16, 16). Received: ({}, {}, {}) to ({}, {}, {})",
                    min_x, min_y, min_z, max_x, max_y, max_z
                ));
            }
        }

        Ok(())
    }
}
