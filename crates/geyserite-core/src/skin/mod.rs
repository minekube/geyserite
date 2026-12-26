//! What players and player heads look like
//!
//! Ported from: org/geysermc/geyser/skin/

pub mod avatar;
pub mod converted_skin;
pub mod fake_head_provider;
pub mod manager;
pub(crate) mod provided;
pub mod picture;
pub mod provider;
pub mod skull_skin;
pub mod texture_url_checker;
pub mod textures;
pub mod types;
pub mod uploader;
pub(crate) mod web;

pub use avatar::Avatar;
pub use converted_skin::ConvertedSkin;
pub use textures::{Texture, Textures};
pub use types::{Cape, GameProfileData, Skin, SkinData, SkinGeometry};
