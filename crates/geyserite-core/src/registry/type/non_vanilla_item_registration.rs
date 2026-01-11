//! Non-vanilla item registration
//!
//! Ported from: org/geysermc/geyser/registry/type/NonVanillaItemRegistration.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/NonVanillaItemRegistration.java

/// Non-vanilla item registration
///
/// Ported from: org/geysermc/geyser/registry/type/NonVanillaItemRegistration.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/NonVanillaItemRegistration.java
#[derive(Debug, Clone)]
pub struct NonVanillaItemRegistration {
    pub java_identifier: String,
    pub bedrock_identifier: String,
}

impl NonVanillaItemRegistration {
    pub fn new(java_identifier: String, bedrock_identifier: String) -> Self {
        Self {
            java_identifier,
            bedrock_identifier,
        }
    }
}
