//! Standalone bootstrap implementation
//!
//! Ported from: org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java

use std::path::PathBuf;

use async_trait::async_trait;
use tracing::info;

use geyserite_api::PlatformType;
use geyserite_core::{Geyser, GeyserBootstrap};
use geyserite_core::config::GeyserConfig;

/// Standalone bootstrap implementation
pub struct StandaloneBootstrap {
    config: GeyserConfig,
    config_path: PathBuf,
}

impl StandaloneBootstrap {
    pub fn new(config: GeyserConfig, config_path: PathBuf) -> Self {
        Self { config, config_path }
    }
}

#[async_trait]
impl GeyserBootstrap for StandaloneBootstrap {
    async fn on_geyser_initialize(&mut self) -> anyhow::Result<()> {
        info!("Initializing standalone bootstrap...");

        // Initialize the global Geyser instance
        Geyser::init(self.config.clone());

        Ok(())
    }

    async fn on_geyser_enable(&mut self) -> anyhow::Result<()> {
        info!("Enabling Geyserite...");
        // Network server initialization and connection handling is done by Geyser::start()
        // This hook exists for platform-specific initialization (plugins, extensions)
        Ok(())
    }

    async fn on_geyser_disable(&mut self) -> anyhow::Result<()> {
        info!("Disabling Geyserite...");
        // Connection shutdown is handled by Geyser::shutdown()
        // This hook exists for platform-specific cleanup (plugins, extensions)
        Ok(())
    }

    async fn on_geyser_shutdown(&mut self) -> anyhow::Result<()> {
        info!("Shutting down standalone bootstrap...");
        // Resource cleanup is handled by Geyser::shutdown()
        // This hook exists for platform-specific cleanup (plugins, extensions)
        Ok(())
    }

    fn config(&self) -> &GeyserConfig {
        &self.config
    }

    fn platform_type(&self) -> PlatformType {
        PlatformType::Standalone
    }

    fn config_folder(&self) -> PathBuf {
        self.config_path.parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."))
    }

    fn get_resource(&self, name: &str) -> Result<Vec<u8>, String> {
        // Standalone mode reads resources from the filesystem relative to data folder
        let resource_path = self.config_folder().join("resources").join(name);
        std::fs::read(&resource_path)
            .map_err(|e| format!("Failed to read resource '{}': {}", name, e))
    }
}
