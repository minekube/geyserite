//! Cape data
//!
//! Ported from: org/geysermc/geyser/session/auth/Cape.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/auth/Cape.java

/// Cape data for player capes
///
/// Ported from: org/geysermc/geyser/session/auth/Cape.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/auth/Cape.java
#[derive(Debug, Clone)]
pub struct Cape {
    pub id: String,
    pub texture_url: String,
}

impl Cape {
    pub fn new(id: String, texture_url: String) -> Self {
        Self { id, texture_url }
    }
}
