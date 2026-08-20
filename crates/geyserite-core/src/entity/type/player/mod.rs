//! Player entity types
//!
//! Ported from: org/geysermc/geyser/entity/type/player/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/player

pub mod avatar_entity;
pub mod mannequin_entity;
pub mod player_entity;

pub use avatar_entity::AvatarEntity;
pub use mannequin_entity::MannequinEntity;
pub use player_entity::PlayerEntity;
