//! Custom block components trait and implementation
//!
//! Ported from: org/geysermc/geyser/api/block/custom/component/CustomBlockComponents.java
//! Ported from: org/geysermc/geyser/level/block/GeyserCustomBlockComponents.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/CustomBlockComponents.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserCustomBlockComponents.java

use super::{BoxComponent, GeometryComponent, MaterialInstance, PlacementConditions, TransformationComponent};
use std::collections::{HashMap, HashSet};

/// Custom block components for defining block behavior and appearance
///
/// This trait defines all the components that can be applied to a custom block
/// or custom block permutation in Bedrock Edition.
pub trait CustomBlockComponents: Send + Sync {
    /// Clone this components object into a Box
    fn clone_box(&self) -> Box<dyn CustomBlockComponents>;

    /// Gets the selection box component (minecraft:selection_box)
    fn selection_box(&self) -> Option<&BoxComponent>;

    /// Gets the collision box component (minecraft:collision_box)
    fn collision_box(&self) -> Option<&BoxComponent>;

    /// Gets every collision box component (minecraft:collision_box).
    ///
    /// Bedrock permits up to sixteen boxes. `collision_box` is retained for
    /// compatibility with callers that only need the first non-empty box.
    fn collision_boxes(&self) -> &[BoxComponent];

    /// Gets the display name component (minecraft:display_name)
    fn display_name(&self) -> Option<&str>;

    /// Gets the geometry component (minecraft:geometry)
    fn geometry(&self) -> Option<&GeometryComponent>;

    /// Gets the material instances component (minecraft:material_instances)
    fn material_instances(&self) -> &HashMap<String, MaterialInstance>;

    /// Gets the placement filter component (minecraft:placement_filter)
    fn placement_filter(&self) -> Option<&[PlacementConditions]>;

    /// Gets the destructible by mining component (minecraft:destructible_by_mining)
    fn destructible_by_mining(&self) -> Option<f32>;

    /// Gets the friction component (minecraft:friction)
    fn friction(&self) -> Option<f32>;

    /// Gets the light emission component (minecraft:light_emission)
    fn light_emission(&self) -> Option<i32>;

    /// Gets the light dampening component (minecraft:light_dampening)
    fn light_dampening(&self) -> Option<i32>;

    /// Gets the transformation component (minecraft:transformation)
    fn transformation(&self) -> Option<&TransformationComponent>;

    /// Gets the unit cube component (minecraft:unit_cube)
    ///
    /// Deprecated: Use geometry() and compare with `minecraft:geometry.full_block` instead
    #[deprecated(note = "Use geometry() and compare with minecraft:geometry.full_block instead")]
    fn unit_cube(&self) -> bool;

    /// Gets if the block should place only air
    ///
    /// Equivalent to setting a dummy event to run on minecraft:on_player_placing
    fn place_air(&self) -> bool;

    /// Gets the set of tags (tag:some_tag)
    fn tags(&self) -> &HashSet<String>;
}

/// Concrete implementation of CustomBlockComponents
///
/// Ported from: org/geysermc/geyser/level/block/GeyserCustomBlockComponents.java
#[derive(Debug, Clone)]
pub struct CustomBlockComponentsImpl {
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

impl CustomBlockComponentsImpl {
    /// Creates a new builder for CustomBlockComponents
    pub fn builder() -> CustomBlockComponentsBuilder {
        CustomBlockComponentsBuilder::default()
    }
}

impl CustomBlockComponents for CustomBlockComponentsImpl {
    fn clone_box(&self) -> Box<dyn CustomBlockComponents> {
        Box::new(self.clone())
    }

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
}

/// Builder for CustomBlockComponentsImpl
///
/// Ported from: org/geysermc/geyser/level/block/GeyserCustomBlockComponents.Builder
#[derive(Debug, Default)]
pub struct CustomBlockComponentsBuilder {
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

impl CustomBlockComponentsBuilder {
    /// Validates a box component
    fn validate_box(
        r#box: &BoxComponent,
        collision: bool,
    ) -> Result<(), String> {
        if r#box.size_x < 0.0 || r#box.size_y < 0.0 || r#box.size_z < 0.0 {
            return Err("Box size must be non-negative.".to_string());
        }
        let min_x = r#box.origin_x + 8.0;
        let min_y = r#box.origin_y;
        let min_z = r#box.origin_z + 8.0;
        let max_x = min_x + r#box.size_x;
        let max_y = min_y + r#box.size_y;
        let max_z = min_z + r#box.size_z;

