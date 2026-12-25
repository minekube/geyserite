//! Light update data for Java protocol
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/LightUpdateData.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/level/LightUpdateData.java

use std::collections::HashSet;

/// Light update data sent with chunk data or as separate packet
#[derive(Debug, Clone, Default)]
pub struct LightUpdateData {
    /// Sections with sky light data
    pub sky_light_mask: HashSet<i64>,
    /// Sections with block light data
    pub block_light_mask: HashSet<i64>,
    /// Sections with empty sky light
    pub empty_sky_light_mask: HashSet<i64>,
    /// Sections with empty block light
    pub empty_block_light_mask: HashSet<i64>,
    /// Sky light data per section (2048 bytes each)
    pub sky_light: Vec<Vec<u8>>,
    /// Block light data per section (2048 bytes each)
    pub block_light: Vec<Vec<u8>>,
}

impl LightUpdateData {
    pub fn new(
        sky_light_mask: HashSet<i64>,
        block_light_mask: HashSet<i64>,
        empty_sky_light_mask: HashSet<i64>,
        empty_block_light_mask: HashSet<i64>,
        sky_light: Vec<Vec<u8>>,
        block_light: Vec<Vec<u8>>,
    ) -> Self {
        Self {
            sky_light_mask,
            block_light_mask,
            empty_sky_light_mask,
            empty_block_light_mask,
            sky_light,
            block_light,
        }
    }

    /// Create empty light data
    pub fn empty() -> Self {
        Self {
            sky_light_mask: HashSet::new(),
            block_light_mask: HashSet::new(),
            empty_sky_light_mask: HashSet::new(),
            empty_block_light_mask: HashSet::new(),
            sky_light: Vec::new(),
            block_light: Vec::new(),
        }
    }
}
