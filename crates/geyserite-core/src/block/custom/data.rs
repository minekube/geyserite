//! Custom block data types
//!
//! Ported from: org/geysermc/geyser/api/block/custom/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/block/custom

use std::collections::HashMap;
use super::component::BoxComponent;

/// Creative category for custom blocks/items
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreativeCategory {
    Commands = 1,
    Construction = 2,
    Equipment = 3,
    Items = 4,
    Nature = 5,
    None = 6,
}

impl CreativeCategory {
    /// Get the numeric value
    pub fn value(&self) -> i32 {
        *self as i32
    }
}

/// Property type for custom block properties
///
/// Ported from: org/geysermc/geyser/api/block/custom/property/PropertyType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PropertyType {
    /// Boolean property
    Boolean,
    /// Integer property
    Integer,
    /// String/Enum property
    String,
}

/// Custom block property value
#[derive(Debug, Clone, PartialEq)]
pub enum PropertyValue {
    Boolean(bool),
    Integer(i32),
    String(String),
}

/// Custom block property
///
/// Ported from: org/geysermc/geyser/api/block/custom/property/CustomBlockProperty.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/property/CustomBlockProperty.java
#[derive(Debug, Clone)]
pub struct CustomBlockProperty {
    /// Property name
    pub name: String,
    /// Property type
    pub property_type: PropertyType,
    /// Allowed values
    pub values: Vec<PropertyValue>,
}

impl CustomBlockProperty {
    /// Create a boolean property
    pub fn boolean(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            property_type: PropertyType::Boolean,
            values: vec![PropertyValue::Boolean(false), PropertyValue::Boolean(true)],
        }
    }

    /// Create an integer property
    pub fn integer(name: impl Into<String>, values: Vec<i32>) -> Self {
        Self {
            name: name.into(),
            property_type: PropertyType::Integer,
            values: values.into_iter().map(PropertyValue::Integer).collect(),
        }
    }

    /// Create a string property
    pub fn string(name: impl Into<String>, values: Vec<String>) -> Self {
        Self {
            name: name.into(),
            property_type: PropertyType::String,
            values: values.into_iter().map(PropertyValue::String).collect(),
        }
    }
}

/// Custom block components
///
/// Ported from: org/geysermc/geyser/api/block/custom/component/CustomBlockComponents.java
#[derive(Debug, Clone, Default)]
pub struct CustomBlockComponents {
    /// Selection box
    pub selection_box: Option<BoxComponent>,
    /// Collision box
    pub collision_box: Option<BoxComponent>,
    /// Display name component
    pub display_name: Option<String>,
    /// Geometry model identifier
    pub geometry: Option<String>,
    /// Material instances
    pub material_instances: HashMap<String, MaterialInstance>,
    /// Placement filter
    pub placement_filter: Option<PlacementFilter>,
    /// Destructible by mining
    pub destructible_by_mining: Option<f32>,
    /// Friction
    pub friction: Option<f32>,
    /// Light emission
    pub light_emission: Option<i32>,
    /// Light dampening
    pub light_dampening: Option<i32>,
    /// Transformation
    pub transformation: Option<Transformation>,
    /// Unit cube
    pub unit_cube: bool,
    /// Block tags
    pub tags: Vec<String>,
}

/// Material instance for custom blocks
#[derive(Debug, Clone)]
pub struct MaterialInstance {
    /// Texture name
    pub texture: String,
    /// Render method
    pub render_method: RenderMethod,
    /// Whether face dimming is enabled
    pub face_dimming: bool,
    /// Whether ambient occlusion is enabled
    pub ambient_occlusion: bool,
}

impl Default for MaterialInstance {
    fn default() -> Self {
        Self {
            texture: String::new(),
            render_method: RenderMethod::Opaque,
            face_dimming: true,
            ambient_occlusion: true,
        }
    }
}

/// Render method for material instances
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenderMethod {
    #[default]
    Opaque,
    AlphaTest,
    Blend,
    DoubleSided,
}

