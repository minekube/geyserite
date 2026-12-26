//! What code without a session needs of Geyser. Tests run it without starting Geyser, and get the
//! default config and the working directory then.
//!
//! Ported from: org/geysermc/geyser/GeyserImpl.java

use std::path::PathBuf;
use std::sync::Arc;

use crate::config::GeyserConfig;
use crate::event::GeyserEventBus;
use crate::geyser_logger::GeyserLogger;
use crate::Geyser;

pub struct GeyserImpl;

impl GeyserImpl {
    pub fn instance() -> &'static GeyserImpl {
        &GeyserImpl
    }

    pub fn logger(&self) -> &'static GeyserLogger {
        &GeyserLogger
    }

    pub fn event_bus(&self) -> &'static GeyserEventBus {
        Geyser::instance().event_bus()
    }

    pub fn config(&self) -> Arc<GeyserConfig> {
        Geyser::try_instance().map_or_else(Arc::default, Geyser::config)
    }

    /// The folder with the packs, the extensions, the caches and everything else that is no config.
    pub fn config_folder(&self) -> PathBuf {
        Geyser::try_instance().map_or_else(|| PathBuf::from("."), |geyser| geyser.config_folder().to_owned())
    }
}
