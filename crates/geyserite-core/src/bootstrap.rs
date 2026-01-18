//! Bootstrap trait for platform-specific initialization
//!
//! Ported from: org/geysermc/geyser/GeyserBootstrap.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserBootstrap.java

use std::path::PathBuf;

use async_trait::async_trait;
use geyserite_api::{PlatformType, BedrockListener, RemoteServer};

use crate::config::GeyserConfig;

/// Bootstrap trait that must be implemented by each platform (standalone, plugin, etc.)
///
/// This provides platform-specific functionality while allowing the core to remain
/// platform-agnostic.
#[async_trait]
pub trait GeyserBootstrap: Send + Sync {
    /// Called when Geyser is first loaded
    async fn on_geyser_initialize(&mut self) -> anyhow::Result<()>;

    /// Called when Geyser is enabled and ready to accept connections
    async fn on_geyser_enable(&mut self) -> anyhow::Result<()>;

    /// Called when Geyser is being disabled (e.g., for reload)
    async fn on_geyser_disable(&mut self) -> anyhow::Result<()>;

    /// Called when Geyser is shutting down completely
    async fn on_geyser_shutdown(&mut self) -> anyhow::Result<()>;

    /// Returns the configuration for this Geyser instance
    fn config(&self) -> &GeyserConfig;

    /// Returns the platform type
    fn platform_type(&self) -> PlatformType;

    /// Returns the configuration folder path
    fn config_folder(&self) -> PathBuf;

    /// Returns the Bedrock listener configuration
    fn bedrock_listener(&self) -> &BedrockListener {
        &self.config().bedrock
    }

    /// Returns the remote Java server configuration
    fn remote_server(&self) -> &RemoteServer {
        &self.config().remote
    }

    /// Returns whether debug mode is enabled
    fn is_debug_mode(&self) -> bool {
        self.config().debug_mode
    }

    /// Gets a resource from the bootstrap's resources (e.g., embedded files)
    fn get_resource(&self, name: &str) -> Result<Vec<u8>, String>;
}
