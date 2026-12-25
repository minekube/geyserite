//! Standalone bootstrap implementation
//!
//! Ported from: org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java

use std::path::PathBuf;

use async_trait::async_trait;
use tracing::{info, warn};

use geyserite_api::{AuthType, PlatformType};
use geyserite_core::config::GeyserConfig;
use geyserite_core::registry::loader::ResourcePackLoader;
use geyserite_core::registry::populator::custom_skull;
use geyserite_core::registry::Registries;
use geyserite_core::text::{GeyserLocale, MinecraftLocale};
use geyserite_core::util::asset_utils::prepare_locales;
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
        geyserite_core::geyser_impl::set_config_folder(self.config_folder());

        // Gate and Floodgate share a raw AES key (16, 24, or 32 bytes). Resolve a relative configured
        // path against the standalone config directory and fail before accepting any
        // player if Floodgate has been selected with an unusable key. Errors are
        // intentionally sanitized so neither key material nor local paths are logged.
        let floodgate_cipher = if self.config.remote.auth_type == AuthType::Floodgate {
            let configured = PathBuf::from(&self.config.advanced.floodgate_key_file);
            let key_path = if configured.is_absolute() {
                configured
            } else {
                self.config_folder().join(configured)
            };
            let key = std::fs::read(&key_path)
                .map_err(|_| anyhow::anyhow!("Floodgate key could not be loaded"))?;
            let cipher = geyserite_core::util::floodgate::FloodgateCipher::new(&key)
                .map_err(|_| anyhow::anyhow!("Floodgate key is invalid"))?;
            Some(cipher)
        } else {
            None
        };
        if self.config.advanced.java.use_haproxy_protocol {
            let remote: std::net::SocketAddr = format!("{}:{}", self.config.remote.address, self.config.remote.port)
                .parse().map_err(|_| anyhow::anyhow!("Invalid remote server address"))?;
            if !remote.ip().is_loopback() {
                return Err(anyhow::anyhow!("HAProxy protocol requires a loopback Gate backend"));
            }
        }
        Geyser::init(self.config.clone(), floodgate_cipher).set_config_folder(self.config_folder());

        GeyserLocale::init(&self.config.default_locale);

        // Java always loads the en_us Minecraft locale after its asset cache is ready, even when
        // the configured default locale differs. It is the translation fallback for every player.
        if let Err(error) = MinecraftLocale::ensure_en_us(&self.config_folder()) {
            warn!(%error, "Unable to initialize the en_us Minecraft locale cache");
        }

        let config_folder = self.config_folder();
        tokio::spawn(async move {
            if let Err(error) = prepare_locales(&config_folder).await {
                warn!(%error, "Unable to download the Minecraft translations");
            }
        });

        // Both the blocks and the resource pack of them depend on it
        custom_skull::populate(Geyser::instance()).await;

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
