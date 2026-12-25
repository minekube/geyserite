//! Entity types and traits
//!
//! Ported from: org/geysermc/geyser/api/entity/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/entity

pub mod custom;
pub mod data;
pub mod definition;
pub mod lookup;
pub mod property;
pub mod r#type;

pub use custom::{CustomEntityDefinition, CustomEntityDefinitionError};
pub use data::types::{Hitbox, HitboxBuilder, Vector2f, Vector3f};
pub use data::{
    geyser_entity_data_types, EntityDataContent, GeyserEntityDataType, GeyserEntityDataValue, GeyserListEntityDataType,
};
pub use definition::{
    entity_definition_of, install_entity_definition_provider, EntityDefinitionProvider,
    GeyserEntityDefinition, JavaEntityType,
};
pub use lookup::EntityData;
pub use property::{
    BatchPropertyUpdater, EntityPropertyUpdate,
    EntityPropertyDescriptor, EntityPropertyValue, GeyserBooleanEntityProperty,
    GeyserEntityProperty, GeyserEnumEntityProperty, GeyserFloatEntityProperty,
    GeyserIntEntityProperty, GeyserStringEnumProperty,
};
pub use r#type::{GeyserAvatarEntity, GeyserEntity, GeyserEntityExt, GeyserPlayerEntity};
