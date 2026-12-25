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
//!
//! ## Dead-code removal (2026-08-20)
//!
//! This module used to also declare ~64 species-specific entity files (a
//! `factory.rs`-based `EntityFactory` plus per-mob types like `IronGolemEntity`,
//! `BatEntity`, `ZombieEntity`, etc.) mirroring Java's OOP class hierarchy - roughly
//! 70% of this module's lines. A workspace-wide audit confirmed all of it was fully
//! unreachable: the real live entity-spawn path
//! (`translator::protocol::java::add_entity::JavaAddEntityTranslator`) spawns every
//! Java entity as one generic `CachedEntityWithType` keyed off `ENTITY_DEFINITIONS`,
//! never through `EntityFactory` (which had zero implementors and zero callers) or
//! any of the species-specific types. Deleted outright rather than left
//! undeclared-but-present, since the volume (~26,600 lines) made "kept on disk for
//! reference" not worth the maintenance-confusion risk documented types like this
//! carry (a future contributor could plausibly "fix" `IronGolemEntity` and see zero
//! behavior change, since nothing ever called it).
//!
//! `vehicle/`, `type/` (raw-identifier `r#type`), `attribute/`, `api/`, and `spawn/`
//! were deleted for the same reason - each was reachable only from the dead code
//! above, not from any live entry point. `properties/`'s 7 submodules NOT
//! re-exported below were not verified with the same rigor and were deliberately
//! left untouched rather than guessed at.

pub mod base;
pub mod api_view;
pub mod bedrock_definition;
pub mod boat;
pub mod data_manager;
pub mod definitions;
pub mod interaction;
pub mod item_frame;
pub mod living;
pub mod metadata;
pub mod painting;
pub mod player;
pub mod pose;
pub mod properties;
pub mod riding;
mod session_player;
pub mod skull;
pub mod spectate;
pub mod variant;
pub mod vehicle;

pub use base::{
    apply_initial_team_nametag, degrees_to_bedrock_rotation,
    refresh_nametag_after_passengers_change, send_dirty_entity_data, Entity, EntityBase,
    EntityFlag, NametagContext, OwnedNametagContext, Vec3f,
};
pub use api_view::EntityApiView;
pub use bedrock_definition::{
    BedrockEntityDefinition, BedrockEntityDefinitionRegistry, DefinitionRegistrationError,
};
pub use data_manager::{EntityDataManagerError, GeyserEntityDataManager};
pub use definitions::{EntityDefinition, EntityDefinitions, JavaEntityType, ENTITY_DEFINITIONS};
pub use item_frame::{is_item_frame, BlockPos as ItemFrameBlockPos, HeldItem, ItemFrameEntity};
pub use living::{BedrockAttribute, EquipmentSlot, GeyserAttributeType, LivingEntity};
pub use metadata::{EntityMetadataRegistry, ENTITY_METADATA_REGISTRY};
pub use painting::{painting_types, HangingDirection, PaintingEntity, PaintingType};
pub use player::{AttributeData, AttributeType, PlayerEntity, SessionPlayerEntity, PLAYER_OFFSET};
pub use pose::Pose;
pub use skull::{SkullPlacement, SkullPlayerEntity, WallDirection};
