//! Session caches
//!
//! Ported from: org/geysermc/geyser/session/cache/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session/cache

pub mod advancements;
pub mod block_break;
pub mod block_entity_cache;
pub mod book_edit;
pub mod boss_bar;
pub mod bundle_cache;
pub mod chunk_cache;
pub mod component_cache;
pub mod piston_cache;
pub mod effect_cache;
pub mod entity_cache;
pub mod form_cache;
pub mod geyser_camera_data;
pub mod input_cache;
pub mod item_frame_cache;
pub mod lodestone_cache;
pub mod preferences;
pub mod registry;
pub mod registry_cache;
pub mod scoreboard;
pub mod skull_cache;
pub mod structure_block;
pub mod tag_cache;
pub mod tags;
pub mod teleport_cache;
pub mod waypoint_cache;
pub mod vanilla_waypoint;
pub mod world_border;
pub mod world_cache;

pub use advancements::{
    AdvancementDisplayData, AdvancementType, AdvancementsCache, GeyserAdvancement,
};
pub use block_break::{BlockBreakHandler, BlockBreakStage, Direction as BlockBreakDirection};
pub use book_edit::{BookEditAction, BookEditCache, PendingBookEdit};
pub use boss_bar::{BossBar, BossBarCache};
pub use chunk_cache::{CachedChunk, ChunkCache, ChunkPosition, ChunkSection, AIR_BLOCK_STATE};
pub use component_cache::ComponentCache;
pub use effect_cache::EntityEffectCache;

// Re-export dialog types from the new dialog module for backward compatibility
pub use super::dialog::{Dialog, DialogManager};
pub use entity_cache::EntityCache;
pub use geyser_camera_data::GeyserCameraData;
pub use scoreboard::{
    CollisionRule, NameTagVisibility, Objective, ObjectiveRenderType, Score, Scoreboard,
    ScoreboardPosition, Team, UpdateType,
};
pub use structure_block::StructureBlockCache;
pub use tag_cache::{item_tags, registry as tag_registry, TagCache};
pub use teleport_cache::{TeleportCache, TeleportType};
pub use vanilla_waypoint::VanillaWaypointStyle;
pub use waypoint_cache::{WaypointCache, WaypointColor, WaypointOperation};
pub use preferences::{CooldownType, PreferencesCache};
pub use registry::{
    JavaRegistry, JavaRegistryKey, JavaRegistryProvider, RegistryEntryContext, RegistryLookup,
    RegistryCacheLookup, SimpleJavaRegistry, Tag,
};
pub use registry_cache::{
    chat_style, BiomeData, ChatDecoration, ChatDecorationParameter, ChatType, DamageType, DimensionType,
    JukeboxSong, RegistryCache, RegistryEntryData, RegistryUnit, TrimMaterial, TrimPattern,
};
pub use world_border::WorldBorder;
pub use world_cache::{Difficulty, WorldCache};
pub use skull_cache::{BlockPos, Skull, SkullCache};
pub use bundle_cache::{BundleCache, BundleData, BUNDLE_CONTAINER_ID};
pub use piston_cache::{Direction as PistonDirection, PistonAction, PistonCache, PistonState};
pub use lodestone_cache::{LodestoneCache, LodestonePos};
pub use form_cache::{FormCache, FormResponse, FormResponseHandler, FormType, FormValue};
pub use item_frame_cache::ItemFrameCache;
pub use block_entity_cache::BlockEntityCache;
pub use input_cache::{InputCache, InputInteractionModel, InputMode};

// Remaining caches to port from Java Geyser when needed:
// - InventoryCache (handled by open_inventory/player_inventory on GeyserSession)
// - StructureBlockCache (for structure block preview)
