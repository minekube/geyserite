//! Base registry loader trait
//!
//! Ported from: org/geysermc/geyser/registry/loader/RegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/RegistryLoader.java

/// Represents a registry loader
///
/// Generic parameters:
/// - `I`: the input to load the registry from (commonly a file path or similar)
/// - `O`: the output type returned by this loader
///
/// See NbtRegistryLoader as a good example of how this system works.
pub trait RegistryLoader<I, O> {
    /// Loads an output from the given input
    ///
    /// # Arguments
    /// * `input` - The input to load from
    ///
    /// # Returns
    /// The loaded output
    fn load(&self, input: I) -> O;
}

/// Helper function to apply a registry loader
pub fn load_registry<I, O, L: RegistryLoader<I, O>>(loader: &L, input: I) -> O {
    loader.load(input)
}
