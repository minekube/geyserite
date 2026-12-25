//! The skin of a Bedrock player, as Java players can see it
//!
//! Ported from: org/geysermc/geyser/skin/ConvertedSkin.java

use serde::Deserialize;

/// A `textures` property that Mojang has signed
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ConvertedSkin {
    pub value: String,
    pub signature: String,
}

impl ConvertedSkin {
    /// The plugin message that gives this skin to Floodgate
    pub fn to_floodgate_payload(&self) -> Vec<u8> {
        format!("{}\0{}", self.value, self.signature).into_bytes()
    }
}
