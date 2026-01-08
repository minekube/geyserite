//! Minecraft locale handling
//!
//! Ported from: org/geysermc/geyser/text/MinecraftLocale.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/text/MinecraftLocale.java
//!
//! Handles Minecraft's game translation strings. These are JSON files downloaded
//! from Mojang's asset servers (or bundled in the client JAR).
//!
//! Translation keys look like:
//! - "block.minecraft.stone" -> "Stone"
//! - "item.minecraft.diamond_sword" -> "Diamond Sword"
//! - "entity.minecraft.creeper" -> "Creeper"

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use once_cell::sync::Lazy;

/// Global locale mappings storage
///
/// Maps locale code -> (translation key -> translated string)
static LOCALE_MAPPINGS: Lazy<RwLock<HashMap<String, HashMap<String, String>>>> =
    Lazy::new(|| RwLock::new(HashMap::new()));

/// Default locale to use when requested locale isn't available
const DEFAULT_LOCALE: &str = "en_us";

/// Minecraft locale manager
pub struct MinecraftLocale;

impl MinecraftLocale {
    /// Check if a locale is loaded
    pub fn is_locale_loaded(locale: &str) -> bool {
        let locale = locale.to_lowercase();
        LOCALE_MAPPINGS.read().unwrap().contains_key(&locale)
    }

    /// Load a locale from a JSON file
    ///
    /// The file should be a JSON object mapping translation keys to values.
    pub fn load_locale_file<P: AsRef<Path>>(locale: &str, path: P) -> std::io::Result<()> {
        let locale = Self::normalize_locale(locale);
        let content = fs::read_to_string(path)?;
        Self::load_locale_from_string(&locale, &content)
    }

