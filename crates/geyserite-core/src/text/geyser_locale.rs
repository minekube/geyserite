//! Geyser locale handling
//!
//! Ported from: org/geysermc/geyser/text/GeyserLocale.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/text/GeyserLocale.java
//!
//! Handles Geyser's own UI and logging translation strings. These are Java
//! .properties files bundled with the application.
//!
//! Translation keys look like:
//! - "geyser.auth.login.form.notice.title" -> "Login"
//! - "geyser.bootstrap.args.config" -> "Specify file for config"

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::RwLock;

use once_cell::sync::Lazy;

/// Constant for "system" locale (use system default)
pub const SYSTEM_LOCALE: &str = "system";

/// Global locale mappings storage
///
/// Maps locale code -> (translation key -> translated string)
static LOCALE_MAPPINGS: Lazy<RwLock<HashMap<String, HashMap<String, String>>>> =
    Lazy::new(|| RwLock::new(HashMap::new()));

/// The default locale to use (determined at startup)
static DEFAULT_LOCALE: Lazy<RwLock<String>> = Lazy::new(|| RwLock::new("en_US".to_string()));

/// Geyser locale manager
pub struct GeyserLocale;

impl GeyserLocale {
    /// Initialize the locale system
    ///
    /// Loads the system locale and English as a fallback.
    /// Returns the loaded default locale code.
    pub fn init<F>(get_resource: F) -> String
    where
        F: Fn(&str) -> Option<Vec<u8>>,
    {
        // Determine system locale
        let system_locale = Self::get_system_locale();
        let formatted_locale = Self::format_locale(&system_locale);

        // Try to load the system locale
        let loaded_locale = Self::load_geyser_locale(&formatted_locale, &get_resource);

        if let Some(locale) = loaded_locale {
            *DEFAULT_LOCALE.write().unwrap() = locale.clone();

            // Also load English as backup
            if locale != "en_US" {
                Self::load_geyser_locale("en_US", &get_resource);
            }

            locale
        } else {
            // Fall back to English
            if let Some(locale) = Self::load_geyser_locale("en_US", &get_resource) {
                *DEFAULT_LOCALE.write().unwrap() = locale.clone();
                locale
            } else {
                tracing::error!(
                    "English locale not found in Geyser. Did you bundle the language files?"
                );
                "en_US".to_string()
            }
        }
    }

    /// Finalize the default locale based on config
    pub fn finalize_default_locale<F>(config_locale: &str, get_resource: F)
    where
        F: Fn(&str) -> Option<Vec<u8>>,
    {
        if config_locale == SYSTEM_LOCALE {
            // Use system locale (already loaded during init)
            return;
        }

        if let Some(loaded) = Self::load_geyser_locale(config_locale, &get_resource) {
            *DEFAULT_LOCALE.write().unwrap() = loaded;
        }
    }

    /// Get the current default locale
    pub fn get_default_locale() -> String {
        DEFAULT_LOCALE.read().unwrap().clone()
    }

    /// Set the default locale
    pub fn set_default_locale(locale: &str) {
        *DEFAULT_LOCALE.write().unwrap() = locale.to_string();
    }

    /// Load a Geyser locale from resources
    ///
    /// Returns the loaded locale code, or None if not found.
    pub fn load_geyser_locale<F>(locale: &str, get_resource: F) -> Option<String>
    where
        F: Fn(&str) -> Option<Vec<u8>>,
    {
        let locale = Self::format_locale(locale);

        // Already loaded?
        if LOCALE_MAPPINGS.read().unwrap().contains_key(&locale) {
            return Some(locale);
        }

        let resource_path = format!("languages/texts/{}.properties", locale);

        if let Some(data) = get_resource(&resource_path) {
            if let Ok(content) = String::from_utf8(data) {
                let translations = Self::parse_properties(&content);
                if !translations.is_empty() {
                    LOCALE_MAPPINGS
                        .write()
                        .unwrap()
                        .insert(locale.clone(), translations);
                    tracing::debug!("Loaded Geyser locale: {}", locale);
                    return Some(locale);
                }
            }
        }

        tracing::debug!("Missing Geyser locale: {}", locale);
        None
    }

