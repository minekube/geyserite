//! Custom block components trait
//!
//! Ported from: org/geysermc/geyser/api/block/custom/component/CustomBlockComponents.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/CustomBlockComponents.java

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
