//! Ported from: org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java

use std::path::{Path, PathBuf};
use std::sync::Arc;

use geyserite_core::command::GeyserCommand;
use geyserite_core::config::{ConfigLoader, GeyserConfig};
use geyserite_core::GeyserBootstrap;
use tokio::sync::Notify;

use crate::arguments::Arguments;
use crate::geyser_standalone_logger::GeyserStandaloneLogger;
use crate::profiling;

pub struct GeyserStandaloneBootstrap {
    loader: ConfigLoader,
    logger: GeyserStandaloneLogger,
    stop: Arc<Notify>,
}

impl GeyserStandaloneBootstrap {
    pub fn new(arguments: &Arguments, logger: GeyserStandaloneLogger, stop: Arc<Notify>) -> Self {
        Self { loader: config_loader(arguments), logger, stop }
    }
}

impl GeyserBootstrap for GeyserStandaloneBootstrap {
    fn config_folder(&self) -> PathBuf {
        folder(self.loader.file())
    }

    fn load_config(&self) -> anyhow::Result<GeyserConfig> {
        Ok(self.loader.load()?)
    }

    fn set_debug(&self, debug: bool, nethernet: bool) {
        self.logger.set_debug(debug, nethernet);
    }

    fn release_memory(&self) {
        crate::allocator::release_freed_memory();
    }

    fn log_file(&self) -> Option<PathBuf> {
        self.logger.log_file()
    }

    fn commands(&self) -> Vec<GeyserCommand> {
        vec![profiling::command(self.config_folder().join("profiles"))]
    }

    fn stop(&self) {
        self.stop.notify_one();
    }
}

pub fn config_loader(arguments: &Arguments) -> ConfigLoader {
    ConfigLoader::new(&arguments.config)
        .environment(std::env::vars_os().filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?))))
        .arguments(arguments.overrides.iter().cloned())
}

/// The folder a file is in.
pub fn folder(file: &Path) -> PathBuf {
    match file.parent() {
        Some(folder) if folder != Path::new("") => folder.to_owned(),
        _ => PathBuf::from("."),
    }
}
