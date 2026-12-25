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
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use once_cell::sync::Lazy;

/// Constant for "system" locale (use system default)
pub const SYSTEM_LOCALE: &str = "system";

/// Global locale mappings storage
///
/// Maps locale code -> (translation key -> translated string)
static LOCALE_MAPPINGS: Lazy<RwLock<HashMap<String, HashMap<String, String>>>> =
    Lazy::new(|| RwLock::new(HashMap::new()));

/// The folder with translations of the user's own.
static LANGUAGES: RwLock<Option<PathBuf>> = RwLock::new(None);

/// The default locale to use (determined at startup)
static DEFAULT_LOCALE: Lazy<RwLock<String>> = Lazy::new(|| RwLock::new("en_US".to_string()));

/// Geyser locale manager
pub struct GeyserLocale;

impl GeyserLocale {
    /// Loads the language of the system, and English as the fallback. `languages` is a folder in which
    /// users can put translations of their own.
    pub fn init(languages: &Path) {
        *LANGUAGES.write().unwrap() = Some(languages.to_owned());
        Self::load_geyser_locale("en_US").expect("English is one of the resources");
        let system = Self::load_geyser_locale(&Self::get_system_locale());
        *DEFAULT_LOCALE.write().unwrap() = system.unwrap_or_else(|| "en_US".to_owned());
    }

    /// Takes the language of the config, now that it is known.
    pub fn finalize_default_locale(config_locale: &str) {
        if config_locale == SYSTEM_LOCALE {
            // Already loaded
            return;
        }
        match Self::load_geyser_locale(config_locale) {
            Some(loaded) => *DEFAULT_LOCALE.write().unwrap() = loaded,
            None => tracing::warn!("{config_locale} is not a valid Bedrock language."),
        }
    }

    /// Get the current default locale
    pub fn get_default_locale() -> String {
        DEFAULT_LOCALE.read().unwrap().clone()
    }

    /// Loads a language, unless it already is. Returns its name, or `None` if nobody translated Geyser
    /// to it.
    pub fn load_geyser_locale(locale: &str) -> Option<String> {
        let locale = Self::format_locale(locale);
        if LOCALE_MAPPINGS.read().unwrap().contains_key(&locale) {
            return Some(locale);
        }

        let mut translations = HashMap::new();
        if let Some(bundled) = crate::resources::read(&format!("languages/texts/{locale}.properties")) {
            translations = Self::parse_properties(&String::from_utf8_lossy(&bundled));
        }
        // Afterwards, to override any strings that we just added
        let own = LANGUAGES.read().unwrap().as_ref().map(|folder| folder.join(format!("{locale}.properties")));
        if let Some(own) = own.filter(|file| file.is_file()) {
            match fs::read_to_string(own) {
                Ok(own) => translations.extend(Self::parse_properties(&own)),
                Err(error) => tracing::error!("Unable to load custom language override! {error}"),
            }
        }
        if translations.is_empty() {
            tracing::debug!("Missing locale: {locale}");
            return None;
        }
        LOCALE_MAPPINGS.write().unwrap().insert(locale.clone(), translations);
        Some(locale)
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
        let mut message = format_string.replace('&', "\u{00a7}");

        // Replace format arguments ({0}, {1}, etc.)
        for (i, arg) in args.iter().enumerate() {
            message = message.replace(&format!("{{{i}}}"), arg);
        }

        message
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
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn translate(locale: &str, translations: &[(&str, &str)]) {
        let translations = translations.iter().map(|(key, text)| (key.to_string(), text.to_string()));
        LOCALE_MAPPINGS.write().unwrap().entry(locale.to_owned()).or_default().extend(translations);
    }

    #[test]
    fn puts_arguments_and_colors_into_a_text() {
        translate("aa_AA", &[("simple", "It's &aeasy"), ("args", "It's {0}, you have {1} items")]);
        assert_eq!(GeyserLocale::get_player_locale_string("simple", "aa_AA", &[]), "It's §aeasy");
        assert_eq!(GeyserLocale::get_player_locale_string("args", "aa_aa", &["me", "5"]), "It's me, you have 5 items");
    }

    #[test]
    fn falls_back_to_english() {
        GeyserLocale::load_geyser_locale("en_US").unwrap();
        translate("bb_BB", &[("geyser.command.root.geyser", "Translated")]);
        assert_eq!(GeyserLocale::get_player_locale_string("geyser.command.root.geyser", "bb_BB", &[]), "Translated");
        let english = GeyserLocale::get_player_locale_string("geyser.command.not_found", "bb_BB", &[]);
        assert_eq!(english, GeyserLocale::get_player_locale_string("geyser.command.not_found", "en_US", &[]));
        assert_ne!(english, "geyser.command.not_found");
        assert_eq!(GeyserLocale::get_player_locale_string("unknown.key", "bb_BB", &[]), "unknown.key");
        assert_eq!(GeyserLocale::load_geyser_locale("cc_CC"), None);
    }

    #[test]
    fn takes_translations_of_the_user_over_the_bundled_ones() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("de_DE.properties"), "geyser.command.not_found=Gibt es nicht").unwrap();
        *LANGUAGES.write().unwrap() = Some(folder.path().to_owned());
        assert_eq!(GeyserLocale::load_geyser_locale("de_de").as_deref(), Some("de_DE"));
        *LANGUAGES.write().unwrap() = None;
        assert_eq!(GeyserLocale::get_player_locale_string("geyser.command.not_found", "de_DE", &[]), "Gibt es nicht");
        assert_ne!(GeyserLocale::get_player_locale_string("geyser.commands.ping.desc", "de_DE", &[]), "geyser.commands.ping.desc");
    }
}
