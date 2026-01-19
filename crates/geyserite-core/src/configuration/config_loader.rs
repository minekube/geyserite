//! Configuration loader
//!
//! Ported from: org/geysermc/geyser/configuration/ConfigLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/configuration/ConfigLoader.java
//!
//! Provides the ConfigLoader trait for loading configuration files.
//! The actual config loading uses serde_yaml in GeyserConfig.

use std::path::Path;

/// Configuration loader interface
pub trait ConfigLoader {
    /// Load configuration from a file
    fn load(&self, path: &Path) -> Result<(), ConfigError>;
}

/// Configuration loading errors
#[derive(Debug)]
pub enum ConfigError {
    /// IO error reading config file
    Io(std::io::Error),
    /// Parse error in config format
    Parse(String),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Io(e) => write!(f, "IO error: {}", e),
            ConfigError::Parse(s) => write!(f, "Parse error: {}", s),
        }
    }
}

impl std::error::Error for ConfigError {}

impl From<std::io::Error> for ConfigError {
    fn from(e: std::io::Error) -> Self {
        ConfigError::Io(e)
    }
}
