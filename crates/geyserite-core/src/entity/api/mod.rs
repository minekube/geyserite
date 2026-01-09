//! Entity API types
//!
//! Ported from: org/geysermc/geyser/api/entity/type/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/entity/type

pub mod entity_data;
pub mod geyser_entity;

pub use entity_data::{EntityData, EntityDataImpl};
pub use geyser_entity::{GeyserEntity, GeyserEntityProperty, GeyserPlayerEntity, Vector3f};
