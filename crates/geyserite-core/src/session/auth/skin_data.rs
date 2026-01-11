//! Skin data
//!
//! Ported from: org/geysermc/geyser/session/auth/SkinData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/auth/SkinData.java

/// Skin data for player skins
///
/// Ported from: org/geysermc/geyser/session/auth/SkinData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/auth/SkinData.java
#[derive(Debug, Clone)]
pub struct SkinData {
    pub skin_id: String,
    pub skin_resource_patch: String,
    pub skin_data: Vec<u8>,
    pub cape_id: String,
    pub cape_data: Vec<u8>,
    pub geometry_name: String,
    pub geometry_data: String,
}

impl SkinData {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        skin_id: String,
        skin_resource_patch: String,
        skin_data: Vec<u8>,
        cape_id: String,
        cape_data: Vec<u8>,
        geometry_name: String,
        geometry_data: String,
    ) -> Self {
        Self {
            skin_id,
            skin_resource_patch,
            skin_data,
            cape_id,
            cape_data,
            geometry_name,
            geometry_data,
        }
    }
}
