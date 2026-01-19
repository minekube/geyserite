//! Extension manager trait and basic implementation
//!
//! Ported from: org/geysermc/geyser/api/extension/ExtensionManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/ExtensionManager.java

use super::description::ExtensionDescription;

/// Trait for managing Geyser extensions
///
/// Ported from: org/geysermc/geyser/api/extension/ExtensionManager.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/ExtensionManager.java
pub trait ExtensionManager: Send + Sync {
    /// Gets an extension description by the given ID
    fn extension(&self, id: &str) -> Option<&ExtensionDescription>;

    /// Enables the given extension
    fn enable(&mut self, id: &str);

    /// Disables the given extension
    fn disable(&mut self, id: &str);

    /// Gets all extension descriptions
    fn extensions(&self) -> Vec<&ExtensionDescription>;

    /// Registers an extension with its description
    fn register_extension(&mut self, id: String, description: ExtensionDescription);

    /// Unregisters an extension
    fn unregister_extension(&mut self, id: &str) -> Option<ExtensionDescription>;

    /// Get the number of loaded extensions
    fn extension_count(&self) -> usize;
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_extension_manager_trait_exists() {
        // Just a compile-time check that the trait exists
        fn _assert_trait<T: super::ExtensionManager>() {}
    }
}
