//! Skin management module
//!
//! Ported from: org/geysermc/geyser/skin/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/skin
//!
//! This module handles:
//! - Converting Bedrock skins to Java-compatible format
//! - Uploading skins to texture servers
//! - Skull caching for player heads
//! - Skin resolution from profiles
//! - Skull skin building for player head blocks

mod cache;
mod manager;
mod provider;
mod skull_skin;
mod texture;

pub use cache::{SkullCache, SkullData, CachedSkull};
pub use manager::{SkinManager, SkinUploadResult};
pub use provider::{SkinProvider, SkinProfile};
pub use skull_skin::{SkullSkinManager, SkullType, FallbackSkin, SKULL_GEOMETRY_NAME};
pub use texture::{SkinTexture, SkinGeometry, convert_bedrock_skin_to_java};
