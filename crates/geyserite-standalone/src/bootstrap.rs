//! Standalone bootstrap implementation
//!
//! Ported from: org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java

use std::path::PathBuf;

use async_trait::async_trait;
use tracing::{info, warn};

use geyserite_api::PlatformType;
use geyserite_core::config::GeyserConfig;
use geyserite_core::registry::loader::ResourcePackLoader;
use geyserite_core::registry::Registries;
use geyserite_core::text::MinecraftLocale;
use geyserite_core::{Geyser, GeyserBootstrap};

/// Standalone bootstrap implementation
pub struct StandaloneBootstrap {
    config: GeyserConfig,
    config_path: PathBuf,
}

impl StandaloneBootstrap {
    pub fn new(config: GeyserConfig, config_path: PathBuf) -> Self {
        Self {
            config,
            config_path,
        }
    }
}

#[async_trait]
impl GeyserBootstrap for StandaloneBootstrap {
    async fn on_geyser_initialize(&mut self) -> anyhow::Result<()> {
        info!("Initializing standalone bootstrap...");

        // Initialize the global Geyser instance
        Geyser::init(self.config.clone());

        // Java always loads the en_us Minecraft locale after its asset cache is ready, even when
        // the configured default locale differs. It is the translation fallback for every player.
        if let Err(error) = MinecraftLocale::ensure_en_us(&self.config_folder()) {
            warn!(%error, "Unable to initialize the en_us Minecraft locale cache");
        }

        // Standalone mirrors Geyser's startup loader: resource packs are discovered from the
        // config directory and then atomically made available to newly logging-in sessions.
        let packs = ResourcePackLoader::load(&self.config_folder().join("packs"));
        Registries::resource_packs().replace(packs);

        Ok(())
    }

    async fn on_geyser_enable(&mut self) -> anyhow::Result<()> {
        info!("Enabling Geyserite...");
        // In standalone mode, the actual network server initialization and connection
        // handling is performed by Geyser::start() which is called after this hook.
        // This lifecycle hook exists for platform-specific initialization that other
        // bootstraps (Spigot, BungeeCord, etc.) need for plugin/extension setup.
        // For standalone, there's nothing platform-specific to initialize here.
        Ok(())
    }

    async fn on_geyser_disable(&mut self) -> anyhow::Result<()> {
        info!("Disabling Geyserite...");
        ResourcePackLoader::clear();
        // In Java, this calls geyser.disable() which handles session cleanup.
        // The actual shutdown is coordinated by the caller - we just log here.
        // Other bootstraps use this hook for platform-specific shutdown tasks.
        Ok(())
    }

    async fn on_geyser_shutdown(&mut self) -> anyhow::Result<()> {
        info!("Shutting down standalone bootstrap...");
        // In Java, this calls geyser.shutdown() and System.exit(0).
        // The actual Geyser shutdown is coordinated by the caller.
        // Other bootstraps use this hook for final platform-specific cleanup.
        Ok(())
    }

    fn config(&self) -> &GeyserConfig {
        &self.config
    }

    fn platform_type(&self) -> PlatformType {
        PlatformType::Standalone
    }

    fn config_folder(&self) -> PathBuf {
        self.config_path
            .parent()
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
