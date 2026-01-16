//! Custom block data API
//!
//! Ported from: org/geysermc/geyser/api/block/custom/CustomBlockData.java
//! and org/geysermc/geyser/api/block/custom/CustomBlockState.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom

/// Custom block data stub
///
/// TODO: Port from CustomBlockData.java when custom block system is complete
#[derive(Debug, Clone)]
pub struct CustomBlockData {
    /// Block identifier
    pub identifier: String,
}

impl CustomBlockData {
    /// Create a new custom block data
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
        }
    }
}

/// Custom block state stub
///
/// TODO: Port from CustomBlockState.java when custom block system is complete
#[derive(Debug, Clone)]
pub struct CustomBlockState {
    /// Block identifier
    pub identifier: String,
}

impl CustomBlockState {
    /// Create a new custom block state
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
        }
    }
}
