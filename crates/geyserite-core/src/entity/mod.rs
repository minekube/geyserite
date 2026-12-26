//! All entities of a session
//!
//! `vanilla_entities` is the table of all types, and tells for each what its metadata means. How a
//! type behaves is in its class in `class`. Every entity has an `EntityBase` with the state that
//! all have, and is known by the trait `Entity`.

pub mod base;
pub mod api_view;
pub mod bedrock_definition;
pub mod class;
pub mod data_behavior;
pub mod data_manager;
pub mod definitions;
pub mod living;
pub mod metadata;
mod network_entity;
pub mod player;
mod player_listing;
pub mod pose;
pub mod riding;
mod session_attributes;
pub(crate) mod session_player;
pub mod skull;
pub mod spectate;
mod vanilla_entities;
pub mod vehicle;
#[cfg(test)]
mod attribute_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tower_tests;

pub use base::{
    degrees_to_bedrock_rotation,
    refresh_nametag_after_passengers_change, send_dirty_entity_data, send_dirty_entity_properties, Entity, EntityBase,
    EntityFlag, NametagContext, OwnedNametagContext, Vec3f,
};
pub use api_view::EntityApiView;
pub use bedrock_definition::{
    BedrockEntityDefinition, BedrockEntityDefinitionRegistry, DefinitionRegistrationError,
};
pub use data_manager::{EntityDataManagerError, GeyserEntityDataManager};
pub use definitions::{EntityDefinition, EntityDefinitions, JavaEntityType, ENTITY_DEFINITIONS};
pub use living::{BedrockAttribute, EquipmentSlot, GeyserAttributeType};
pub use network_entity::{vanilla_definition, NetworkEntity, SpawnContext};
pub use player::{PlayerEntity, SessionPlayerEntity, PLAYER_OFFSET};
pub use player_listing::PlayerListing;
pub use pose::Pose;
pub use skull::SkullPlayerEntity;
pub use vanilla_entities::BORDER_COLLISION;