/// Placement filter for custom blocks
#[derive(Debug, Clone, Default)]
pub struct PlacementFilter {
    /// Allowed block faces
    pub conditions: Vec<PlacementCondition>,
}

/// Placement condition
#[derive(Debug, Clone)]
pub struct PlacementCondition {
    /// Allowed faces
    pub allowed_faces: Vec<BlockFace>,
    /// Block filter
    pub block_filter: Vec<String>,
}

/// Block face
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockFace {
    Down,
    Up,
    North,
    South,
    West,
    East,
    Side,
    All,
}

/// Transformation for custom blocks
#[derive(Debug, Clone, Default)]
pub struct Transformation {
    /// Rotation (degrees around each axis)
    pub rotation: (i32, i32, i32),
    /// Scale
    pub scale: (f32, f32, f32),
    /// Translation
    pub translation: (f32, f32, f32),
}

/// Custom block permutation
///
/// Ported from: org/geysermc/geyser/api/block/custom/CustomBlockPermutation.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/CustomBlockPermutation.java
#[derive(Debug, Clone)]
pub struct CustomBlockPermutation {
    /// Components for this permutation
    pub components: CustomBlockComponents,
    /// Molang condition that determines when this permutation applies
    pub condition: String,
}

impl CustomBlockPermutation {
    /// Create a new permutation
    pub fn new(components: CustomBlockComponents, condition: impl Into<String>) -> Self {
        Self {
            components,
            condition: condition.into(),
        }
    }
}

/// Custom block state
///
/// Ported from:
/// - org/geysermc/geyser/api/block/custom/CustomBlockState.java (API interface)
/// - org/geysermc/geyser/level/block/GeyserCustomBlockState.java (implementation)
///
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserCustomBlockState.java
#[derive(Debug, Clone)]
pub struct CustomBlockState {
    /// Block name
    pub name: String,
    /// Property values
    pub properties: HashMap<String, PropertyValue>,
}

impl CustomBlockState {
    /// Create a new custom block state
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            properties: HashMap::new(),
        }
    }

    /// Get a property value
    pub fn property(&self, name: &str) -> Option<&PropertyValue> {
        self.properties.get(name)
    }

    /// Set a boolean property
    pub fn with_bool(mut self, name: impl Into<String>, value: bool) -> Self {
        self.properties.insert(name.into(), PropertyValue::Boolean(value));
        self
    }

    /// Set an integer property
    pub fn with_int(mut self, name: impl Into<String>, value: i32) -> Self {
        self.properties.insert(name.into(), PropertyValue::Integer(value));
        self
    }

    /// Set a string property
    pub fn with_string(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.properties.insert(name.into(), PropertyValue::String(value.into()));
        self
    }
}

/// Custom block data
///
/// Ported from: org/geysermc/geyser/api/block/custom/CustomBlockData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/CustomBlockData.java
#[derive(Debug, Clone)]
pub struct CustomBlockData {
    /// Block name (without namespace)
    pub name: String,
    /// Whether to include in creative inventory
    pub included_in_creative_inventory: bool,
    /// Creative category
    pub creative_category: Option<CreativeCategory>,
    /// Creative group
    pub creative_group: Option<String>,
    /// Block components
    pub components: Option<CustomBlockComponents>,
    /// Block properties
    pub properties: HashMap<String, CustomBlockProperty>,
    /// Block permutations
    pub permutations: Vec<CustomBlockPermutation>,
}

impl CustomBlockData {
    /// Create a new custom block data builder
    pub fn builder() -> CustomBlockDataBuilder {
        CustomBlockDataBuilder::new()
    }

    /// Get the full identifier (with geyser_custom namespace)
    pub fn identifier(&self) -> String {
        format!("geyser_custom:{}", self.name)
    }

    /// Get the default block state
    pub fn default_block_state(&self) -> CustomBlockState {
        let mut state = CustomBlockState::new(&self.name);
        for (name, prop) in &self.properties {
            if let Some(first_value) = prop.values.first() {
                state.properties.insert(name.clone(), first_value.clone());
            }
        }
        state
    }
}

