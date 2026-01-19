//! Resource pack options
//!
//! Ported from: org/geysermc/geyser/api/pack/option/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/pack/option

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
/// Ported from: org/geysermc/geyser/api/pack/option/PriorityOption.java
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
        // Priority is valid for all packs
        Ok(())
    }
}

/// Subpack option for resource packs
///
/// Ported from: org/geysermc/geyser/api/pack/option/SubpackOption.java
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

    fn validate(&self, _pack: &dyn super::ResourcePack) -> Result<(), super::ResourcePackException> {
        // TODO: Validate that the pack has subpacks
        Ok(())
    }
}

/// URL fallback option for resource packs
///
/// Ported from: org/geysermc/geyser/api/pack/option/UrlFallbackOption.java
#[derive(Debug, Clone)]
pub struct UrlFallbackOption {
    url: String,
}

impl UrlFallbackOption {
    pub fn new(url: String) -> Self {
        Self { url }
    }

    pub fn value(&self) -> &str {
        &self.url
    }
}

impl ResourcePackOption for UrlFallbackOption {
    fn option_type(&self) -> ResourcePackOptionType {
        ResourcePackOptionType::Fallback
    }

    fn value_any(&self) -> &dyn Any {
        &self.url
    }

    fn validate(&self, _pack: &dyn super::ResourcePack) -> Result<(), super::ResourcePackException> {
        // TODO: Validate URL format
        Ok(())
    }
}
