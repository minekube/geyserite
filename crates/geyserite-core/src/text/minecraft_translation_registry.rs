//! Minecraft translation registry for mapping translation keys to locale data
//!
//! Ported from: org/geysermc/geyser/text/MinecraftTranslationRegistry.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/text/MinecraftTranslationRegistry.java

use crate::text::minecraft_locale::MinecraftLocale;
use regex::Regex;

/// Registry for translating Minecraft translation keys
pub struct MinecraftTranslationRegistry {
    /// Pattern for `%s` style replacements
    string_replacement: Regex,
    /// Pattern for `%1$s` style positional replacements
    positional_string_replacement: Regex,
    /// Pattern for escaping curly braces
    escape_braces: Regex,
}

impl MinecraftTranslationRegistry {
    /// Creates a new translation registry
    pub fn new() -> Self {
        Self {
            string_replacement: Regex::new("%s").unwrap(),
            positional_string_replacement: Regex::new(r"%([0-9]+)\$s").unwrap(),
            escape_braces: Regex::new(r"\{+['\{]+\{+|\{+").unwrap(),
        }
    }

    /// Translates a key with a given locale
    pub fn translate(&self, key: &str, locale: &str) -> Option<String> {
        self.translate_with_fallback(key, None, locale)
    }

    /// Translates a key with a fallback and locale
    pub fn translate_with_fallback(
        &self,
        key: &str,
        fallback: Option<&str>,
        locale: &str,
    ) -> Option<String> {
        // Get the locale string
        let mut locale_string = MinecraftLocale::get_locale_string_if_present(key, locale);

        if locale_string.is_none() {
            if let Some(fb) = fallback {
                // Fallback strings will still have their params inserted
                locale_string = Some(fb.to_string());
            } else {
                // The original translation will be translated
                return None;
            }
        }

        let mut locale_string = locale_string.unwrap();

        // Replace single quote instances which get lost in MessageFormat otherwise
        locale_string = locale_string.replace('\'', "''");

        // Escape all left curly brackets with single quote
        locale_string = self
            .escape_braces
            .replace_all(&locale_string, |caps: &regex::Captures| {
                format!("'{}'", &caps[0])
            })
            .to_string();

        // Replace the `%s` with numbered inserts `{0}`
        let mut counter = 0;
        locale_string = self
            .string_replacement
            .replace_all(&locale_string, |_caps: &regex::Captures| {
                let result = format!("{{{}}}", counter);
                counter += 1;
                result
            })
            .to_string();

        // Replace the `%x$s` with numbered inserts `{x}`
        locale_string = self
            .positional_string_replacement
            .replace_all(&locale_string, |caps: &regex::Captures| {
                let position: usize = caps[1].parse().unwrap_or(1);
                format!("{{{}}}", position - 1)
            })
            .to_string();

        Some(locale_string)
    }
}

impl Default for MinecraftTranslationRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_string_replacement() {
        let registry = MinecraftTranslationRegistry::new();

        // Simulate locale string "Hello %s, you have %s messages"
        let input = "Hello %s, you have %s messages";
        let result = registry
            .string_replacement
            .replace_all(input, |_caps: &regex::Captures| {
                static mut COUNTER: usize = 0;
                unsafe {
                    let result = format!("{{{}}}", COUNTER);
                    COUNTER += 1;
                    result
                }
            });

        // Should become "Hello {0}, you have {1} messages"
        assert!(result.contains("{0}"));
        assert!(result.contains("{1}"));
    }

    #[test]
    fn test_positional_replacement() {
        let registry = MinecraftTranslationRegistry::new();

        // Simulate locale string "Item %2$s found in slot %1$s"
        let input = "Item %2$s found in slot %1$s";
        let result = registry
            .positional_string_replacement
            .replace_all(input, |caps: &regex::Captures| {
                let position: usize = caps[1].parse().unwrap_or(1);
                format!("{{{}}}", position - 1)
            });

        // Should become "Item {1} found in slot {0}"
        assert_eq!(result, "Item {1} found in slot {0}");
    }

    #[test]
    fn test_single_quote_escaping() {
        let input = "Don't panic";
        let result = input.replace('\'', "''");
        assert_eq!(result, "Don''t panic");
    }
}
