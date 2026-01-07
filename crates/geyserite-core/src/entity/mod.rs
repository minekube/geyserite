//! Entity system - defines all entity types
//!
//! Ported from: org/geysermc/geyser/entity/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity
//!
//! Uses composition instead of Java's inheritance hierarchy.
//! Each entity type contains an EntityBase and implements the Entity trait.
//!
//! ## Architecture
//!
//! ```text
//! Entity trait
//!   ├── base() -> &EntityBase  (common fields)
//!   ├── entity_id(), geyser_id(), position(), etc.
//!   └── bedrock_entity_type()
//!
//! EntityBase struct
//!   ├── entity_id, geyser_id, uuid
//!   ├── position, motion, rotation
//!   └── valid, on_ground, nametag, silent
//!
//! SessionPlayerEntity
//!   ├── base: EntityBase
//!   ├── attributes (health, hunger, etc.)
//!   └── player-specific state
//!
//! EntityDefinitions (static registry)
//!   └── Maps JavaEntityType → Bedrock identifier, dimensions
//! ```

pub mod base;
pub mod definitions;
pub mod living;
pub mod player;
pub mod skull;

pub use base::{degrees_to_bedrock_rotation, Entity, EntityBase, EntityFlag, Vec3f};
pub use definitions::{EntityDefinition, EntityDefinitions, JavaEntityType, ENTITY_DEFINITIONS};
pub use living::{
    BedrockAttribute, EquipmentSlot, GeyserAttributeType, LivingEntity,
};
pub use player::{AttributeData, AttributeType, PlayerEntity, SessionPlayerEntity, PLAYER_OFFSET};
pub use skull::{SkullPlacement, SkullPlayerEntity, WallDirection};

// TODO: Implement more entity types as needed:
// mod mob;         // MobEntity - AI-controlled entities
// mod item;        // ItemEntity - dropped items
// mod projectile;  // Arrow, fireball, etc.
// mod vehicle;     // Boat, minecart, etc.
