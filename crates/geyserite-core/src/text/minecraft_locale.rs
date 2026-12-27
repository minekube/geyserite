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

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use parking_lot::{Mutex, RwLock};
use serde::de::{Error as _, IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use tokio::runtime::Handle;

use super::translations::Translations;
use super::GeyserLocale;

/// The languages that are loaded, by their Bedrock locales
static LOCALE_MAPPINGS: LazyLock<RwLock<HashMap<String, Arc<Translations>>>> = LazyLock::new(Default::default);

/// The languages that players have, or had not long ago
static LANGUAGES_OF_PLAYERS: LazyLock<Mutex<HashMap<String, Usage>>> = LazyLock::new(Default::default);

/// How long a language stays after its last player left. Many of them come back soon.
const KEPT_WITHOUT_PLAYERS: Duration = Duration::from_secs(5 * 60);

#[derive(Default)]
struct Usage {
    players: usize,
    /// How many have left, so that a timer sees whether it is the one of the last of them
    left: usize,
}

/// Locale keys removed by Mojang since the current version's `deprecated.json` was generated.
///
/// Ported from: `MinecraftLocale.REMOVED_KEYS`.
static REMOVED_KEYS: LazyLock<RwLock<HashSet<String>>> = LazyLock::new(Default::default);

/// Locale keys renamed by Mojang since the current version's `deprecated.json` was generated
/// (old key -> new key).
///
/// Ported from: `MinecraftLocale.REPLACED_KEYS`.
static REPLACED_KEYS: LazyLock<RwLock<HashMap<String, String>>> = LazyLock::new(|| RwLock::new(HashMap::new()));

/// Default locale to use when requested locale isn't available
const DEFAULT_LOCALE: &str = "en_us";

/// Gives every text of a JSON file to a function, without having more than one of them in memory
struct Texts<F>(F);

#[derive(Deserialize)]
#[serde(untagged)]
enum Entry {
    Text(String),
    Other(IgnoredAny),
}

impl<'de, F: FnMut(&str, &str) -> io::Result<()>> Visitor<'de> for Texts<F> {
    type Value = ();

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("an object with the texts")
    }

    fn visit_map<A: MapAccess<'de>>(mut self, mut entries: A) -> Result<(), A::Error> {
        while let Some((key, entry)) = entries.next_entry::<String, Entry>()? {
            if let Entry::Text(text) = entry {
                (self.0)(&key, &text).map_err(A::Error::custom)?;
            }
        }
        Ok(())
    }
}

fn read_texts(json: impl Read, add: impl FnMut(&str, &str) -> io::Result<()>) -> serde_json::Result<()> {
    let mut json = serde_json::Deserializer::from_reader(json);
    json.deserialize_map(Texts(add))?;
    json.end()
}

/// The language of a player, which stays loaded while there is one of these.
///
/// Java never gives a language back. Its file is still there, so here the next player with it loads it again.
pub struct LanguageOfPlayer {
    locale: String,
    /// A session can end in a thread that doesn't belong to the runtime, such as the one of the scoreboard
    runtime: Option<Handle>,
}

impl LanguageOfPlayer {
    pub fn new(locale: &str) -> Self {
        let locale = MinecraftLocale::normalize_locale(locale);
        let mut languages = LANGUAGES_OF_PLAYERS.lock();
        languages.entry(locale.clone()).or_default().players += 1;
        Self { locale, runtime: Handle::try_current().ok() }
    }
}

impl Drop for LanguageOfPlayer {
    fn drop(&mut self) {
        let mut languages = LANGUAGES_OF_PLAYERS.lock();
        let Some(usage) = languages.get_mut(&self.locale) else { return };
        usage.players -= 1;
        usage.left += 1;
        if let (0, Some(runtime)) = (usage.players, &self.runtime) {
            let left = usage.left;
            let locale = std::mem::take(&mut self.locale);
            runtime.spawn(async move {
                tokio::time::sleep(KEPT_WITHOUT_PLAYERS).await;
                MinecraftLocale::unload_unused(&locale, left);
            });
        }
    }
}

