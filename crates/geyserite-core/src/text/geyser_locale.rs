//! The translations of Geyser's own texts
//!
//! Ported from: org/geysermc/geyser/text/GeyserLocale.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/text/GeyserLocale.java
//!
//! They are Java `.properties` files. A file of the same name in the `languages` folder next to the
//! config overrides some or all of its texts.

use std::collections::HashMap;
use std::sync::RwLock;

use once_cell::sync::Lazy;

use crate::geyser::Geyser;

/// The config value to use the locale of the system
pub const SYSTEM_LOCALE: &str = "system";

const ENGLISH: &str = "en_US";

type Translations = HashMap<String, String>;

macro_rules! bundled {
    ($($locale:ident),*) => {
        &[$((
            stringify!($locale),
            include_str!(concat!("../../../../resources/languages/texts/", stringify!($locale), ".properties")),
        )),*]
    };
}

#[rustfmt::skip]
const BUNDLED: &[(&str, &str)] = bundled![
    af_ZA, ar_SA, be_BY, bg_BG, cs_CZ, da_DK, de_DE, el_GR, en_GB, en_US,
    es_ES, es_MX, fa_IR, fi_FI, fr_CA, fr_FR, he_IL, hi_IN, hu_HU, id_ID,
    it_IT, ja_JP, ko_KR, nb_NO, nl_NL, pl_PL, pt_BR, pt_PT, ro_RO, ru_RU,
    sk_SK, sv_SE, tr_TR, uk_UA, vi_VN, zh_CN, zh_TW
];

/// The translations of every loaded locale. English is always there, the others fall back to it.
static LOCALE_MAPPINGS: Lazy<RwLock<HashMap<String, Translations>>> =
    Lazy::new(|| RwLock::new(HashMap::from([(ENGLISH.to_string(), read_translations(ENGLISH))])));

static DEFAULT_LOCALE: Lazy<RwLock<String>> = Lazy::new(|| RwLock::new(ENGLISH.to_string()));

pub struct GeyserLocale;

impl GeyserLocale {
    /// Sets the default locale to the one in the config, or the one of the system
    pub fn init(config_locale: &str) {
        let system = Self::load(&system_locale());
        let configured = if config_locale == SYSTEM_LOCALE { None } else { Self::load(config_locale) };
        if config_locale != SYSTEM_LOCALE && configured.is_none() && system.is_none() {
            tracing::warn!("{} is not a valid Bedrock language.", system_locale());
        }
        if let Some(locale) = configured.or(system) {
            *DEFAULT_LOCALE.write().unwrap() = locale;
        }
    }

    pub fn get_default_locale() -> String {
        DEFAULT_LOCALE.read().unwrap().clone()
    }

    /// Loads a locale. Returns its formatted name, None if there are no translations for it.
    pub fn load(locale: &str) -> Option<String> {
        let locale = Self::format_locale(locale);
        if LOCALE_MAPPINGS.read().unwrap().contains_key(&locale) {
            return Some(locale);
        }
        let translations = read_translations(&locale);
        if translations.is_empty() {
            tracing::debug!("Missing locale: {locale}");
            return None;
        }
        LOCALE_MAPPINGS.write().unwrap().insert(locale.clone(), translations);
        Some(locale)
    }

    /// Get a formatted language string with the default locale
    pub fn get_locale_string_log(key: &str) -> String {
        Self::get_locale_string_log_args(key, &[])
    }

    /// Get a formatted language string with the default locale and arguments
    pub fn get_locale_string_log_args(key: &str, args: &[&str]) -> String {
        Self::get_player_locale_string(key, &Self::get_default_locale(), args)
    }

    /// Get a formatted language string. A text that doesn't exist in any of the locales is its key.
    pub fn get_player_locale_string(key: &str, locale: &str, args: &[&str]) -> String {
        let mappings = LOCALE_MAPPINGS.read().unwrap();
        let locales = [&Self::format_locale(locale), &Self::get_default_locale(), ENGLISH];
        let text = locales.iter().find_map(|locale| mappings.get(*locale)?.get(key));
        match text {
            Some(text) => insert_arguments(&text.replace('&', "§"), args),
            None => key.to_string(),
        }
    }

    /// Format a locale like `ll_CC`, where ll is the language and CC the country
    pub fn format_locale(locale: &str) -> String {
        match locale.split_once('_') {
            Some((language, country)) if language.len() == 2 && country.len() == 2 => {
                let language = language.to_lowercase();
                let country = country.to_uppercase();
                // See https://en.wikipedia.org/wiki/List_of_ISO_639_language_codes - covers the special case that is norwegian
                if country == "NO" && (language == "nn" || language == "no") {
                    return "nb_NO".to_string();
                }
                format!("{language}_{country}")
            }
            _ => locale.to_string(),
        }
    }
}

/// The locale of the system like `en_US`
fn system_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
        .and_then(|value| value.split(['.', '@']).next().map(str::to_string))
        .unwrap_or_else(|| ENGLISH.to_string())
}

