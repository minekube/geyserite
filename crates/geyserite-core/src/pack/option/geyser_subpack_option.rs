//! Geyser subpack option implementation
//!
//! Ported from: org/geysermc/geyser/pack/option/GeyserSubpackOption.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/option/GeyserSubpackOption.java

/// Geyser implementation of SubpackOption
#[derive(Debug, Clone)]
pub struct GeyserSubpackOption {
    subpack_name: String,
}

impl GeyserSubpackOption {
    pub fn new(subpack_name: String) -> Self {
        Self { subpack_name }
    }

    pub fn subpack_name(&self) -> &str {
        &self.subpack_name
    }

    pub fn validate(&self) -> Result<(), String> {
        // Allow empty subpack names - they're the same as "none"
        if self.subpack_name.is_empty() {
            return Ok(());
        }

        // TODO: Validate that the pack has a subpack with this name
        // This requires access to ResourcePack.manifest().subpacks()
        Ok(())
    }
}
