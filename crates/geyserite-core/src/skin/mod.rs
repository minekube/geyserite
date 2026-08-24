//! Skin handling and management
//!
//! Ported from: org/geysermc/geyser/skin/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/skin
//!
//! This module handles:
//! - Skin/cape data types and caching
//! - Downloading and processing Java player skins
//! - Converting between Java and Bedrock skin formats
//! - Building Bedrock skin packets

pub mod cache;
pub mod cape;
pub mod fake_head_provider;
pub mod manager;
pub mod provided;
pub mod provider;
pub mod skull_skin;
pub mod texture;
pub mod texture_url_checker;
pub mod types;
pub mod uploader;

pub use cape::ApiCape;
pub use fake_head_provider::{fake_head_provider, FakeHeadEntity, FakeHeadProvider};
pub use types::{Cape, Skin, SkinData, SkinGeometry, SkinAndCape, GameProfileData};
pub use provider::SkinProvider;
pub use manager::SkinManager;
pub use provided::ProvidedSkins;