/// The translations that come with Geyserite, with the ones of the user on top
fn read_translations(locale: &str) -> Translations {
    let mut translations = BUNDLED
        .iter()
        .find(|(name, _)| *name == locale)
        .map(|(_, content)| parse_properties(content))
        .unwrap_or_default();
    // The locale comes from the client, only names of a locale may become a path
    if let (Some(geyser), true) = (Geyser::try_instance(), locale.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) {
        let path = geyser.config_folder().join("languages").join(format!("{locale}.properties"));
        if path.exists() {
            match std::fs::read_to_string(path) {
                Ok(content) => translations.extend(parse_properties(&content)),
                Err(error) => tracing::error!(%error, "Unable to load custom language override!"),
            }
        }
    }
    translations
}

/// Replaces `{0}` with the first argument and so on, like Java's `MessageFormat`
fn insert_arguments(text: &str, args: &[&str]) -> String {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let placeholder = rest[start + 1..].split_once('}');
        let argument = placeholder.and_then(|(index, after)| Some((args.get(index.parse::<usize>().ok()?)?, after)));
        match argument {
            Some((argument, after)) => {
                output.push_str(&rest[..start]);
                output.push_str(argument);
                rest = after;
            }
            None => {
                output.push_str(&rest[..=start]);
                rest = &rest[start + 1..];
            }
        }
    }
    output + rest
}

/// Reads the content of a `.properties` file
///
/// Ported from: `java.util.Properties.load(Reader)`
fn parse_properties(content: &str) -> Translations {
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\u{c}');
    let mut translations = Translations::new();
    let mut lines = content.lines();
    while let Some(line) = lines.next() {
        let mut line = line.trim_start_matches(is_space).to_string();
        if line.is_empty() || line.starts_with(['#', '!']) {
            continue;
        }
        // A backslash at the end continues the line, unless it's escaped itself
        while line.bytes().rev().take_while(|c| *c == b'\\').count() % 2 == 1 {
            line.pop();
            match lines.next() {
                Some(next) => line.push_str(next.trim_start_matches(is_space)),
                None => break,
            }
        }

        let mut escaped = false;
        let key_end = line.find(|c| {
            let ends = !escaped && (matches!(c, '=' | ':') || is_space(c));
            escaped = !escaped && c == '\\';
            ends
        });
        let (key, value) = line.split_at(key_end.unwrap_or(line.len()));
        let value = value.trim_start_matches(is_space);
        let value = value.strip_prefix(['=', ':']).unwrap_or(value).trim_start_matches(is_space);
        translations.insert(unescape(key), unescape(value));
    }
    translations
}

fn unescape(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            output.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => output.push('\n'),
            Some('r') => output.push('\r'),
            Some('t') => output.push('\t'),
            Some('f') => output.push('\u{c}'),
            Some('u') => {
                let digits = chars.as_str().get(..4).unwrap_or_default();
                if let Some(c) = u32::from_str_radix(digits, 16).ok().and_then(char::from_u32) {
                    output.push(c);
                    chars.nth(3);
                }
            }
            Some(c) => output.push(c),
            None => {}
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn properties_are_read_like_java() {
        let content = "# A comment\n\
            ! Another = one\n\
            \n\
            simple=a value\n\
            \x20 spaces  :  around \n\
            no.value\n\
            words are the value\n\
            escaped\\=key=\\u0048i\\n\\'\\a\\\\\n\
            long=one \\\n   two\r\n\
            last=1=2";
        let translations = parse_properties(content);
        let expected = [
            ("simple", "a value"),
            ("spaces", "around "),
            ("no.value", ""),
            ("words", "are the value"),
            ("escaped=key", "Hi\n'a\\"),
            ("long", "one two"),
            ("last", "1=2"),
        ];
        assert_eq!(translations, expected.map(|(key, value)| (key.into(), value.into())).into());
    }

    #[test]
    fn locales_have_one_name() {
        for (locale, formatted) in [
            ("en_us", "en_US"),
            ("EN_US", "en_US"),
            ("fr_FR", "fr_FR"),
            ("no_no", "nb_NO"),
            ("nn_no", "nb_NO"),
            ("en", "en"),
            ("english", "english"),
        ] {
            assert_eq!(GeyserLocale::format_locale(locale), formatted);
        }
    }

    #[test]
    fn arguments_are_inserted_once() {
        assert_eq!(insert_arguments("{1} isn't {0} {2} {x} {", &["{1}", "b"]), "b isn't {1} {2} {x} {");
    }

    #[test]
    fn every_bundled_locale_can_be_loaded() {
        for (locale, _) in BUNDLED {
            assert_eq!(GeyserLocale::load(&locale.to_lowercase()).as_deref(), Some(*locale));
        }
        assert_eq!(GeyserLocale::load("../../etc"), None);
        assert_eq!(GeyserLocale::load("xx_XX"), None);
    }

    #[test]
    fn texts_fall_back_to_english_and_then_to_their_key() {
        let key = "geyser.chat.too_long";
        let english = GeyserLocale::get_player_locale_string(key, "en_us", &["300"]);
        assert!(english.contains("300"), "{english}");
        assert_eq!(GeyserLocale::get_player_locale_string(key, "xx_XX", &["300"]), english);

        GeyserLocale::load("de_DE");
        assert_ne!(GeyserLocale::get_player_locale_string(key, "de_de", &["300"]), english);
        assert_eq!(GeyserLocale::get_player_locale_string("unknown.key", "de_DE", &[]), "unknown.key");
    }
}
