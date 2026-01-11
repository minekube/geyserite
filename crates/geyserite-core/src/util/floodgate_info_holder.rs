//! Floodgate info holder
//!
//! Ported from: org/geysermc/geyser/util/FloodgateInfoHolder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/FloodgateInfoHolder.java

/// Floodgate info holder
///
/// Ported from: org/geysermc/geyser/util/FloodgateInfoHolder.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/FloodgateInfoHolder.java
#[derive(Debug, Clone)]
pub struct FloodgateInfoHolder {
    pub key: Vec<u8>,
    pub cipher: Option<String>,
}

impl FloodgateInfoHolder {
    pub fn new(key: Vec<u8>, cipher: Option<String>) -> Self {
        Self { key, cipher }
    }
}
