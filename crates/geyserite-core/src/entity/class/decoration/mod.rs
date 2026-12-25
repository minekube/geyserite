//! Entities that are not alive and don't fly

mod area_effect_cloud;
mod cushion;
mod display;
mod ender_crystal;
mod evoker_fangs;
mod interaction;
mod item_frame;
mod name_tag;
mod painting;
mod simple;
mod text_display;
mod tnt;

pub use area_effect_cloud::AreaEffectCloudEntity;
pub use cushion::CushionEntity;
pub use display::DisplayBaseEntity;
pub use ender_crystal::EnderCrystalEntity;
pub use evoker_fangs::EvokerFangsEntity;
pub use interaction::InteractionEntity;
pub use item_frame::{item_frame_at, ItemFrameEntity};
pub use name_tag::armor_stand_definition;
pub use painting::{HangingEntity, PaintingEntity};
pub use simple::{
    EnderEyeEntity, ExpOrbEntity, FallingBlockEntity, LeashKnotEntity, LightningEntity, OminousItemSpawnerEntity,
};
pub use text_display::TextDisplayEntity;
pub use tnt::TntEntity;
