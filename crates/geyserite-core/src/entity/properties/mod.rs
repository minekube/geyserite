//! Entity property types for Bedrock
//!
//! Ported from: org/geysermc/geyser/entity/properties/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/properties
//!
//! Also includes:
//! - org/geysermc/geyser/entity/properties/type/EnumProperty.java
//! - org/geysermc/geyser/entity/properties/type/PropertyType.java
//! - org/geysermc/geyser/entity/properties/type/IntProperty.java
//! - org/geysermc/geyser/entity/properties/type/FloatProperty.java
//! - org/geysermc/geyser/entity/properties/type/BooleanProperty.java

pub mod batch;
pub mod boolean_property;
pub mod enum_property;
pub mod float_property;
pub mod int_property;
pub mod property_type;
pub mod types;

pub use batch::{BatchPropertyUpdater, EntityPropertyId, PropertyUpdate, PropertyValue};
pub use boolean_property::BooleanPropertyType;
pub use enum_property::{EnumEntityProperty, EnumValues};
pub use float_property::FloatProperty as FloatPropertyType;
pub use int_property::IntProperty as IntPropertyType;
pub use property_type::PropertyType;
pub use types::{
    BooleanProperty, EnumProperty, FloatEntityProperty, FloatProperty, IntEntityProperty,
    PropertyNbtValue, PropertyTypeId,
};