    /// Load a language, and English as the fallback, from the files that come with Geyserite
    pub fn load_bundled(locale: &str) {
        let read = |path: &str| {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2)?;
            std::fs::read(root.join("resources").join(path)).ok()
        };
        for locale in ["en_US", locale] {
            Self::load_geyser_locale(locale, read);
        }
    }

    /// Load a locale from a file path (for custom language overrides)
    pub fn load_locale_from_file<P: AsRef<Path>>(locale: &str, path: P) -> std::io::Result<()> {
        let locale = Self::format_locale(locale);
        let content = fs::read_to_string(path)?;
        let translations = Self::parse_properties(&content);

        let mut mappings = LOCALE_MAPPINGS.write().unwrap();
        let existing = mappings.entry(locale).or_insert_with(HashMap::new);

        // Merge with existing translations (override takes precedence)
        for (key, value) in translations {
            existing.insert(key, value);
        }

        Ok(())
    }

    /// Get a formatted language string with the default locale
    pub fn get_locale_string_log(key: &str) -> String {
        Self::get_player_locale_string(key, &Self::get_default_locale(), &[])
    }

    /// Get a formatted language string with the default locale and arguments
    pub fn get_locale_string_log_args(key: &str, args: &[&str]) -> String {
        Self::get_player_locale_string(key, &Self::get_default_locale(), args)
    }

    /// Get a formatted language string with a specific locale
    pub fn get_player_locale_string(key: &str, locale: &str, args: &[&str]) -> String {
        let locale = Self::format_locale(locale);
        let default_locale = Self::get_default_locale();

        let mappings = LOCALE_MAPPINGS.read().unwrap();

        // Try requested locale first
        let mut format_string = mappings
            .get(&locale)
            .and_then(|t| t.get(key))
            .map(|s| s.as_str());

        // Try default locale
        if format_string.is_none() && locale != default_locale {
            format_string = mappings
                .get(&default_locale)
                .and_then(|t| t.get(key))
                .map(|s| s.as_str());
        }

        // Try en_US as last resort
        if format_string.is_none() && default_locale != "en_US" {
            format_string = mappings
                .get("en_US")
                .and_then(|t| t.get(key))
                .map(|s| s.as_str());
        }

        // Return key if not found
        let format_string = match format_string {
            Some(s) => s,
            None => return key.to_string(),
        };

        // Replace & with § for color codes
        Self::format(&format_string.replace('&', "\u{00a7}"), args)
    }

    /// Fills in the arguments. What looks like `{0}` in an argument stays as it is.
    fn format(message: &str, args: &[&str]) -> String {
        let mut formatted = String::with_capacity(message.len());
        let mut rest = message;
        while let Some((before, after)) = rest.split_once('{') {
            formatted += before;
            let argument = after.split_once('}').and_then(|(index, after)| {
                index.parse::<usize>().ok().and_then(|index| args.get(index)).map(|argument| (argument, after))
            });
            match argument {
                Some((argument, after)) => {
                    formatted += argument;
                    rest = after;
                }
                None => {
                    formatted.push('{');
                    rest = after;
                }
            }
        }
        formatted + rest
    }

    /// Parse a .properties file content
    fn parse_properties(content: &str) -> HashMap<String, String> {
        let mut translations = HashMap::new();

        for line in content.lines() {
            let line = line.trim();

            // Skip comments and empty lines
            if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
                continue;
            }

            // Find the first = or : separator
            if let Some(sep_pos) = line.find(|c| c == '=' || c == ':') {
                let key = line[..sep_pos].trim();
                let value = line[sep_pos + 1..].trim();

                if !key.is_empty() {
                    // Handle escape sequences
                    let value = Self::unescape_properties_value(value);
                    translations.insert(key.to_string(), value);
                }
            }
        }

        translations
    }

    /// Unescape .properties file escape sequences
    fn unescape_properties_value(value: &str) -> String {
        let mut result = String::with_capacity(value.len());
        let mut chars = value.chars().peekable();

        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => result.push('\n'),
                    Some('r') => result.push('\r'),
                    Some('t') => result.push('\t'),
                    Some('\\') => result.push('\\'),
                    Some('=') => result.push('='),
                    Some(':') => result.push(':'),
                    Some(' ') => result.push(' '),
                    Some('u') => {
                        // Unicode escape: \uXXXX
                        let mut hex = String::with_capacity(4);
                        for _ in 0..4 {
                            if let Some(&c) = chars.peek() {
                                if c.is_ascii_hexdigit() {
                                    hex.push(chars.next().unwrap());
                                } else {
                                    break;
                                }
                            }
                        }
                        if hex.len() == 4 {
                            if let Ok(code) = u32::from_str_radix(&hex, 16) {
                                if let Some(c) = char::from_u32(code) {
                                    result.push(c);
                                    continue;
                                }
                            }
                        }
                        // Invalid unicode escape, keep as-is
                        result.push_str("\\u");
                        result.push_str(&hex);
                    }
                    Some(other) => {
                        // Unknown escape, keep the backslash
                        result.push('\\');
                        result.push(other);
                    }
                    None => result.push('\\'),
                }
            } else {
                result.push(c);
            }
        }

        result
    }

    /// Format a locale string to the standard form (ll_CC)
    ///
    /// Handles special cases like Norwegian.
    pub fn format_locale(locale: &str) -> String {
        // Check for valid locale format (ll_CC where ll is language, CC is country)
        if locale.len() != 5 || locale.chars().nth(2) != Some('_') {
            return locale.to_string();
        }

        let lower = locale.to_lowercase();

        // Handle Norwegian locale variations
        if lower == "nn_no" || lower == "no_no" {
            return "nb_NO".to_string();
        }

        // Format as ll_CC (lowercase language, uppercase country)
        let language = &locale[0..2];
        let country = &locale[3..5];
        format!("{}_{}", language.to_lowercase(), country.to_uppercase())
    }

    /// Get the system locale
    fn get_system_locale() -> String {
        // Try to get from environment
        if let Ok(lang) = std::env::var("LANG") {
            // LANG is typically like "en_US.UTF-8"
            let lang = lang.split('.').next().unwrap_or(&lang);
            if lang.len() >= 5 {
                return lang.to_string();
            }
        }

        // Try LC_ALL
        if let Ok(lang) = std::env::var("LC_ALL") {
            let lang = lang.split('.').next().unwrap_or(&lang);
            if lang.len() >= 5 {
                return lang.to_string();
            }
        }

        // Default to en_US
        "en_US".to_string()
    }

    /// Check if a locale is loaded
    pub fn is_locale_loaded(locale: &str) -> bool {
        let locale = Self::format_locale(locale);
        LOCALE_MAPPINGS.read().unwrap().contains_key(&locale)
    }

    /// Get the number of loaded locales
    pub fn loaded_count() -> usize {
        LOCALE_MAPPINGS.read().unwrap().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;

    #[test]
    fn test_parse_properties() {
        let content = r#"
# This is a comment
geyser.test.key=Test Value
geyser.test.with_colon: Colon Value
geyser.test.escaped=Line 1\nLine 2

! Another comment style
geyser.test.unicode=Hello \u0057orld
"#;

        let translations = GeyserLocale::parse_properties(content);

        assert_eq!(translations.get("geyser.test.key").unwrap(), "Test Value");
        assert_eq!(
            translations.get("geyser.test.with_colon").unwrap(),
            "Colon Value"
        );
        assert_eq!(
            translations.get("geyser.test.escaped").unwrap(),
            "Line 1\nLine 2"
        );
        assert_eq!(
            translations.get("geyser.test.unicode").unwrap(),
            "Hello World"
        );
    }

    #[test]
    fn test_format_locale() {
        assert_eq!(GeyserLocale::format_locale("en_us"), "en_US");
        assert_eq!(GeyserLocale::format_locale("EN_US"), "en_US");
        assert_eq!(GeyserLocale::format_locale("fr_FR"), "fr_FR");
        assert_eq!(GeyserLocale::format_locale("no_no"), "nb_NO");
        assert_eq!(GeyserLocale::format_locale("nn_no"), "nb_NO");
    }

    #[test]
    #[serial]
    fn test_locale_string_formatting() {
        // Manually insert test translations
        {
            let mut mappings = LOCALE_MAPPINGS.write().unwrap();
            let mut en_us = HashMap::new();
            en_us.insert(
                "geyser.test.simple".to_string(),
                "Simple message".to_string(),
            );
            en_us.insert(
                "geyser.test.args".to_string(),
                "Hello {0}, you have {1} items".to_string(),
            );
            en_us.insert(
                "geyser.test.color".to_string(),
                "&cRed &aGreen &bBlue".to_string(),
            );
            // Other tests need the rest of it
            mappings.entry("en_US".to_string()).or_default().extend(en_us);
        }
        assert_eq!(
            GeyserLocale::get_player_locale_string("geyser.test.simple", "en_US", &[]),
            "Simple message"
        );

        assert_eq!(
            GeyserLocale::get_player_locale_string("geyser.test.args", "en_US", &["Player", "5"]),
            "Hello Player, you have 5 items"
        );

        // Color codes
        let colored = GeyserLocale::get_player_locale_string("geyser.test.color", "en_US", &[]);
        assert!(colored.contains('\u{00a7}')); // Section sign (§)
    }

    #[test]
    #[serial]
    fn test_locale_fallback() {
        // Set up en_US with all translations
        {
            let mut mappings = LOCALE_MAPPINGS.write().unwrap();
            let mut en_us = HashMap::new();
            en_us.insert("key.both".to_string(), "English Both".to_string());
            en_us.insert("key.en_only".to_string(), "English Only".to_string());
            // Other tests need the rest of it
            mappings.entry("en_US".to_string()).or_default().extend(en_us);

            let mut fr_fr = HashMap::new();
            fr_fr.insert("key.both".to_string(), "French Both".to_string());
            mappings.entry("fr_FR".to_string()).or_default().extend(fr_fr);
        }
        // fr_FR has its own translation
        assert_eq!(
            GeyserLocale::get_player_locale_string("key.both", "fr_FR", &[]),
            "French Both"
        );

        // fr_FR falls back to en_US
        assert_eq!(
            GeyserLocale::get_player_locale_string("key.en_only", "fr_FR", &[]),
            "English Only"
        );

        // Unknown key returns the key itself
        assert_eq!(
            GeyserLocale::get_player_locale_string("unknown.key", "fr_FR", &[]),
            "unknown.key"
        );
    }
}
