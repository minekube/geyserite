//! Entity property types for Bedrock
//!
//! Ported from: org/geysermc/geyser/entity/properties/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/properties
//!
//! Also includes property type implementations from:
//! - org/geysermc/geyser/entity/properties/type/EnumProperty.java (legacy enum_property.rs + new enum_property_type.rs)
//! - org/geysermc/geyser/entity/properties/type/PropertyType.java
//! - org/geysermc/geyser/entity/properties/type/IntProperty.java
//! - org/geysermc/geyser/entity/properties/type/FloatProperty.java
//! - org/geysermc/geyser/entity/properties/type/BooleanProperty.java
//! - org/geysermc/geyser/entity/properties/type/AbstractEnumProperty.java
//! - org/geysermc/geyser/entity/properties/type/StringEnumProperty.java

pub mod abstract_enum_property;
pub mod batch;
pub mod boolean_property;
pub mod enum_property;
pub mod enum_property_type;
pub mod float_property;
pub mod geyser_entity_properties;
pub mod geyser_entity_property_manager;
pub mod int_property;
pub mod property_type;
pub mod string_enum_property;
pub mod r#type;
pub mod types;

pub use abstract_enum_property::{AbstractEnumProperty, AbstractEnumPropertyDefaults};
pub use batch::{BatchPropertyUpdater, EntityPropertyId, PropertyUpdate, PropertyValue};
pub use boolean_property::BooleanPropertyType;
pub use enum_property::{EnumEntityProperty, EnumValues};
pub use enum_property_type::{EnumPropertyType, PropertyEnum};
pub use float_property::FloatProperty as FloatPropertyType;
pub use geyser_entity_properties::{GeyserEntityProperties, GeyserEntityPropertiesBuilder};
pub use geyser_entity_property_manager::{EntityProperty, GeyserEntityPropertyManager};
pub use int_property::IntProperty as IntPropertyType;
pub use property_type::PropertyType;
pub use string_enum_property::StringEnumPropertyType;
pub use types::{
    BooleanProperty, EnumProperty, FloatEntityProperty, FloatProperty, IntEntityProperty,
    PropertyNbtValue, PropertyTypeId,
};
