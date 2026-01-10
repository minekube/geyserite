//! Palette item for Bedrock protocol
//!
//! Ported from: org/geysermc/geyser/registry/type/PaletteItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/PaletteItem.java

/// Represents a palette item in the Bedrock protocol
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteItem {
    pub name: String,
    pub id: i32,
    pub version: i32,
    pub component_based: bool,
}

impl PaletteItem {
    /// Creates a new PaletteItem
    pub fn new(name: String, id: i32, version: i32, component_based: bool) -> Self {
        Self {
            name,
            id,
            version,
            component_based,
        }
    }
}
