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

/// Locale keys removed by Mojang since the current version's `deprecated.json` was generated.
///
/// Ported from: `MinecraftLocale.REMOVED_KEYS`.
static REMOVED_KEYS: Lazy<RwLock<Vec<String>>> = Lazy::new(|| RwLock::new(Vec::new()));

/// Locale keys renamed by Mojang since the current version's `deprecated.json` was generated
/// (old key -> new key).
///
/// Ported from: `MinecraftLocale.REPLACED_KEYS`.
static REPLACED_KEYS: Lazy<RwLock<HashMap<String, String>>> = Lazy::new(|| RwLock::new(HashMap::new()));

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
        let translations = Self::parse_lang_json(json)?;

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
        let parsed = Self::parse_lang_json(&content)?;

        let mut mappings = LOCALE_MAPPINGS.write().unwrap();
        let translations = mappings.entry(locale).or_insert_with(HashMap::new);
        translations.extend(parsed);

        Ok(())
    }

    /// Parse a Minecraft lang JSON object into a translation-key map, applying the
    /// removed/renamed key remapping loaded via [`Self::load_deprecations_from_str`] /
    /// [`Self::load_deprecations_from_path`].
    ///
    /// Ported from: `MinecraftLocale.parseLangFile(Path, String)` (the JSON-entry loop; the file
    /// I/O itself is handled by callers per this port's existing convention).
    fn parse_lang_json(json: &str) -> std::io::Result<HashMap<String, String>> {
        let parsed: serde_json::Value = serde_json::from_str(json).map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, format!("Invalid JSON: {}", e))
        })?;

        let obj = parsed.as_object().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, "Expected JSON object")
        })?;

        let removed_keys = REMOVED_KEYS.read().unwrap();
        let replaced_keys = REPLACED_KEYS.read().unwrap();

        let mut translations = HashMap::new();
        for (key, value) in obj {
            if removed_keys.iter().any(|removed| removed == key) {
                continue;
            }
            if let Some(s) = value.as_str() {
                let final_key = replaced_keys.get(key).cloned().unwrap_or_else(|| key.clone());
                translations.insert(final_key, s.to_string());
            }
        }

        Ok(translations)
    }

    /// Parse Mojang's `assets/minecraft/lang/deprecated.json` format (a `removed` string array
    /// and a `renamed` object of old-key -> new-key) and populate the removed/renamed key tables
    /// used by [`Self::parse_lang_json`].
    ///
    /// Ported from: `MinecraftLocale.loadDeprecations()` - only the JSON-parsing half. Java's
    /// method also owns *downloading* `deprecated.json` via `AssetUtils.ClientJarTask`/`addTask`
    /// (see `downloadDeprecations()` in the same diamond-merge). That download-orchestration
    /// machinery has no equivalent in this port yet: this port's `AssetUtils` (`util::asset_utils`)
    /// is a data-only asset-manifest reader, not the async client-jar-download task queue Java's
    /// `AssetUtils.addTask`/`ClientJarTask` provide.
    ///
    /// CORRECTION (verified against `ee8e3d5c0`, the diamond-merge target): `downloadDeprecations()`
    /// is NOT dead code upstream - `GeyserImpl.java` calls it live, inside the
    /// `AssetUtils.generateAssetCache().whenComplete(...)` callback (right before
    /// `ensureEN_US()`/locale loading), on every successful asset-cache generation. An earlier
    /// version of this comment claimed `git grep downloadDeprecations` found no call site; that
    /// was wrong (verified `git grep -n downloadDeprecations ee8e3d5c0 -- core/src/main/java/`
    /// returns both the definition and the `GeyserImpl.java` call site). This remains a real,
    /// deferred gap - not a dead-code non-issue - blocked on the same missing async
    /// download-task-queue infrastructure described above. This function covers the load-and-parse
    /// half, which is real, reachable logic (used by `parse_lang_json` above) and needs no
    /// network machinery.
    pub fn load_deprecations_from_str(json: &str) -> std::io::Result<()> {
        let parsed: serde_json::Value = serde_json::from_str(json).map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, format!("Invalid JSON: {}", e))
        })?;

        if let Some(removed) = parsed.get("removed").and_then(|v| v.as_array()) {
            let mut removed_keys = REMOVED_KEYS.write().unwrap();
            for entry in removed {
                if let Some(s) = entry.as_str() {
                    removed_keys.push(s.to_string());
                }
            }
        }

        if let Some(renamed) = parsed.get("renamed").and_then(|v| v.as_object()) {
            let mut replaced_keys = REPLACED_KEYS.write().unwrap();
            for (key, value) in renamed {
                if let Some(s) = value.as_str() {
                    replaced_keys.insert(key.clone(), s.to_string());
                }
            }
        }

        Ok(())
    }

    /// Load `deprecated.json` from `path` if it exists and is readable.
    ///
    /// Returns `Ok(true)` if the file existed and was loaded, `Ok(false)` if it doesn't exist yet
    /// (matches Java's `loadDeprecations()` boolean return - a missing file is not an error, it
    /// just means the caller should fall back to downloading it).
    ///
    /// Ported from: `MinecraftLocale.loadDeprecations()` (the file-existence-checking half).
    pub fn load_deprecations_from_path<P: AsRef<Path>>(path: P) -> std::io::Result<bool> {
        let path = path.as_ref();
        if path.exists() {
            let content = fs::read_to_string(path)?;
            Self::load_deprecations_from_str(&content)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Clear loaded deprecation data (removed/renamed key tables). Useful for tests.
    pub fn clear_deprecations() {
        REMOVED_KEYS.write().unwrap().clear();
        REPLACED_KEYS.write().unwrap().clear();
    }

    /// Get a translated string for a given key and locale
    ///
    /// Falls back to the default locale (en_us) if the key isn't found in the requested locale.
    /// Returns the original key if not found in any locale.
    pub fn get_locale_string(key: &str, locale: &str) -> String {
        Self::get_locale_string_if_present(key, locale).unwrap_or_else(|| key.to_string())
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

        if let Some(translations) = mappings.get(DEFAULT_LOCALE) {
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

    /// Ensure the American English locale cache is available and load it when present.
    ///
    /// `en_us` is Java Geyser's unconditional fallback locale. The Java implementation extracts
    /// it from the Minecraft client JAR; standalone Rust deployments use the same local locale
    /// cache path, so this method creates that cache layout and loads its `en_us.json` regardless
    /// of the configured default locale.
    pub fn ensure_en_us(config_folder: &Path) -> std::io::Result<bool> {
        fs::create_dir_all(Self::get_locale_folder(config_folder).join("overrides"))?;
        Self::load_locale_from_folder(config_folder, DEFAULT_LOCALE)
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

    #[test]
    #[serial]
    fn test_get_locale_string_if_present_falls_back_to_en_us() {
        MinecraftLocale::clear();

        MinecraftLocale::load_locale_from_string("en_us", r#"{"key.fallback":"English"}"#)
            .unwrap();
        MinecraftLocale::load_locale_from_string("fr_fr", r#"{"key.local":"Français"}"#)
            .unwrap();

        assert_eq!(
            MinecraftLocale::get_locale_string_if_present("key.fallback", "fr_fr"),
            Some("English".to_string())
        );
        assert_eq!(
            MinecraftLocale::get_locale_string_if_present("key.missing", "fr_fr"),
            None
        );
    }

    #[test]
    #[serial]
    fn test_ensure_en_us_loads_regardless_of_default_locale() {
        MinecraftLocale::clear();
        let directory = tempfile::tempdir().unwrap();
        let locales = MinecraftLocale::get_locale_folder(directory.path());
        fs::create_dir_all(&locales).unwrap();
        fs::write(locales.join("en_us.json"), r#"{"key.fallback":"English"}"#).unwrap();

        assert!(MinecraftLocale::ensure_en_us(directory.path()).unwrap());
        assert_eq!(
            MinecraftLocale::get_locale_string_if_present("key.fallback", "fr_fr"),
            Some("English".to_string())
        );
    }

    #[test]
    #[serial]
    fn test_load_deprecations_from_str_populates_tables() {
        MinecraftLocale::clear_deprecations();

        let deprecated = r#"{
            "removed": ["block.minecraft.old_removed_key"],
            "renamed": {"block.minecraft.old_renamed_key": "block.minecraft.new_key"}
        }"#;
        MinecraftLocale::load_deprecations_from_str(deprecated).unwrap();

        assert!(REMOVED_KEYS
            .read()
            .unwrap()
            .contains(&"block.minecraft.old_removed_key".to_string()));
        assert_eq!(
            REPLACED_KEYS.read().unwrap().get("block.minecraft.old_renamed_key"),
            Some(&"block.minecraft.new_key".to_string())
        );

        MinecraftLocale::clear_deprecations();
    }

    #[test]
    #[serial]
    fn test_removed_keys_are_dropped_while_parsing_a_locale() {
        MinecraftLocale::clear();
        MinecraftLocale::clear_deprecations();

        let deprecated = r#"{"removed": ["block.minecraft.old_removed_key"], "renamed": {}}"#;
        MinecraftLocale::load_deprecations_from_str(deprecated).unwrap();

        let json = r#"{
            "block.minecraft.old_removed_key": "Should be dropped",
            "block.minecraft.stone": "Stone"
        }"#;
        MinecraftLocale::load_locale_from_string("en_us", json).unwrap();

        assert_eq!(
            MinecraftLocale::get_locale_string_if_present("block.minecraft.old_removed_key", "en_us"),
            None
        );
        assert_eq!(
            MinecraftLocale::get_locale_string("block.minecraft.stone", "en_us"),
            "Stone"
        );

        MinecraftLocale::clear_deprecations();
    }

    #[test]
    #[serial]
    fn test_renamed_keys_are_remapped_while_parsing_a_locale() {
        MinecraftLocale::clear();
        MinecraftLocale::clear_deprecations();

        let deprecated = r#"{"removed": [], "renamed": {"block.minecraft.old_renamed_key": "block.minecraft.new_key"}}"#;
        MinecraftLocale::load_deprecations_from_str(deprecated).unwrap();

        let json = r#"{"block.minecraft.old_renamed_key": "Renamed value"}"#;
        MinecraftLocale::load_locale_from_string("en_us", json).unwrap();

        // The old key must not be present under its old name...
        assert_eq!(
            MinecraftLocale::get_locale_string_if_present("block.minecraft.old_renamed_key", "en_us"),
            None
        );
        // ...only under the new, renamed key.
        assert_eq!(
            MinecraftLocale::get_locale_string("block.minecraft.new_key", "en_us"),
            "Renamed value"
        );

        MinecraftLocale::clear_deprecations();
    }

    #[test]
    #[serial]
    fn test_load_deprecations_from_path_missing_file_returns_false() {
        MinecraftLocale::clear_deprecations();

        let missing = std::env::temp_dir().join("geyserite_test_nonexistent_deprecated.json");
        let _ = fs::remove_file(&missing);

        assert_eq!(MinecraftLocale::load_deprecations_from_path(&missing).unwrap(), false);
    }
}
