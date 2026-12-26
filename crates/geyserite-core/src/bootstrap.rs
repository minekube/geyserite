//! Ported from: org/geysermc/geyser/GeyserBootstrap.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserBootstrap.java

use std::path::PathBuf;

use crate::command::GeyserCommand;
use crate::config::GeyserConfig;

/// What runs Geyser: the standalone program, or a test.
pub trait GeyserBootstrap: Send + Sync {
    /// The folder with the packs, the extensions, the caches and everything else that is no config.
    fn config_folder(&self) -> PathBuf {
        PathBuf::from(".")
    }

    /// The folder with the Microsoft logins that are kept between restarts.
    fn saved_user_logins_folder(&self) -> PathBuf {
        self.config_folder()
    }

    /// Reads the config, on every reload.
    fn load_config(&self) -> anyhow::Result<GeyserConfig> {
        Ok(GeyserConfig::default())
    }

    /// Turns debug messages on or off, for everything or only for NetherNet.
    fn set_debug(&self, _debug: bool, _nethernet: bool) {}

    /// The file with the messages since the start, for a dump.
    fn log_file(&self) -> Option<PathBuf> {
        None
    }

    /// Gives memory back to the system that is free but still kept, because there is little left. Can take a while.
    fn release_memory(&self) {}

    /// Commands that only make sense for this program.
    fn commands(&self) -> Vec<GeyserCommand> {
        Vec::new()
    }

    /// Ends the program, for the stop command.
    fn stop(&self) {}
}
