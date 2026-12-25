//! Level/world handling
//!
//! Ported from: org/geysermc/geyser/level/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/level

pub mod bedrock_dimension;
mod bedrock_map_icon;
pub mod block;
pub mod chunk;
pub mod effect_type;
pub mod firework_color;
pub mod fluid;
pub mod game_rule;
pub mod geyser_advancement;
pub mod geyser_world_manager;
pub mod java_dimension;
pub mod jukebox_song;
mod map_color;
pub mod painting_type;
pub mod physics;
pub mod world_manager;

pub use bedrock_dimension::BedrockDimension;
pub use bedrock_map_icon::bedrock_map_icon;
pub use effect_type::EffectType;
pub use block::{
    contains_water, get_slipperiness, get_water_height, get_water_level, is_waterlogged,
    DEFAULT_SLIPPERINESS, WATER_LEVEL_FULL, WATER_LEVEL_MAX, WATER_LEVEL_NONE,
};
pub use chunk::{BlockStorage, GeyserChunkSection};
pub use game_rule::{
    build_gamerule_menu, handle_update, GameRule, GameRuleCategory, GameRuleMenu, GameRuleType,
};
pub use geyser_world_manager::GeyserWorldManager;
pub use java_dimension::JavaDimension;
pub use jukebox_song::JukeboxSong;
pub use map_color::map_color_to_abgr;
pub use physics::{BoundingBox, CollisionManager};
pub use firework_color::FireworkColor;
pub use fluid::Fluid;
pub use geyser_advancement::{AdvancementFrameType, GeyserAdvancement};
pub use painting_type::PaintingType;
pub use world_manager::{Difficulty, GameMode, WorldManager, WorldManagerExt};
