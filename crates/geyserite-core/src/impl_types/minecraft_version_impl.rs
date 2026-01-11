//! Minecraft version implementation
//!
//! Ported from: org/geysermc/geyser/impl/MinecraftVersionImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/impl/MinecraftVersionImpl.java

/// Minecraft version implementation
///
/// Ported from: org/geysermc/geyser/impl/MinecraftVersionImpl.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/impl/MinecraftVersionImpl.java
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MinecraftVersionImpl {
    pub version_string: String,
    pub protocol_version: i32,
}

impl MinecraftVersionImpl {
    pub fn new(version_string: String, protocol_version: i32) -> Self {
        Self {
            version_string,
            protocol_version,
        }
    }
}
