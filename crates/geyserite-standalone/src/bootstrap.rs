//! Ported from: org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;
use geyserite_core::command::GeyserCommand;
use geyserite_core::config::{ConfigLoader, GeyserConfig};
use geyserite_core::text::GeyserLocale;
use geyserite_core::GeyserBootstrap;
use tokio::sync::Notify;
use tracing::{error, info, warn};

use crate::arguments::Arguments;
use crate::geyser_standalone_logger::GeyserStandaloneLogger;
use crate::profiling;

/// Where everything but the config and the saved logins is: the folder that Geyser is started in.
pub const FOLDER: &str = ".";
/// What people put there, or would miss.
const DATA: [&str; 8] = [
    "nethernet",
    "packs",
    "extensions",
    "custom_mappings",
    "custom-skulls.yml",
    "permissions.yml",
    "languages",
    "key.pem",
];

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
        FOLDER.into()
    }

    fn saved_user_logins_folder(&self) -> PathBuf {
        folder(self.loader.file())
    }

    fn load_config(&self) -> anyhow::Result<GeyserConfig> {
        self.loader.load().with_context(failed)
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

fn config_loader(arguments: &Arguments) -> ConfigLoader {
    ConfigLoader::new(&arguments.config)
        .environment(
            std::env::vars_os().filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?))),
        )
        .arguments(arguments.overrides.iter().cloned())
}

/// Says where the data is, and what would keep somebody from finding theirs.
pub fn report_folders(config: &Path) {
    let data = std::env::current_dir().unwrap_or_else(|_| FOLDER.into());
    info!("The config is {}, everything else is in the folder {}", config.display(), data.display());
    if let Err(error) = tempfile::tempfile_in(&data) {
        error!("{}", not_writable(&data, &error));
    }
    let beside = folder(config);
    let unused = unused_data(&beside, &data);
    if !unused.is_empty() {
        warn!(
            "Not used: {} in {}, next to the config. Geyserite only reads the folder it is started in. Move them to {}, \
             or start Geyserite in the folder of the config.",
            unused.join(", "),
            beside.display(),
            data.display()
        );
    }
}

/// Ported from: `ConfigLoader.load`, what it says without a config
fn failed() -> String {
    GeyserLocale::get_locale_string_log("geyser.config.failed")
}

fn not_writable(folder: &Path, error: &std::io::Error) -> String {
    #[cfg(unix)]
    let user = format!("the user {}, who runs Geyserite", rustix::process::geteuid().as_raw());
    #[cfg(not(unix))]
    let user = "the user who runs Geyserite";
    let folder = folder.display();
    let hint = match error.kind() {
        ErrorKind::PermissionDenied => format!(". The folder has to belong to {user}"),
        _ => String::new(),
    };
    format!("Cannot write to {folder}, where Geyserite keeps its data: {error}{hint}")
}

/// Data next to a config in another folder, where Geyserite once looked for it.
fn unused_data(beside: &Path, data: &Path) -> Vec<&'static str> {
    if beside.canonicalize().ok() == data.canonicalize().ok() {
        return Vec::new();
    }
    DATA.into_iter().filter(|name| beside.join(name).exists()).collect()
}

/// The folder a file is in.
fn folder(file: &Path) -> PathBuf {
    match file.parent() {
        Some(folder) if folder != Path::new("") => folder.to_owned(),
        _ => PathBuf::from("."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_next_to_a_config_elsewhere_is_named() {
        let (config, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        assert_eq!(unused_data(config.path(), data.path()), [""; 0]);
        std::fs::create_dir(config.path().join("nethernet")).unwrap();
        std::fs::create_dir(config.path().join("packs")).unwrap();
        assert_eq!(unused_data(config.path(), data.path()), ["nethernet", "packs"]);
        assert_eq!(unused_data(config.path(), config.path()), [""; 0]);
        // The default, a config in the folder that Geyserite is started in
        assert_eq!(folder(Path::new("config.yml")), PathBuf::from("."));
    }

    #[test]
    fn a_config_that_cannot_be_read_is_called_so_in_the_language_of_the_server() {
        GeyserLocale::init(Path::new("languages"), None);
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("config.yml");
        std::fs::write(&file, "bedrock: [").unwrap();
        let arguments = Arguments::parse(["-c".into(), file.into()]).unwrap();
        let error = config_loader(&arguments).load().with_context(failed).unwrap_err();
        let text = format!("{error:#}");
        assert!(
            text.starts_with(&format!("{}: ", GeyserLocale::get_locale_string_log("geyser.config.failed"))),
            "{text}"
        );
        assert!(!text.starts_with("geyser.config"), "{text}");
    }

    #[cfg(unix)]
    #[test]
    fn names_the_user_who_has_to_own_the_folder() {
        let denied = not_writable(Path::new("/data"), &std::io::Error::from_raw_os_error(libc::EACCES));
        let user = rustix::process::geteuid().as_raw();
        assert_eq!(
            denied,
            format!(
                "Cannot write to /data, where Geyserite keeps its data: Permission denied (os error 13). The folder has to \
                 belong to the user {user}, who runs Geyserite"
            )
        );
        let read_only = not_writable(Path::new("/data"), &std::io::Error::from_raw_os_error(libc::EROFS));
        assert!(!read_only.contains("belong"), "{read_only}");
    }
}
