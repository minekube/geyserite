//! Resource pack options
//!
//! Ported from: org/geysermc/geyser/api/pack/option/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/pack/option

/// Resource pack option type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourcePackOptionType {
    Subpack,
    Priority,
    Fallback,
}

/// Base trait for resource pack options
///
/// Ported from: org/geysermc/geyser/api/pack/option/ResourcePackOption.java
pub trait ResourcePackOption<T> {
    /// Returns the option type
    fn option_type(&self) -> ResourcePackOptionType;

    /// Returns the value of the option
    fn value(&self) -> &T;

    /// Validates this option for a specific pack
    fn validate(&self, pack: &dyn std::any::Any) -> Result<(), String>;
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

    pub fn priority(priority: i32) -> Result<Self, String> {
        if priority < -100 || priority > 100 {
            return Err("Priority must be between -100 and 100 inclusive!".to_string());
        }
        Ok(Self { priority })
    }
}

impl ResourcePackOption<i32> for PriorityOption {
    fn option_type(&self) -> ResourcePackOptionType {
        ResourcePackOptionType::Priority
    }

    fn value(&self) -> &i32 {
        &self.priority
    }

    fn validate(&self, _pack: &dyn std::any::Any) -> Result<(), String> {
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
}

impl ResourcePackOption<String> for SubpackOption {
    fn option_type(&self) -> ResourcePackOptionType {
        ResourcePackOptionType::Subpack
    }

    fn value(&self) -> &String {
        &self.subpack_name
    }

    fn validate(&self, _pack: &dyn std::any::Any) -> Result<(), String> {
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
    pub fn url(url: String) -> Self {
        Self { url }
    }
}

impl ResourcePackOption<String> for UrlFallbackOption {
    fn option_type(&self) -> ResourcePackOptionType {
        ResourcePackOptionType::Fallback
    }

    fn value(&self) -> &String {
        &self.url
    }

    fn validate(&self, _pack: &dyn std::any::Any) -> Result<(), String> {
        // TODO: Validate URL format
        Ok(())
    }
}
