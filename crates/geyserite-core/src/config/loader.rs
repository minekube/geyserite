//! Reads the configuration file, and writes one if there is none or an old one.
//!
//! Ported from: org/geysermc/geyser/configuration/ConfigLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/configuration/ConfigLoader.java

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_yaml::{Mapping, Value};
use tracing::{error, info, warn};

use super::document::Document;
use super::{environment, migrations, Action, GeyserConfig, SECRETS};
use crate::text::GeyserLocale;

/// What Java writes for a new Standalone configuration, and `extras` and `telemetry`, which only Geyserite has.
const DEFAULT_FILE: &str = include_str!("default.yml");

const HEADER: &str = "\
--------------------------------
Geyser Configuration File

A bridge between Minecraft: Bedrock Edition and Minecraft: Java Edition.

This is Geyserite, a port of Geyser to Rust. GeyserMC doesn't support it, so please report problems here:
https://github.com/minekube/geyserite/issues

Geyser: https://github.com/GeyserMC/Geyser
Wiki: https://geysermc.org/wiki

NOTICE: See https://geysermc.org/wiki/geyser/setup/ for the setup guide. Many video tutorials are outdated.
In most cases, especially with server hosting providers, further hosting-specific configuration is required.
--------------------------------";

/// The options with a choice of names, which are read in any case.
const CHOICES: [&str; 10] = [
    "bedrock.transport",
    "bedrock.signaling.mode",
    "java.auth-type",
    "gameplay.cooldown-type",
    "extras.actions.emote",
    "extras.actions.double-inventory",
    "extras.actions.sneak-inventory",
    "extras.actions.pick-block",
    "extras.actions.sneak-drop",
    "telemetry.player-identity",
];

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("Could not read {}: {error}", file.display())]
    Unreadable { file: PathBuf, error: std::io::Error },
    #[error(transparent)]
    Yaml(#[from] serde_yaml::Error),
    #[error("{0}")]
    Invalid(String),
}

/// Loads a [`GeyserConfig`], with overrides that are not written to the file.
pub struct ConfigLoader {
    file: PathBuf,
    environment: Vec<(String, String)>,
    arguments: Vec<(String, String)>,
}

impl ConfigLoader {
    pub fn new(file: impl Into<PathBuf>) -> Self {
        Self { file: file.into(), environment: Vec::new(), arguments: Vec::new() }
    }

    /// Takes overrides from variables such as `GEYSER_BEDROCK_PORT`.
    pub fn environment(mut self, environment: impl IntoIterator<Item = (String, String)>) -> Self {
        self.environment = environment.into_iter().collect();
        self
    }

    /// Takes overrides from command line options such as `bedrock.port`, which win over the
    /// environment.
    pub fn arguments(mut self, arguments: impl IntoIterator<Item = (String, String)>) -> Self {
        self.arguments = arguments.into_iter().collect();
        self
    }

    pub fn load(&self) -> Result<GeyserConfig, ConfigError> {
        let text = match std::fs::read_to_string(&self.file) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
            Err(error) => return Err(ConfigError::Unreadable { file: self.file.clone(), error }),
        };
        let mut document = Document::parse(&text)?;
        let originally_empty = document.root.is_null();
        let old_version = migrations::version(&document);
        migrations::apply(&mut document);
        migrations::move_raknet_only(&mut document);

        let defaults = serde_yaml::to_value(GeyserConfig::default())?;
        let mut config = read(&document.root, &defaults)?;
        // From the config rather than the old file, for the order of the options
        let mut current = Document::parse(DEFAULT_FILE)?.with_root(serde_yaml::to_value(&config)?);
        if old_version != migrations::version(&document) {
            // Second case: Version 4 is pre-configurate where there were commented out nodes. These
            // get treated as comments on lower nodes, which produces very undesirable results.
            if !originally_empty && old_version > 4 {
                current.move_comments(&document);
            }
            let folder = self.file.parent().unwrap_or(Path::new("."));
            let written =
                std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&self.file, current.write(HEADER)));
            // The folder can be read-only, as with a config from Kubernetes
            if let Err(error) = written {
                warn!("Could not save the config, so Geyser only updates it in memory: {error}");
            }
        }

        // After saving, so that these overrides aren't written to the file
        for key in environment::apply(&mut current.root, self.environment.iter().cloned()) {
            warn!("Environment variable {key} does not match any config option");
        }
        self.apply_arguments(&mut current);
        // An override can name it as well
        migrations::move_raknet_only(&mut current);
        config = read(&current.root, &defaults)?;
        if config.extras.actions.all().contains(&Action::Menu) && !config.extras.menu {
            let message = "extras.actions: \"menu\" does nothing without the menu, so set extras.menu to true as well";
            return Err(ConfigError::Invalid(message.to_owned()));
        }
        let cosmetics = &config.extras.cosmetics;
        for (option, urls) in [("cape-urls", &cosmetics.cape_urls), ("ears-urls", &cosmetics.ears_urls)] {
            let is_web =
                |url: &String| reqwest::Url::parse(url).is_ok_and(|url| matches!(url.scheme(), "http" | "https"));
            if let Some(wrong) = urls.iter().find(|url| !is_web(url)) {
                let message = format!("extras.cosmetics.{option}: {wrong:?} is not the address of a website");
                return Err(ConfigError::Invalid(message));
            }
        }
        Ok(config)
    }

    /// Ported from: `GeyserStandaloneBootstrap.handleArgsConfigOptions`
    fn apply_arguments(&self, config: &mut Document) {
        for (option, value) in &self.arguments {
            let path: Vec<&str> = option.split('.').collect();
            if config.get(&path).is_none() {
                error!("{}", GeyserLocale::get_locale_string_log_args("geyser.bootstrap.args.unrecognised", &[option]));
                continue;
            }
            config.set(&path, value.as_str());
            // Logs get shared, so they don't have the address of the Java server either
            let is_hidden = option == "java.address" || SECRETS.contains(&option.as_str());
            let shown = if is_hidden { "***" } else { value };
            info!(
                "{}",
                GeyserLocale::get_locale_string_log_args("geyser.bootstrap.args.set_config_option", &[option, shown])
            );
        }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }
}

