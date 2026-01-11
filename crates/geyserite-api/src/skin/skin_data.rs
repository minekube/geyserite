//! Complete skin data package
//!
//! Ported from: org/geysermc/geyser/api/skin/SkinData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/skin/SkinData.java

use super::{Cape, Skin, SkinGeometry};

/// Represents a full package of skin, cape, and geometry
///
/// Ported from: org/geysermc/geyser/api/skin/SkinData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/skin/SkinData.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinData {
    /// The player's skin
    pub skin: Skin,
    /// The player's cape
    pub cape: Cape,
    /// The player's skin geometry
    pub geometry: SkinGeometry,
}

impl SkinData {
    /// Create new skin data
    ///
    /// # Parameters
    /// - `skin`: The player's skin
    /// - `cape`: The player's cape
    /// - `geometry`: The player's skin geometry
    pub fn new(skin: Skin, cape: Cape, geometry: SkinGeometry) -> Self {
        Self {
            skin,
            cape,
            geometry,
        }
    }
}
