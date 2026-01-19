//! Resource pack options
//!
//! Ported from: org/geysermc/geyser/api/pack/option/
//! Ported from: org/geysermc/geyser/pack/option/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/pack/option
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/pack/option

use std::any::Any;

/// Resource pack option type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourcePackOptionType {
    Subpack,
    Priority,
    Fallback,
}

/// Base trait for resource pack options
///
/// Ported from: org/geysermc/geyser/api/pack/option/ResourcePackOption.java
pub trait ResourcePackOption: Send + Sync {
    /// Returns the option type
    fn option_type(&self) -> ResourcePackOptionType;

    /// Returns the value of the option as Any
    fn value_any(&self) -> &dyn Any;

    /// Validates this option for a specific pack
    fn validate(&self, pack: &dyn super::ResourcePack) -> Result<(), super::ResourcePackException>;
}

/// Priority option for resource packs
///
/// Allows specifying a pack priority that decides the order on how packs are sent to the client.
/// If two resource packs modify the same texture, the pack with the higher priority will override
/// the pack changes of the lower priority.
///
/// Ported from: org/geysermc/geyser/api/pack/option/PriorityOption.java
/// Ported from: org/geysermc/geyser/pack/option/GeyserPriorityOption.java
#[derive(Debug, Clone)]
pub struct PriorityOption {
    priority: i32,
}

impl PriorityOption {
    pub const HIGHEST: i32 = 100;
    pub const HIGH: i32 = 50;
    pub const NORMAL: i32 = 0;
    pub const LOW: i32 = -50;
    pub const LOWEST: i32 = -100;

    pub fn new(priority: i32) -> Result<Self, String> {
        if !(-100..=100).contains(&priority) {
            return Err("Priority must be between -100 and 100 inclusive!".to_string());
        }
        Ok(Self { priority })
    }

    pub fn value(&self) -> i32 {
        self.priority
    }
}

impl ResourcePackOption for PriorityOption {
    fn option_type(&self) -> ResourcePackOptionType {
        ResourcePackOptionType::Priority
    }

    fn value_any(&self) -> &dyn Any {
        &self.priority
    }

    fn validate(&self, _pack: &dyn super::ResourcePack) -> Result<(), super::ResourcePackException> {
        // Priority is validated in the constructor, and is valid for all packs
        // The range check (-100 to 100) is performed in new()
        if !(-100..=100).contains(&self.priority) {
            return Err(super::ResourcePackException::new(
                super::ResourcePackExceptionCause::InvalidPackOption,
                "Priority must be between -100 and 100 inclusive!".to_string(),
            ));
        }
        Ok(())
    }
}

/// Subpack option for resource packs
///
/// Can be used to specify which subpack from a resource pack a player should load.
/// Available subpacks can be seen in a resource pack manifest's subpacks collection.
///
/// Ported from: org/geysermc/geyser/api/pack/option/SubpackOption.java
/// Ported from: org/geysermc/geyser/pack/option/GeyserSubpackOption.java
#[derive(Debug, Clone)]
pub struct SubpackOption {
    subpack_name: String,
}

impl SubpackOption {
    pub fn named(subpack_name: String) -> Self {
        Self { subpack_name }
    }

    pub fn empty() -> Self {
        Self {
            subpack_name: String::new(),
        }
    }

    pub fn value(&self) -> &str {
        &self.subpack_name
    }
}

impl ResourcePackOption for SubpackOption {
    fn option_type(&self) -> ResourcePackOptionType {
        ResourcePackOptionType::Subpack
    }

    fn value_any(&self) -> &dyn Any {
        &self.subpack_name
    }

    fn validate(&self, pack: &dyn super::ResourcePack) -> Result<(), super::ResourcePackException> {
        // Allow empty subpack names - they're the same as "none"
        if self.subpack_name.is_empty() {
            return Ok(());
        }

        // Check if the pack has a subpack with the specified name
        // This requires the manifest to have subpacks() method
        let manifest = pack.manifest();
        if !manifest.has_subpack(&self.subpack_name) {
            return Err(super::ResourcePackException::new(
                super::ResourcePackExceptionCause::InvalidPackOption,
                format!("No subpack with the name {} found!", self.subpack_name),
            ));
        }

        Ok(())
    }
}

/// URL fallback option for resource packs
///
/// Can be used for resource packs created with the UrlPackCodec.
/// When a Bedrock client is unable to download a resource pack from a URL, Geyser will, by default,
/// serve the resource pack over raknet (as packs are served with the PathPackCodec).
/// This option can be used to disable that behavior, and disconnect the player instead.
///
/// Ported from: org/geysermc/geyser/api/pack/option/UrlFallbackOption.java
/// Ported from: org/geysermc/geyser/pack/option/GeyserUrlFallbackOption.java
#[derive(Debug, Clone)]
pub struct UrlFallbackOption {
    enabled: bool,
}

impl UrlFallbackOption {
    /// Create a URL fallback option with the specified enabled state
    pub fn fallback(enabled: bool) -> Self {
        Self { enabled }
    }

    /// Whether to fall back to serving packs over the raknet connection
    pub fn value(&self) -> bool {
        self.enabled
    }
}

/// Predefined URL fallback option constants
impl UrlFallbackOption {
    /// Enable fallback to raknet
    pub const TRUE: Self = Self { enabled: true };
    /// Disable fallback to raknet (disconnect player instead)
    pub const FALSE: Self = Self { enabled: false };
}

impl ResourcePackOption for UrlFallbackOption {
    fn option_type(&self) -> ResourcePackOptionType {
        ResourcePackOptionType::Fallback
    }

    fn value_any(&self) -> &dyn Any {
        &self.enabled
    }

    fn validate(&self, pack: &dyn super::ResourcePack) -> Result<(), super::ResourcePackException> {
        // UrlFallbackOption can only be set on resource packs created using the URL pack codec
        if !pack.codec().is_url_codec() {
            return Err(super::ResourcePackException::new(
                super::ResourcePackExceptionCause::InvalidPackOption,
                "The UrlFallbackOption cannot be set on resource packs not created using the url pack codec!".to_string(),
            ));
        }
        Ok(())
    }
}