/// The config in a file. What isn't there is as in `defaults`.
fn read(root: &Value, defaults: &Value) -> Result<GeyserConfig, ConfigError> {
    let fitted = fit(root, defaults, "")?;
    let config: GeyserConfig =
        serde_yaml::from_value(fitted.clone()).map_err(|error| name_option(fitted, defaults, error))?;
    let level = config.advanced.bedrock.compression_level;
    if !(-1..=9).contains(&level) {
        return Err(ConfigError::Invalid(format!(
            "advanced.bedrock.compression-level: {level} is not between -1 and 9"
        )));
    }
    Ok(config)
}

/// Says which option has a value that doesn't exist, as the error only knows the value.
fn name_option(root: Value, defaults: &Value, error: serde_yaml::Error) -> ConfigError {
    let message = error.to_string();
    let is_wrong = |path: &&&str| {
        let path: Vec<&str> = path.split('.').collect();
        let default = path.iter().try_fold(defaults, |section, name| section.get(*name));
        let mut without = Document::default().with_root(root.clone());
        without.set(&path, default.cloned().unwrap_or_default());
        let result = serde_yaml::from_value::<GeyserConfig>(without.root);
        result.err().is_none_or(|other| other.to_string() != message)
    };
    match CHOICES.iter().find(is_wrong) {
        Some(path) => ConfigError::Invalid(format!("{path}: {message}")),
        None => error.into(),
    }
}

/// The options that `defaults` has, each converted to the type it has there. As with Configurate, a
/// number may be written as a text, a list with one entry as that entry, and so on.
fn fit(value: &Value, defaults: &Value, path: &str) -> Result<Value, ConfigError> {
    let wrong = |expected: &str| ConfigError::Invalid(format!("{path}: {value:?} is not {expected}"));
    Ok(match (value, defaults) {
        (Value::Null, _) => defaults.clone(),
        (Value::Mapping(section), Value::Mapping(defaults)) => {
            let mut fitted = Mapping::new();
            if defaults.is_empty() {
                // Names of the user's own
                for (name, value) in section {
                    let (name, value) =
                        as_text(name).zip(as_text(value)).ok_or_else(|| wrong("a list of names and values"))?;
                    fitted.insert(name.into(), value.into());
                }
            }
            for (name, default) in defaults {
                let path = match (path, name.as_str().unwrap_or_default()) {
                    ("", name) => name.to_owned(),
                    (path, name) => format!("{path}.{name}"),
                };
                fitted.insert(name.clone(), fit(section.get(name).unwrap_or(&Value::Null), default, &path)?);
            }
            Value::Mapping(fitted)
        }
        (_, Value::Mapping(_)) => return Err(wrong("a section")),
        (Value::Sequence(items), Value::Sequence(_)) => items
            .iter()
            .map(|item| as_text(item).map(Value::from))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| wrong("a list"))?
            .into(),
        (item, Value::Sequence(_)) => Value::Sequence(vec![as_text(item).ok_or_else(|| wrong("a list"))?.into()]),
        (value, Value::Bool(_)) => as_bool(value).ok_or_else(|| wrong("true or false"))?.into(),
        (Value::Number(number), Value::Number(_)) => match number.as_f64() {
            Some(float) if !number.is_i64() && !number.is_u64() && float.fract() == 0.0 => (float as i64).into(),
            _ => value.clone(),
        },
        (value, Value::Number(_)) => {
            let number = as_text(value).and_then(|text| text.trim().parse::<i64>().ok());
            number.ok_or_else(|| wrong("a number"))?.into()
        }
        (value, _) => {
            let text = as_text(value).ok_or_else(|| wrong("a text"))?;
            if CHOICES.contains(&path) { text.to_lowercase() } else { text }.into()
        }
    })
}

pub(super) fn as_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(value) => Some(value.to_string()),
        _ => None,
    }
}

pub(super) fn as_bool(value: &Value) -> Option<bool> {
    match value {
        Value::Number(number) => Some(number.as_f64() != Some(0.0)),
        value => match as_text(value)?.to_lowercase().as_str() {
            "true" | "t" | "yes" | "y" | "on" | "1" => Some(true),
            "false" | "f" | "no" | "n" | "off" | "0" => Some(false),
            _ => None,
        },
    }
}
