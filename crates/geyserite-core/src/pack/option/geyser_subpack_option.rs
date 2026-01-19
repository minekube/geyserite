//! Geyser subpack option implementation
//!
//! Ported from: org/geysermc/geyser/pack/option/GeyserSubpackOption.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/option/GeyserSubpackOption.java

use geyserite_api::pack::ResourcePack;

/// Geyser implementation of SubpackOption
///
/// Can be used to specify which subpack from a resource pack a player should load.
/// Available subpacks can be seen in a resource pack manifest via `manifest().subpacks()`.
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

    /// Validates that the pack contains a subpack with the configured name.
    ///
    /// # Arguments
    /// * `pack` - The resource pack to validate against
    ///
    /// # Returns
    /// * `Ok(())` if validation passes (empty names are allowed, or subpack exists)
    /// * `Err(String)` if no subpack with the given name is found
    pub fn validate(&self, pack: &dyn ResourcePack) -> Result<(), String> {
        // Allow empty subpack names - they're the same as "none"
        if self.subpack_name.is_empty() {
            return Ok(());
        }

        // Check if the pack has a subpack with this name
        if !pack.manifest().has_subpack(&self.subpack_name) {
            return Err(format!(
                "No subpack with the name {} found!",
                self.subpack_name
            ));
        }

        Ok(())
    }
}
