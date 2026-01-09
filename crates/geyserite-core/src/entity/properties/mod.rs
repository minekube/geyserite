//! Entity property types for Bedrock
//!
//! Ported from: org/geysermc/geyser/entity/properties/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/properties

pub mod batch;
pub mod types;

pub use batch::{BatchPropertyUpdater, EntityPropertyId, PropertyUpdate, PropertyValue};
pub use types::{
    BooleanProperty, EnumProperty, FloatEntityProperty, FloatProperty, IntEntityProperty,
    PropertyNbtValue, PropertyTypeId,
};
