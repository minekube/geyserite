//! Entity types and traits
//!
//! Ported from: org/geysermc/geyser/api/entity/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/entity

pub mod property;
pub mod custom;
pub mod data;
pub mod definition;

pub use property::{
    GeyserBooleanEntityProperty, GeyserEntityProperty, GeyserEnumEntityProperty,
    GeyserFloatEntityProperty, GeyserIntEntityProperty, GeyserStringEnumProperty,
};
pub use custom::{CustomEntityDefinition, CustomEntityDefinitionError};
pub use data::{geyser_entity_data_types, GeyserEntityDataType, GeyserListEntityDataType};
pub use data::types::{Hitbox, HitboxBuilder, Vector3f};
pub use definition::{GeyserEntityDefinition, JavaEntityType};
