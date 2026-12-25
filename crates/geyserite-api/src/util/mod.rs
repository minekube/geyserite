//! Utility types
//!
//! Ported from:
//! - org/geysermc/geyser/api/util/Identifier.java
//! - org/geysermc/geyser/api/util/PlatformType.java
//! - org/geysermc/geyser/api/util/MinecraftVersion.java
//! - org/geysermc/geyser/api/util/TriState.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/util

pub mod client;
pub mod creative_category;
pub mod generic_builder;
pub mod geyser_provided;
pub mod holders;
pub mod identifier;

pub use client::{BedrockPlatform, InputMode, UiProfile};
pub use creative_category::CreativeCategory;
pub use generic_builder::GenericBuilder;
pub use geyser_provided::GeyserProvided;
pub use holders::{Holders, HoldersBuildError, HoldersBuilder};
pub use identifier::{Identifier, IdentifierError, DEFAULT_NAMESPACE};

/// Platform type for Geyser deployment
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformType {
    /// Standalone JAR/binary
    Standalone,
    /// Spigot/Paper plugin
    Spigot,
    /// BungeeCord plugin
    BungeeCord,
    /// Velocity plugin
    Velocity,
    /// Fabric mod
    Fabric,
    /// NeoForge mod
    NeoForge,
    /// ViaProxy plugin
    ViaProxy,
}

impl PlatformType {
    /// What the platform calls itself
    pub fn platform_name(self) -> &'static str {
        match self {
            Self::Standalone => "Standalone",
            Self::Spigot => "Spigot",
            Self::BungeeCord => "BungeeCord",
            Self::Velocity => "Velocity",
            Self::Fabric => "Fabric",
            Self::NeoForge => "NeoForge",
            Self::ViaProxy => "ViaProxy",
        }
    }
}

/// Minecraft version information
#[derive(Debug, Clone)]
pub struct MinecraftVersion {
    /// Protocol version number
    pub protocol_version: i32,
    /// Human-readable version string (e.g., "1.21.50")
    pub version_string: String,
}

impl MinecraftVersion {
    pub fn new(protocol_version: i32, version_string: impl Into<String>) -> Self {
        Self {
            protocol_version,
            version_string: version_string.into(),
        }
    }
}

/// Represents a tri-state boolean (true, false, or not set)
///
/// This is a way to represent a boolean, but with a non-set value added.
/// Inspired by adventure's TriState.
///
/// Ported from: org/geysermc/geyser/api/util/TriState.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/util/TriState.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TriState {
    /// Describes a value that is not set, null, or not present
    #[default]
    NotSet,
    /// Describes a true value
    True,
    /// Describes a false value
    False,
}

impl TriState {
    /// Converts the TriState to an Option<bool>
    ///
    /// Returns None for NotSet, Some(true) for True, Some(false) for False
    pub fn to_bool(self) -> Option<bool> {
        match self {
            TriState::True => Some(true),
            TriState::False => Some(false),
            TriState::NotSet => None,
        }
    }

    /// Creates a TriState from an Option<bool>
    pub fn from_option(value: Option<bool>) -> Self {
        match value {
            Some(true) => TriState::True,
            Some(false) => TriState::False,
            None => TriState::NotSet,
        }
    }

    /// Creates a TriState from a primitive bool
    pub fn from_bool(value: bool) -> Self {
        if value {
            TriState::True
        } else {
            TriState::False
        }
    }
}

impl From<bool> for TriState {
    fn from(value: bool) -> Self {
        TriState::from_bool(value)
    }
}

impl From<Option<bool>> for TriState {
    fn from(value: Option<bool>) -> Self {
        TriState::from_option(value)
    }
}