/// Minecraft locale manager
pub struct MinecraftLocale;

impl MinecraftLocale {
    /// Check if a locale is loaded
    pub fn is_locale_loaded(locale: &str) -> bool {
        let locale = locale.to_lowercase();
        LOCALE_MAPPINGS.read().contains_key(&locale)
    }

    /// Load a locale from a JSON string
    pub fn load_locale_from_string(locale: &str, json: &str) -> io::Result<()> {
        Self::load_locale(locale, None, &[json], |json| Ok(json.as_bytes())).map(|_| ())
    }

    /// Loads a locale from its files, of which the later ones replace texts of the ones before. What is needed
    /// of them is written into `folder`, if there is one.
    /// Returns whether there are any texts.
    ///
    /// Ported from: `MinecraftLocale.parseLangFile`
    fn load_locale<'a, T, R: Read>(
        locale: &str,
        folder: Option<&Path>,
        files: &'a [T],
        open: impl Fn(&'a T) -> io::Result<R>,
    ) -> io::Result<bool> {
        let removed_keys = REMOVED_KEYS.read();
        let replaced_keys = REPLACED_KEYS.read();
        // The new and the old key of a text can both be in a file, then the later one of them counts
        let translations = Translations::new(folder, |writer| {
            files.iter().try_for_each(|file| {
                let added = read_texts(open(file)?, |key, text| {
                    if removed_keys.contains(key) {
                        return Ok(());
                    }
                    writer.add(replaced_keys.get(key).map_or(key, String::as_str), text)
                });
                added.map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("Invalid JSON: {error}")))
            })
        })?;
        if translations.is_empty() {
            return Ok(false);
        }
        let locale = Self::normalize_locale(locale);
        tracing::debug!("Loaded Minecraft locale: {locale}");
        let old = LOCALE_MAPPINGS.write().insert(locale, Arc::new(translations));
        // Closes its file, which can take a while, so not with the lock
        drop(old);
        Ok(true)
    }

    /// Frees a language if no player has it any more, and nobody left since these did
    fn unload_unused(locale: &str, left: usize) {
        // Whoever joins now waits, and then sees that it isn't loaded
        let mut languages = LANGUAGES_OF_PLAYERS.lock();
        if !languages.get(locale).is_some_and(|usage| usage.players == 0 && usage.left == left) {
            return;
        }
        languages.remove(locale);
        // All other languages fall back to it
        let unused = if locale == DEFAULT_LOCALE { None } else { LOCALE_MAPPINGS.write().remove(locale) };
        drop(languages);
        // Closes its file, which can take a while, so without the locks
        drop(unused);
    }

    /// Parse Mojang's `assets/minecraft/lang/deprecated.json` format (a `removed` string array
    /// and a `renamed` object of old-key -> new-key) and populate the removed/renamed key tables
    /// used by [`Self::load_locale`].
    ///
    /// `util::asset_utils` downloads the file.
    pub fn load_deprecations_from_str(json: &str) -> io::Result<()> {
        let parsed: serde_json::Value = serde_json::from_str(json).map_err(|e| {
            io::Error::new(io::ErrorKind::InvalidData, format!("Invalid JSON: {e}"))
        })?;

        if let Some(removed) = parsed.get("removed").and_then(|v| v.as_array()) {
            let mut removed_keys = REMOVED_KEYS.write();
            for entry in removed {
                if let Some(s) = entry.as_str() {
                    removed_keys.insert(s.to_string());
                }
            }
        }

        if let Some(renamed) = parsed.get("renamed").and_then(|v| v.as_object()) {
            let mut replaced_keys = REPLACED_KEYS.write();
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
    pub fn load_deprecations_from_path<P: AsRef<Path>>(path: P) -> io::Result<bool> {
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
        REMOVED_KEYS.write().clear();
        REPLACED_KEYS.write().clear();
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
        // The disk can be slow, so nobody else waits for it
        let text = |locale: &str| {
            let translations = LOCALE_MAPPINGS.read().get(locale).cloned();
            translations?.get(key)
        };
        text(&Self::normalize_locale(locale)).or_else(|| text(DEFAULT_LOCALE))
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

    /// Load locale from config folder (both main file and override). Returns whether there is one.
    ///
    /// Ported from: `MinecraftLocale.loadLocale`
    pub fn load_locale_from_folder(config_folder: &Path, locale: &str) -> io::Result<bool> {
        // The files have the name of the Java locale, which is not always the one of Bedrock
        let main = Self::get_locale_path(config_folder, locale);
        let overrides = Self::get_locale_override_path(config_folder, locale);
        let files: Vec<_> = [main, overrides].into_iter().filter(|path| path.exists()).collect();
        let folder = Self::get_locale_folder(config_folder);
        Self::load_locale(locale, Some(&folder), &files, |path| fs::File::open(path).map(BufReader::new))
    }

    /// Ensure the American English locale cache is available and load it when present.
    ///
    /// `en_us` is Java Geyser's unconditional fallback locale. The Java implementation extracts
    /// it from the Minecraft client JAR; standalone Rust deployments use the same local locale
    /// cache path, so this method creates that cache layout and loads its `en_us.json` regardless
    /// of the configured default locale.
    pub fn ensure_en_us(config_folder: &Path) -> io::Result<bool> {
        fs::create_dir_all(Self::get_locale_folder(config_folder).join("overrides"))?;
        // Every language is read with the renamed and removed keys. Without internet, those of an
        // earlier start are still there.
        let deprecated = Self::get_locale_path(config_folder, "deprecated");
        if let Err(error) = Self::load_deprecations_from_path(&deprecated) {
            let file = deprecated.to_string_lossy();
            tracing::error!("{}: {error}", GeyserLocale::get_locale_string_log_args("geyser.locale.fail.json", &[&file]));
        }
        Self::load_locale_from_folder(config_folder, DEFAULT_LOCALE)
    }

    #[cfg(test)]
    pub fn unload(locale: &str) {
        LOCALE_MAPPINGS.write().remove(&Self::normalize_locale(locale));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_allocator::peak;
    use serial_test::serial;

    #[test]
    #[serial]
    fn test_load_locale_from_string() {
        let json = r#"{
            "test.block.stone": "Stone",
            "test.block.dirt": "Dirt",
            "test.item.diamond_sword": "Diamond Sword"
        }"#;

        MinecraftLocale::load_locale_from_string("en_us", json).unwrap();

        assert!(MinecraftLocale::is_locale_loaded("en_us"));
        assert_eq!(
            MinecraftLocale::get_locale_string("test.block.stone", "en_us"),
            "Stone"
        );
        assert_eq!(
            MinecraftLocale::get_locale_string("test.item.diamond_sword", "en_us"),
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
        // Load en_us with a translation
        let en_us = r#"{"test.block.stone": "Stone", "test.block.dirt": "Dirt"}"#;
        MinecraftLocale::load_locale_from_string("en_us", en_us).unwrap();

        // Load fr_fr with only some translations
        let fr_fr = r#"{"test.block.stone": "Pierre"}"#;
        MinecraftLocale::load_locale_from_string("fr_fr", fr_fr).unwrap();

        // fr_fr should use its own translation
        assert_eq!(
            MinecraftLocale::get_locale_string("test.block.stone", "fr_fr"),
            "Pierre"
        );

        // fr_fr should fall back to en_us for missing keys
        assert_eq!(
            MinecraftLocale::get_locale_string("test.block.dirt", "fr_fr"),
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
        let json = r#"{"test.block.stone": "Stone"}"#;
        MinecraftLocale::load_locale_from_string("en_us", json).unwrap();

        assert_eq!(
            MinecraftLocale::get_locale_string_if_present("test.block.stone", "en_us"),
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
            "removed": ["test.block.old_removed_key"],
            "renamed": {"test.block.old_renamed_key": "test.block.new_key"}
        }"#;
        MinecraftLocale::load_deprecations_from_str(deprecated).unwrap();

        assert!(REMOVED_KEYS
            .read()
            .contains("test.block.old_removed_key"));
        assert_eq!(
            REPLACED_KEYS.read().get("test.block.old_renamed_key"),
            Some(&"test.block.new_key".to_string())
        );

        MinecraftLocale::clear_deprecations();
    }

    #[test]
    #[serial]
    fn test_removed_keys_are_dropped_while_parsing_a_locale() {
        MinecraftLocale::clear_deprecations();

        let deprecated = r#"{"removed": ["test.block.old_removed_key"], "renamed": {}}"#;
        MinecraftLocale::load_deprecations_from_str(deprecated).unwrap();

        let json = r#"{
            "test.block.old_removed_key": "Should be dropped",
            "test.block.stone": "Stone"
        }"#;
        MinecraftLocale::load_locale_from_string("en_us", json).unwrap();

        assert_eq!(
            MinecraftLocale::get_locale_string_if_present("test.block.old_removed_key", "en_us"),
            None
        );
        assert_eq!(
            MinecraftLocale::get_locale_string("test.block.stone", "en_us"),
            "Stone"
        );

        MinecraftLocale::clear_deprecations();
    }

    #[test]
    #[serial]
    fn test_renamed_keys_are_remapped_while_parsing_a_locale() {
        MinecraftLocale::clear_deprecations();

        let deprecated = r#"{"removed": [], "renamed": {"test.block.old_renamed_key": "test.block.new_key"}}"#;
        MinecraftLocale::load_deprecations_from_str(deprecated).unwrap();

        let json = r#"{"test.block.old_renamed_key": "Renamed value"}"#;
        MinecraftLocale::load_locale_from_string("en_us", json).unwrap();

        // The old key must not be present under its old name...
        assert_eq!(
            MinecraftLocale::get_locale_string_if_present("test.block.old_renamed_key", "en_us"),
            None
        );
        // ...only under the new, renamed key.
        assert_eq!(
            MinecraftLocale::get_locale_string("test.block.new_key", "en_us"),
            "Renamed value"
        );

        MinecraftLocale::clear_deprecations();
    }

    #[test]
    #[serial]
    fn renamed_keys_need_no_internet() {
        MinecraftLocale::unload("en_us");
        MinecraftLocale::clear_deprecations();
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir_all(MinecraftLocale::get_locale_folder(folder.path())).unwrap();
        for (name, content) in [("en_us", r#"{"old": "Stone"}"#), ("deprecated", r#"{"removed": [], "renamed": {"old": "new"}}"#)] {
            fs::write(MinecraftLocale::get_locale_path(folder.path(), name), content).unwrap();
        }
        assert!(MinecraftLocale::ensure_en_us(folder.path()).unwrap());
        assert_eq!(MinecraftLocale::get_locale_string("new", "en_us"), "Stone");
        MinecraftLocale::unload("en_us");
        MinecraftLocale::clear_deprecations();
    }

    #[test]
    #[serial]
    fn test_load_deprecations_from_path_missing_file_returns_false() {
        MinecraftLocale::clear_deprecations();

        let missing = std::env::temp_dir().join("geyserite_test_nonexistent_deprecated.json");
        let _ = fs::remove_file(&missing);

        assert!(!MinecraftLocale::load_deprecations_from_path(&missing).unwrap());
    }

    #[test]
    #[serial]
    fn norwegian_has_the_name_of_java_on_the_disk_and_that_of_bedrock_in_game() {
        let directory = tempfile::tempdir().unwrap();
        let overrides = MinecraftLocale::get_locale_folder(directory.path()).join("overrides");
        fs::create_dir_all(&overrides).unwrap();
        assert!(!MinecraftLocale::load_locale_from_folder(directory.path(), "no_no").unwrap());

        let main = MinecraftLocale::get_locale_path(directory.path(), "no_no");
        fs::write(main, r#"{"a": "Stein", "b": "Jord"}"#).unwrap();
        fs::write(overrides.join("no_no.json"), r#"{"b": "Mold"}"#).unwrap();
        assert!(MinecraftLocale::load_locale_from_folder(directory.path(), "no_no").unwrap());

        assert!(MinecraftLocale::is_locale_loaded("nb_NO"));
        assert_eq!(MinecraftLocale::get_locale_string("a", "nb_NO"), "Stein");
        assert_eq!(MinecraftLocale::get_locale_string("b", "nb_NO"), "Mold");
    }

    #[test]
    #[serial]
    fn the_later_one_counts_if_the_old_and_the_new_key_are_there() {
        MinecraftLocale::clear_deprecations();
        MinecraftLocale::load_deprecations_from_str(r#"{"removed": [], "renamed": {"z.old": "a.new"}}"#).unwrap();
        let text = |json| {
            MinecraftLocale::load_locale_from_string("xx_keys", json).unwrap();
            MinecraftLocale::get_locale_string("a.new", "xx_keys")
        };
        assert_eq!(text(r#"{"z.old": "old \u00e4\n", "a.new": "new"}"#), "new");
        assert_eq!(text(r#"{"a.new": "new", "number": 1, "z.old": "old \u00e4\n"}"#), "old ä\n");
        assert!(MinecraftLocale::load_locale_from_string("xx_keys", "[]").is_err());
        MinecraftLocale::clear_deprecations();
    }

    #[tokio::test(start_paused = true)]
    #[serial]
    async fn a_language_is_given_back_after_its_last_player_left() {
        for locale in ["en_us", "xx_left", "xx_stays"] {
            MinecraftLocale::load_locale_from_string(locale, r#"{"a": "b"}"#).unwrap();
        }
        let all = || ["en_us", "xx_left", "xx_stays"].map(MinecraftLocale::is_locale_loaded);
        let wait = |seconds| tokio::time::sleep(Duration::from_secs(seconds));
        let [first, second] = ["xx_LEFT", "xx_left"].map(LanguageOfPlayer::new);
        let (stays, english) = (LanguageOfPlayer::new("xx_stays"), LanguageOfPlayer::new("en_US"));

        drop((first, english));
        wait(600).await;
        assert_eq!(all(), [true; 3]);
        // The time starts again if somebody comes back
        drop(second);
        wait(200).await;
        let third = LanguageOfPlayer::new("xx_left");
        // Not every thread that a session ends in belongs to the runtime
        std::thread::spawn(|| drop(third)).join().unwrap();
        wait(200).await;
        assert_eq!(all(), [true; 3]);
        wait(200).await;
        assert_eq!(all(), [true, false, true]);
        drop(stays);
    }

    #[test]
    #[serial]
    fn only_the_place_of_the_texts_is_in_memory() {
        let directory = tempfile::tempdir().unwrap();
        fs::create_dir_all(MinecraftLocale::get_locale_folder(directory.path())).unwrap();
        let texts: std::collections::BTreeMap<_, _> =
            (0..8800).map(|number| (format!("block.minecraft.number_{number}"), format!("Block {number} \u{e4}\n"))).collect();
        let json = serde_json::to_string_pretty(&texts).unwrap();
        fs::write(MinecraftLocale::get_locale_path(directory.path(), "xx_large"), json).unwrap();

        let mut kept = 0;
        let peak = peak(|| {
            let load = || assert!(MinecraftLocale::load_locale_from_folder(directory.path(), "xx_large").unwrap());
            kept = crate::test_allocator::kept(load);
        });
        assert!(kept < 2_000 && peak < 500_000, "{kept} bytes stay of {peak}");
        // The file of the user can go, only what was read from it counts
        drop(directory);
        for (key, text) in texts {
            assert_eq!(MinecraftLocale::get_locale_string(&key, "xx_large"), text);
        }
        MinecraftLocale::unload("xx_large");
    }

    /// Panics are caught and the game goes on
    #[test]
    #[serial]
    fn translations_are_still_there_after_a_panic() {
        std::thread::spawn(|| {
            let _held = LOCALE_MAPPINGS.write();
            panic!("on purpose");
        })
        .join()
        .unwrap_err();
        MinecraftLocale::load_locale_from_string("xx_yy", r#"{"after.a.panic": "Still here"}"#).unwrap();
        assert_eq!(MinecraftLocale::get_locale_string("after.a.panic", "xx_yy"), "Still here");
    }
}
