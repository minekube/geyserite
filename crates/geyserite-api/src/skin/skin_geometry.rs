//! Skin geometry for custom player models
//!
//! Ported from: org/geysermc/geyser/api/skin/SkinGeometry.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/skin/SkinGeometry.java

use std::sync::LazyLock;

/// Represents the geometry of a skin
///
/// Ported from: org/geysermc/geyser/api/skin/SkinGeometry.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/skin/SkinGeometry.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinGeometry {
    /// The name of the geometry (JSON)
    pub geometry_name: String,
    /// The geometry data (JSON)
    pub geometry_data: String,
}

impl SkinGeometry {
    /// Create new skin geometry
    ///
    /// # Parameters
    /// - `geometry_name`: The name of the geometry (JSON)
    /// - `geometry_data`: The geometry data (JSON)
    pub fn new(geometry_name: String, geometry_data: String) -> Self {
        Self {
            geometry_name,
            geometry_data,
        }
    }

    /// Generate legacy geometry for a specific model type
    ///
    /// # Parameters
    /// - `is_slim`: If true, uses the slimmer Alex model, otherwise uses the Steve model
    ///
    /// # Returns
    /// The generic geometry object
    fn get_legacy(is_slim: bool) -> Self {
        let suffix = if is_slim { "Slim" } else { "" };
        Self::new(
            format!("{{\"geometry\" :{{\"default\" :\"geometry.humanoid.custom{suffix}\" }}}}"),
            String::new(),
        )
    }

    /// Wide (Steve) model geometry
    pub fn wide() -> &'static SkinGeometry {
        &WIDE
    }

    /// Slim (Alex) model geometry
    pub fn slim() -> &'static SkinGeometry {
        &SLIM
    }
}

/// Wide (Steve) model geometry constant
static WIDE: LazyLock<SkinGeometry> = LazyLock::new(|| SkinGeometry::get_legacy(false));

/// Slim (Alex) model geometry constant
static SLIM: LazyLock<SkinGeometry> = LazyLock::new(|| SkinGeometry::get_legacy(true));
