//! Resource pack options for configuring packs
//!
//! Ported from: org/geysermc/geyser/api/pack/option/ResourcePackOption.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/option/ResourcePackOption.java

/// Trait for options that can be applied to resource packs
///
/// Options configure behavior like subpacks, priority, and URL fallbacks.
///
/// Ported from: org/geysermc/geyser/api/pack/option/ResourcePackOption.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/option/ResourcePackOption.java
pub trait ResourcePackOption: Send + Sync {
    /// Get the type of this option
    fn option_type(&self) -> ResourcePackOptionType;
}

/// Types of resource pack options
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourcePackOptionType {
    /// Subpack selection option
    Subpack,
    /// Priority ordering option
    Priority,
    /// URL fallback option (for when local loading fails)
    Fallback,
}