/// Builder for CustomBlockData
#[derive(Debug, Clone, Default)]
pub struct CustomBlockDataBuilder {
    name: Option<String>,
    included_in_creative_inventory: bool,
    creative_category: Option<CreativeCategory>,
    creative_group: Option<String>,
    components: Option<CustomBlockComponents>,
    properties: HashMap<String, CustomBlockProperty>,
    permutations: Vec<CustomBlockPermutation>,
}

impl CustomBlockDataBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the name
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Set whether to include in creative inventory
    pub fn included_in_creative_inventory(mut self, value: bool) -> Self {
        self.included_in_creative_inventory = value;
        self
    }

    /// Set creative category
    pub fn creative_category(mut self, category: CreativeCategory) -> Self {
        self.creative_category = Some(category);
        self
    }

    /// Set creative group
    pub fn creative_group(mut self, group: impl Into<String>) -> Self {
        self.creative_group = Some(group.into());
        self
    }

    /// Set components
    pub fn components(mut self, components: CustomBlockComponents) -> Self {
        self.components = Some(components);
        self
    }

    /// Add a boolean property
    pub fn boolean_property(mut self, name: impl Into<String>) -> Self {
        let name = name.into();
        self.properties.insert(name.clone(), CustomBlockProperty::boolean(name));
        self
    }

    /// Add an integer property
    pub fn int_property(mut self, name: impl Into<String>, values: Vec<i32>) -> Self {
        let name = name.into();
        self.properties.insert(name.clone(), CustomBlockProperty::integer(name.clone(), values));
        self
    }

    /// Add a string property
    pub fn string_property(mut self, name: impl Into<String>, values: Vec<String>) -> Self {
        let name = name.into();
        self.properties.insert(name.clone(), CustomBlockProperty::string(name.clone(), values));
        self
    }

    /// Set permutations
    pub fn permutations(mut self, permutations: Vec<CustomBlockPermutation>) -> Self {
        self.permutations = permutations;
        self
    }

    /// Build the CustomBlockData
    pub fn build(self) -> Result<CustomBlockData, &'static str> {
        let name = self.name.ok_or("name is required")?;
        Ok(CustomBlockData {
            name,
            included_in_creative_inventory: self.included_in_creative_inventory,
            creative_category: self.creative_category,
            creative_group: self.creative_group,
            components: self.components,
            properties: self.properties,
            permutations: self.permutations,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_custom_block_property() {
        let bool_prop = CustomBlockProperty::boolean("waterlogged");
        assert_eq!(bool_prop.property_type, PropertyType::Boolean);
        assert_eq!(bool_prop.values.len(), 2);

        let int_prop = CustomBlockProperty::integer("level", vec![0, 1, 2, 3]);
        assert_eq!(int_prop.values.len(), 4);
    }

    #[test]
    fn test_custom_block_state() {
        let state = CustomBlockState::new("my_block")
            .with_bool("lit", true)
            .with_int("level", 3);

        assert_eq!(state.property("lit"), Some(&PropertyValue::Boolean(true)));
        assert_eq!(state.property("level"), Some(&PropertyValue::Integer(3)));
    }

    #[test]
    fn test_custom_block_data_builder() {
        let data = CustomBlockData::builder()
            .name("test_block")
            .included_in_creative_inventory(true)
            .creative_category(CreativeCategory::Construction)
            .boolean_property("waterlogged")
            .int_property("level", vec![0, 1, 2, 3])
            .build()
            .unwrap();

        assert_eq!(data.name, "test_block");
        assert_eq!(data.identifier(), "geyser_custom:test_block");
        assert!(data.included_in_creative_inventory);
        assert_eq!(data.properties.len(), 2);
    }

    #[test]
    fn test_custom_block_permutation() {
        let components = CustomBlockComponents::default();
        let perm = CustomBlockPermutation::new(components, "q.block_property('level') == 3");
        assert_eq!(perm.condition, "q.block_property('level') == 3");
    }
}