    /// Load a locale from a JSON string
    pub fn load_locale_from_string(locale: &str, json: &str) -> std::io::Result<()> {
        let locale = Self::normalize_locale(locale);

        let parsed: serde_json::Value = serde_json::from_str(json).map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, format!("Invalid JSON: {}", e))
        })?;

        let obj = parsed.as_object().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, "Expected JSON object")
        })?;

        let mut translations = HashMap::new();
        for (key, value) in obj {
            if let Some(s) = value.as_str() {
                translations.insert(key.clone(), s.to_string());
            }
        }

        if !translations.is_empty() {
            LOCALE_MAPPINGS
                .write()
                .unwrap()
                .insert(locale.clone(), translations);
            tracing::debug!("Loaded Minecraft locale: {}", locale);
        }

        Ok(())
    }

    /// Load a locale from an override file (merges with existing locale)
    pub fn load_locale_override<P: AsRef<Path>>(locale: &str, path: P) -> std::io::Result<()> {
        let locale = Self::normalize_locale(locale);
        let content = fs::read_to_string(path)?;

        let parsed: serde_json::Value = serde_json::from_str(&content).map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, format!("Invalid JSON: {}", e))
        })?;

        let obj = parsed.as_object().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, "Expected JSON object")
        })?;

        let mut mappings = LOCALE_MAPPINGS.write().unwrap();
        let translations = mappings.entry(locale).or_insert_with(HashMap::new);

        for (key, value) in obj {
            if let Some(s) = value.as_str() {
                translations.insert(key.clone(), s.to_string());
            }
        }

        Ok(())
    }

    /// Get a translated string for a given key and locale
    ///
    /// Falls back to the default locale (en_us) if the key isn't found in the requested locale.
    /// Returns the original key if not found in any locale.
    pub fn get_locale_string(key: &str, locale: &str) -> String {
        let locale = Self::normalize_locale(locale);

        let mappings = LOCALE_MAPPINGS.read().unwrap();

        // Try the requested locale first
        if let Some(translations) = mappings.get(&locale) {
            if let Some(value) = translations.get(key) {
                return value.clone();
            }
        }

        // Fall back to default locale
        if locale != DEFAULT_LOCALE {
            if let Some(translations) = mappings.get(DEFAULT_LOCALE) {
                if let Some(value) = translations.get(key) {
                    return value.clone();
                }
            }
        }

        // Return the key itself if no translation found
        key.to_string()
    }

    /// Get a translated string if present, or None
    pub fn get_locale_string_if_present(key: &str, locale: &str) -> Option<String> {
        let locale = Self::normalize_locale(locale);
        let mappings = LOCALE_MAPPINGS.read().unwrap();

        if let Some(translations) = mappings.get(&locale) {
            if let Some(value) = translations.get(key) {
                return Some(value.clone());
            }
        }

        None
    }

    /// Normalize a locale code to lowercase
    ///
    /// Also handles special cases like Norwegian (nb_no vs no_no)
    fn normalize_locale(locale: &str) -> String {
        let lower = locale.to_lowercase();

        // Handle Norwegian locale variations
        if lower == "no_no" {
            return "nb_no".to_string();
        }

        lower
    }

    /// Get the locale folder path for storing downloaded locales
    pub fn get_locale_folder(config_folder: &Path) -> PathBuf {
        config_folder.join("locales")
    }

    /// Get the path to a specific locale file
    pub fn get_locale_path(config_folder: &Path, locale: &str) -> PathBuf {
        Self::get_locale_folder(config_folder).join(format!("{}.json", locale.to_lowercase()))
    }

    /// Get the path to a locale override file
    pub fn get_locale_override_path(config_folder: &Path, locale: &str) -> PathBuf {
        Self::get_locale_folder(config_folder)
            .join("overrides")
            .join(format!("{}.json", locale.to_lowercase()))
    }

    /// Load locale from config folder (both main file and override)
    pub fn load_locale_from_folder(config_folder: &Path, locale: &str) -> std::io::Result<bool> {
        let locale = Self::normalize_locale(locale);
        let locale_path = Self::get_locale_path(config_folder, &locale);
        let override_path = Self::get_locale_override_path(config_folder, &locale);

        let mut loaded = false;

        // Load main locale file if it exists
        if locale_path.exists() {
            Self::load_locale_file(&locale, &locale_path)?;
            loaded = true;
        }

        // Load override file if it exists (merges with main)
        if override_path.exists() {
            Self::load_locale_override(&locale, &override_path)?;
            loaded = true;
        }

        Ok(loaded)
    }

    /// Clear all loaded locales (useful for tests or reloading)
    pub fn clear() {
        LOCALE_MAPPINGS.write().unwrap().clear();
    }

    /// Get the number of loaded locales
    pub fn loaded_count() -> usize {
        LOCALE_MAPPINGS.read().unwrap().len()
    }

    /// Get the number of translations in a specific locale
    pub fn translation_count(locale: &str) -> usize {
        let locale = Self::normalize_locale(locale);
        LOCALE_MAPPINGS
            .read()
            .unwrap()
            .get(&locale)
            .map(|t| t.len())
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;

    #[test]
    #[serial]
    fn test_load_locale_from_string() {
        MinecraftLocale::clear();

        let json = r#"{
            "block.minecraft.stone": "Stone",
            "block.minecraft.dirt": "Dirt",
            "item.minecraft.diamond_sword": "Diamond Sword"
        }"#;

        MinecraftLocale::load_locale_from_string("en_us", json).unwrap();

        assert!(MinecraftLocale::is_locale_loaded("en_us"));
        assert_eq!(
            MinecraftLocale::get_locale_string("block.minecraft.stone", "en_us"),
            "Stone"
        );
        assert_eq!(
            MinecraftLocale::get_locale_string("item.minecraft.diamond_sword", "en_us"),
            "Diamond Sword"
        );

        // Unknown key returns the key itself
        assert_eq!(
            MinecraftLocale::get_locale_string("unknown.key", "en_us"),
            "unknown.key"
        );
    }

    #[test]
    #[serial]
    fn test_locale_fallback() {
        MinecraftLocale::clear();

        // Load en_us with a translation
        let en_us = r#"{"block.minecraft.stone": "Stone", "block.minecraft.dirt": "Dirt"}"#;
        MinecraftLocale::load_locale_from_string("en_us", en_us).unwrap();

        // Load fr_fr with only some translations
        let fr_fr = r#"{"block.minecraft.stone": "Pierre"}"#;
        MinecraftLocale::load_locale_from_string("fr_fr", fr_fr).unwrap();

        // fr_fr should use its own translation
        assert_eq!(
            MinecraftLocale::get_locale_string("block.minecraft.stone", "fr_fr"),
            "Pierre"
        );

        // fr_fr should fall back to en_us for missing keys
        assert_eq!(
            MinecraftLocale::get_locale_string("block.minecraft.dirt", "fr_fr"),
            "Dirt"
        );
    }

    #[test]
    fn test_normalize_locale() {
        assert_eq!(MinecraftLocale::normalize_locale("EN_US"), "en_us");
        assert_eq!(MinecraftLocale::normalize_locale("fr_FR"), "fr_fr");
        assert_eq!(MinecraftLocale::normalize_locale("no_no"), "nb_no");
    }

    #[test]
    #[serial]
    fn test_get_locale_string_if_present() {
        MinecraftLocale::clear();

        let json = r#"{"block.minecraft.stone": "Stone"}"#;
        MinecraftLocale::load_locale_from_string("en_us", json).unwrap();

        assert_eq!(
            MinecraftLocale::get_locale_string_if_present("block.minecraft.stone", "en_us"),
            Some("Stone".to_string())
        );
        assert_eq!(
            MinecraftLocale::get_locale_string_if_present("unknown.key", "en_us"),
            None
        );
    }
}