        if collision {
            // Since 1.21.130, max y of collisions is 24
            if min_x < 0.0 || min_y < 0.0 || min_z < 0.0 || max_x > 16.0 || max_y > 24.0 || max_z > 16.0 {
                return Err(format!(
                    "Collision box bounds must be within (0, 0, 0) and (16, 24, 16). Received: ({}, {}, {}) to ({}, {}, {})",
                    min_x, min_y, min_z, max_x, max_y, max_z
                ));
            }
        } else if min_x < 0.0 || min_y < 0.0 || min_z < 0.0 || max_x > 16.0 || max_y > 16.0 || max_z > 16.0 {
            return Err(format!(
                "Box bounds must be within (0, 0, 0) and (16, 16, 16). Received: ({}, {}, {}) to ({}, {}, {})",
                min_x, min_y, min_z, max_x, max_y, max_z
            ));
        }
        Ok(())
    }

    /// Sets the selection box component
    pub fn selection_box(mut self, selection_box: BoxComponent) -> Result<Self, String> {
        Self::validate_box(&selection_box, false)?;
        self.selection_box = Some(selection_box);
        Ok(self)
    }

    /// Sets the collision box component
    pub fn collision_box(mut self, collision_box: BoxComponent) -> Result<Self, String> {
        Self::validate_box(&collision_box, true)?;
        self.collision_boxes = vec![collision_box];
        Ok(self)
    }

    /// Sets all collision boxes. Matches Java's `collisionBoxes(Collection)`
    /// validation and intentionally preserves the mapping-file order.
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

    /// Sets the display name component
    pub fn display_name(mut self, display_name: String) -> Self {
        self.display_name = Some(display_name);
        self
    }

    /// Sets the geometry component
    pub fn geometry(mut self, geometry: GeometryComponent) -> Self {
        self.geometry = Some(geometry);
        self
    }

    /// Adds a material instance
    pub fn material_instance(mut self, name: String, material_instance: MaterialInstance) -> Self {
        self.material_instances.insert(name, material_instance);
        self
    }

    /// Sets the placement filter component
    pub fn placement_filter(mut self, placement_filter: Vec<PlacementConditions>) -> Self {
        self.placement_filter = Some(placement_filter);
        self
    }

    /// Sets the destructible by mining component
    pub fn destructible_by_mining(mut self, destructible_by_mining: f32) -> Result<Self, String> {
        if destructible_by_mining < 0.0 {
            return Err("Destructible by mining must be non-negative".to_string());
        }
        self.destructible_by_mining = Some(destructible_by_mining);
        Ok(self)
    }

    /// Sets the friction component
    pub fn friction(mut self, friction: f32) -> Result<Self, String> {
        if !(0.0..=1.0).contains(&friction) {
            return Err("Friction must be in the range 0-1".to_string());
        }
        self.friction = Some(friction);
        Ok(self)
    }

    /// Sets the light emission component
    pub fn light_emission(mut self, light_emission: i32) -> Result<Self, String> {
        if !(0..=15).contains(&light_emission) {
            return Err("Light emission must be in the range 0-15".to_string());
        }
        self.light_emission = Some(light_emission);
        Ok(self)
    }

    /// Sets the light dampening component
    pub fn light_dampening(mut self, light_dampening: i32) -> Result<Self, String> {
        if !(0..=15).contains(&light_dampening) {
            return Err("Light dampening must be in the range 0-15".to_string());
        }
        self.light_dampening = Some(light_dampening);
        Ok(self)
    }

    /// Sets the transformation component
    pub fn transformation(mut self, transformation: TransformationComponent) -> Result<Self, String> {
        if transformation.rx % 90 != 0 || transformation.ry % 90 != 0 || transformation.rz % 90 != 0 {
            return Err("Rotation of transformation must be a multiple of 90 degrees.".to_string());
        }
        self.transformation = Some(transformation);
        Ok(self)
    }

    /// Sets the unit cube component (deprecated)
    #[deprecated(note = "Use geometry() with minecraft:geometry.full_block instead")]
    pub fn unit_cube(mut self, unit_cube: bool) -> Self {
        self.unit_cube = unit_cube;
        self
    }

    /// Sets if the block should place only air
    pub fn place_air(mut self, place_air: bool) -> Self {
        self.place_air = place_air;
        self
    }

    /// Sets the tags
    pub fn tags(mut self, tags: HashSet<String>) -> Self {
        self.tags = tags;
        self
    }

    /// Builds the CustomBlockComponentsImpl
    #[allow(deprecated)]
    pub fn build(self) -> CustomBlockComponentsImpl {
        // Handle unit_cube by creating a geometry component if needed
        let geometry = if self.unit_cube && self.geometry.is_none() {
            Some(GeometryComponent::new(
                "minecraft:geometry.full_block".to_string(),
                None,
            ))
        } else {
            self.geometry
        };

        CustomBlockComponentsImpl {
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
}
