//! Geyserite API - Public traits and types
//!
//! Ported from: org/geysermc/geyser/api/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api

pub mod bedrock;
pub mod biome;
pub mod block;
pub mod command;
pub mod connection;
pub mod entity;
pub mod event;
pub mod extension;
pub mod form;
pub mod geyser_api;
pub mod item;
pub mod network;
pub mod pack;
pub mod permission;
pub mod predicate;
pub mod skin;
pub mod util;
pub mod waypoint;
#[cfg(test)]
mod test_support;

pub use bedrock::*;
pub use biome::custom::{
    CustomBiomeAppearance, CustomBiomeDefinition, CustomBiomeError, CustomBiomePrecipitation, CustomBiomePrecipitationType,
};
pub use command::*;
pub use connection::*;
pub use event::*;
pub use extension::*;
pub use form::*;
pub use geyser_api::*;
pub use network::*;
pub use pack::*;
pub use permission::*;
pub use predicate::*;
pub use skin::*;
pub use util::*;
pub use waypoint::*;

// Re-export block types explicitly to avoid ambiguous glob conflicts
// block::custom and item::custom both define a `custom` module
// block::custom::property and entity::property both define `property`
pub use block::custom::component::{
    BoxComponent, CustomBlockComponents, GeometryComponent, GeometryComponentBuilder,
    MaterialInstance, MaterialInstanceBuilder, PlacementConditions, TransformationComponent,
};
pub use block::custom::nonvanilla::{
    JavaBlockState, JavaBlockStateBuilder, JavaBoundingBox, NonVanillaCustomBlockData,
    NonVanillaCustomBlockDataBuilder,
};
pub use block::custom::property::{CustomBlockProperty, PropertyType, PropertyValue};
pub use block::custom::{
    component, custom_block_data, custom_block_permutation, nonvanilla, property as block_property,
    CustomBlockData, CustomBlockPermutation, CustomBlockState,
};

pub use entity::{
    geyser_entity_data_types, BatchPropertyUpdater, EntityData, EntityDataContent, EntityPropertyUpdate,
    GeyserAvatarEntity, GeyserEntityDataValue, GeyserEntityExt,
    entity_definition_of, install_entity_definition_provider, CustomEntityDefinition, CustomEntityDefinitionError,
    EntityDefinitionProvider, EntityPropertyDescriptor, EntityPropertyValue,
    GeyserBooleanEntityProperty, GeyserEntityDataType, GeyserEntityDefinition,
    GeyserEntity, GeyserPlayerEntity,
    GeyserEntityProperty, GeyserEnumEntityProperty, GeyserFloatEntityProperty,
    GeyserIntEntityProperty, GeyserListEntityDataType, GeyserStringEnumProperty, Hitbox,
    HitboxBuilder, JavaEntityType, Vector2f, Vector3f,
};

pub use item::custom::{
    CustomItemData, CustomItemDataBuilder, CustomItemOptions, CustomItemOptionsBuilder,
    CustomRenderOffsets, Hand, NonVanillaCustomItemData, NonVanillaCustomItemDataBuilder, Offset,
    OffsetXYZ,
};
pub use item::custom::v2::{
    add_component, custom_item_bedrock_options_builder, custom_item_definition_builder,
    install_custom_item_definition_provider, non_vanilla_custom_item_definition_builder,
    CustomItemBedrockOptions, CustomItemBedrockOptionsBuilder, CustomItemDefinition,
    CustomItemDefinitionBuilder, CustomItemDefinitionError, CustomItemDefinitionProvider,
    NonVanillaCustomItemDefinition, NonVanillaCustomItemDefinitionBuilder, OldCustomItem,
};
