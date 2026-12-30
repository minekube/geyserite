//! The translations of Geyser's own texts
//!
//! Ported from: org/geysermc/geyser/text/GeyserLocale.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/text/GeyserLocale.java
//!
//! They are Java `.properties` files. A file of the same name in the `languages` folder next to the
//! config overrides some or all of its texts.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use parking_lot::RwLock;

use super::translations::{Translations, Writer};
use crate::erosion::off_workers;

/// The config value to use the locale of the system
pub const SYSTEM_LOCALE: &str = "system";

const ENGLISH: &str = "en_US";

/// The folder with translations of the user's own.
static LANGUAGES: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Where the texts are written to, so that they don't have to stay in memory.
static FILES: RwLock<Option<PathBuf>> = RwLock::new(None);

/// The translations of every loaded locale. English is always there, the others fall back to it.
static LOCALE_MAPPINGS: LazyLock<RwLock<HashMap<String, Arc<Translations>>>> =
    LazyLock::new(|| RwLock::new(HashMap::from([(ENGLISH.to_string(), read_translations(ENGLISH))])));

static DEFAULT_LOCALE: LazyLock<RwLock<String>> = LazyLock::new(|| RwLock::new(ENGLISH.to_string()));

pub struct GeyserLocale;

impl GeyserLocale {
    /// Loads the locale of the system, and English as the fallback. `languages` is a folder in which
    /// users can put translations of their own. Without a folder for `files` all texts stay in memory.
    pub fn init(languages: &Path, files: Option<&Path>) {
        *LANGUAGES.write() = Some(languages.to_owned());
        *FILES.write() = files.map(Path::to_owned);
        *LOCALE_MAPPINGS.write() = HashMap::from([(ENGLISH.to_string(), read_translations(ENGLISH))]);
        *DEFAULT_LOCALE.write() = Self::load(&system_locale()).unwrap_or_else(|| ENGLISH.to_string());
    }

    /// Takes the locale of the config, now that it is known.
    pub fn finalize_default_locale(config_locale: &str) {
        // The one of the system already is the default
        if config_locale == SYSTEM_LOCALE {
            return;
        }
        match Self::load(config_locale) {
            Some(locale) => *DEFAULT_LOCALE.write() = locale,
            None => tracing::warn!("{config_locale} is not a valid Bedrock language."),
        }
    }

    pub fn get_default_locale() -> String {
        DEFAULT_LOCALE.read().clone()
    }

    /// Loads a locale. Returns its formatted name, None if there are no translations for it.
    pub fn load(locale: &str) -> Option<String> {
        let locale = Self::format_locale(locale);
        if LOCALE_MAPPINGS.read().contains_key(&*locale) {
            return Some(locale.into_owned());
        }
        let translations = off_workers(|| read_translations(&locale));
        if translations.is_empty() {
            tracing::debug!("Missing locale: {locale}");
            return None;
        }
        let locale = locale.into_owned();
        LOCALE_MAPPINGS.write().insert(locale.clone(), translations);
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
        let text = |locale: &str| {
            let translations = LOCALE_MAPPINGS.read().get(locale).cloned();
            translations?.get(key)
        };
        let text =
            text(&Self::format_locale(locale)).or_else(|| text(&Self::get_default_locale())).or_else(|| text(ENGLISH));
        match text {
            Some(text) => insert_arguments(&text.replace('&', "§"), args),
            None => key.to_string(),
        }
    }

    /// Format a locale like `ll_CC`, where ll is the language and CC the country. Clients send it like that, so
    /// it is only copied if it has to be changed.
    pub fn format_locale(locale: &str) -> Cow<'_, str> {
        match locale.split_once('_') {
            Some((language, country)) if language.len() == 2 && country.len() == 2 => {
                let is_formatted = language.bytes().all(|byte| byte.is_ascii_lowercase())
                    && country.bytes().all(|byte| byte.is_ascii_uppercase());
                if is_formatted && country != "NO" {
                    return locale.into();
                }
                let language = language.to_lowercase();
                let country = country.to_uppercase();
                // See https://en.wikipedia.org/wiki/List_of_ISO_639_language_codes - covers the special case that is norwegian
                if country == "NO" && (language == "nn" || language == "no") {
                    return "nb_NO".into();
                }
                format!("{language}_{country}").into()
            }
            _ => locale.into(),
        }
    }
}

