//! Skin-related types
//!
//! Ported from: org/geysermc/geyser/api/skin/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/skin

pub mod cape;
#[expect(clippy::module_inception, reason = "the package and the class of Java have the same name")]
pub mod skin;
pub mod skin_data;
pub mod skin_geometry;

pub use cape::*;
pub use skin::*;
pub use skin_data::*;
pub use skin_geometry::*;
