//! Entity property types for Bedrock
//!
//! Ported from: org/geysermc/geyser/entity/properties/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/properties
//!
//! Also includes:
//! - org/geysermc/geyser/entity/properties/type/EnumProperty.java

pub mod batch;
pub mod enum_property;
pub mod types;

pub use batch::{BatchPropertyUpdater, EntityPropertyId, PropertyUpdate, PropertyValue};
pub use enum_property::{EnumEntityProperty, EnumValues};
pub use types::{
    BooleanProperty, EnumProperty, FloatEntityProperty, FloatProperty, IntEntityProperty,
    PropertyNbtValue, PropertyTypeId,
};