/// The locale of the system like `en_US`
#[cfg(windows)]
fn system_locale() -> String {
    geyserite_windows::locale::of_the_user().unwrap_or_else(|| ENGLISH.to_string())
}

/// The locale of the system like `en_US`
#[cfg(not(windows))]
fn system_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
        .and_then(|value| value.split(['.', '@']).next().map(str::to_string))
        .unwrap_or_else(|| ENGLISH.to_string())
}

/// The translations that come with Geyserite, with the ones of the user on top
fn read_translations(locale: &str) -> Arc<Translations> {
    // The locale comes from the client, only names of a locale may become a path
    if !locale.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Arc::default();
    }
    let file = format!("{locale}.properties");
    let mut translations = crate::resources::read(&format!("languages/texts/{file}"))
        .map(|bundled| parse_properties(&String::from_utf8_lossy(&bundled)))
        .unwrap_or_default();
    let own = LANGUAGES.read().as_ref().map(|folder| folder.join(file));
    if let Some(own) = own.filter(|own| own.is_file()) {
        match std::fs::read_to_string(own) {
            Ok(content) => translations.extend(parse_properties(&content)),
            Err(error) => tracing::error!(%error, "Unable to load custom language override!"),
        }
    }
    if translations.is_empty() {
        return Arc::default();
    }
    let folder = FILES.read().clone();
    let add_all = |writer: &mut Writer| translations.iter().try_for_each(|(key, text)| writer.add(key, text));
    let translations = Translations::new(folder.as_deref(), add_all);
    Arc::new(translations.expect("nothing can fail in memory"))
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
fn parse_properties(content: &str) -> Vec<(String, String)> {
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\u{c}');
    let mut translations = Vec::new();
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
        translations.push((unescape(key), unescape(value)));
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
    use std::collections::HashSet;

    use crate::command::{CommandRegistry, DEFAULT_ROOT_COMMAND};
    use crate::event::GeyserEventBus;
    use crate::permissions::Permissions;

    /// All Rust files below a folder
    fn rust_files(folder: &Path, files: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                rust_files(&path, files);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }

    /// Permissions look like texts, too. Some texts even start like those of the commands.
    fn permissions() -> impl Fn(&str) -> bool {
        let folder = tempfile::tempdir().unwrap();
        let registry = CommandRegistry::new(Vec::new(), &[], &GeyserEventBus::new(), folder.path());
        let commands = registry.commands(DEFAULT_ROOT_COMMAND).iter().map(|command| command.permission.clone());
        let mut known: HashSet<String> = commands.collect();
        // The first command is only there with extensions, which have permissions of their own, the
        // second one is added by `geyserite-standalone`, and the third one is for `extras.menu`
        let others = [
            "geyser.command.extensions",
            "geyser.command.profile",
            "geyser.command.menu",
            Permissions::SERVER_SETTINGS,
        ];
        known.extend(others.map(str::to_owned));
        // The bracket is there because the test reads this file, too
        move |key| {
            known.contains(key)
                || ["geyser.command.exthelp.{", "geyser.extension."].iter().any(|start| key.starts_with(start))
        }
    }

    /// Players see the key of a text that is missing, which happens when the translations are too old.
    #[test]
    fn every_text_we_name_exists() {
        let english = parse_properties(&crate::resources::text(&format!("languages/texts/{ENGLISH}.properties")));
        let is_permission = permissions();
        assert!(is_permission("geyser.command.list") && !is_permission("geyser.command.not_found"));
        let string = regex::Regex::new(r#""(?:[^"\\]|\\.)*""#).unwrap();
        let key = regex::Regex::new(r"\bgeyser(?:\.[\w{}]+){2,}").unwrap();
        let mut files = Vec::new();
        for name in ["geyserite-core", "geyserite-standalone"] {
            rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name).join("src"), &mut files);
        }
        let mut found = 0;
        let mut missing = Vec::new();
        for file in files {
            let source = std::fs::read_to_string(&file).unwrap();
            for line in source.lines().filter(|line| !line.trim_start().starts_with("//")) {
                for string in string.find_iter(line) {
                    let string = string.as_str().replace("\\n", " ");
                    for key in key.find_iter(&string).map(|key| key.as_str()) {
                        // Some have a part that is filled in: `geyser.commands.{name}.desc`
                        let parts: Vec<&str> = key.split(['{', '}']).step_by(2).collect();
                        let fits = |text: &String| match parts[..] {
                            [whole] => text == whole,
                            _ => text.starts_with(parts[0]) && text.ends_with(parts[parts.len() - 1]),
                        };
                        let exists = english.iter().any(|(key, _)| fits(key));
                        found += usize::from(exists);
                        if !exists && !is_permission(key) {
                            missing.push(format!("{key} in {}", file.display()));
                        }
                    }
                }
            }
        }
        assert!(missing.is_empty(), "there are no texts {missing:#?}");
        assert!(found > 100, "found only {found}, so this test looks in the wrong place");
    }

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
        assert_eq!(translations, expected.map(|(key, value)| (key.to_string(), value.to_string())));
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
        assert_eq!(GeyserLocale::format_locale("nb_NO"), "nb_NO");
    }

    #[test]
    fn a_language_is_found_without_copying_its_name() {
        use crate::test_allocator::allocations;

        for locale in ["en_US", "xx", "en"] {
            assert_eq!(allocations(|| _ = GeyserLocale::format_locale(locale)), 0, "{locale}");
        }
        GeyserLocale::load("en_US").unwrap();
        let key = "geyser.commands.ping.desc";
        let translations = LOCALE_MAPPINGS.read()[ENGLISH].clone();
        // Reading the text, and then the one with the right formats
        let reading = allocations(|| _ = translations.get(key));
        let all = allocations(|| _ = GeyserLocale::get_player_locale_string(key, "en_US", &[]));
        assert!(all <= reading + 2, "{all} instead of {reading}");
    }

    #[test]
    fn arguments_are_inserted_once() {
        assert_eq!(insert_arguments("{1} isn't {0} {2} {x} {", &["{1}", "b"]), "b isn't {1} {2} {x} {");
    }

    #[test]
    fn bundled_locales_can_be_loaded() {
        for locale in ["af_ZA", "de_DE", "en_US", "nb_NO", "zh_TW"] {
            assert_eq!(GeyserLocale::load(&locale.to_lowercase()).as_deref(), Some(locale));
        }
        assert_eq!(GeyserLocale::load("../../etc"), None);
        assert_eq!(GeyserLocale::load("xx_XX"), None);
    }

    #[test]
    fn takes_translations_of_the_user_over_the_bundled_ones() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("fr_FR.properties"), "geyser.command.not_found=Rien").unwrap();
        *LANGUAGES.write() = Some(folder.path().to_owned());
        assert_eq!(GeyserLocale::load("fr_fr").as_deref(), Some("fr_FR"));
        *LANGUAGES.write() = None;
        assert_eq!(GeyserLocale::get_player_locale_string("geyser.command.not_found", "fr_FR", &[]), "Rien");
        let ping = "geyser.commands.ping.desc";
        assert_ne!(GeyserLocale::get_player_locale_string(ping, "fr_FR", &[]), ping);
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

    /// Panics are caught and the game goes on
    #[test]
    fn texts_are_still_there_after_a_panic() {
        std::thread::spawn(|| {
            let _held = LOCALE_MAPPINGS.write();
            panic!("on purpose");
        })
        .join()
        .unwrap_err();
        assert_eq!(GeyserLocale::load("en_us").as_deref(), Some(ENGLISH));
    }
}
