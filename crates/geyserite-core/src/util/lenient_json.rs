//! Reads JSON as Gson does, which Java Geyser uses for mappings files, the textures of heads and the manifests of
//! resource packs
//!
//! It is always lenient there: comments, texts without quotes or with single ones, `;` instead of `,`,
//! `=` instead of `:` and commas too many in a list are fine. Only behind the end it is strict.
//!
//! No Java counterpart: Geyser gets this from the library Gson.

use serde_json::{Map, Number, Value};

/// The limit of Gson
const MAX_DEPTH: usize = 255;
const SPACES: [char; 4] = [' ', '\n', '\r', '\t'];

pub fn parse(json: &str) -> Result<Value, String> {
    let json = json.strip_prefix('\u{feff}').unwrap_or(json);
    let mut reader = Reader { rest: json };
    let result = reader.document();
    result.map_err(|error| {
        let read = &json[..json.len() - reader.rest.len()];
        let line = read.rsplit('\n').next().unwrap_or_default();
        format!("{error} at line {} column {}", read.matches('\n').count() + 1, line.chars().count() + 1)
    })
}

struct Reader<'a> {
    rest: &'a str,
}

impl<'a> Reader<'a> {
    fn document(&mut self) -> Result<Value, String> {
        self.skip_space()?;
        // Some websites start with it, so that nobody can run their JSON as a script
        self.rest = self.rest.strip_prefix(")]}'\n").unwrap_or(self.rest);
        self.skip_space()?;
        if self.rest.is_empty() {
            return Ok(Value::Null);
        }
        let value = self.value(0)?;
        self.rest = self.rest.trim_start_matches(SPACES);
        // Java doesn't look at what comes after null
        if self.rest.is_empty() || value.is_null() {
            Ok(value)
        } else {
            Err("Did not consume the entire document".into())
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, String> {
        if depth > MAX_DEPTH {
            return Err(format!("Nesting limit {MAX_DEPTH} reached"));
        }
        self.skip_space()?;
        if self.takes('{') {
            return self.object(depth).map(Value::Object);
        }
        if self.takes('[') {
            return self.array(depth).map(Value::Array);
        }
        if let Some(text) = self.quoted()? {
            return Ok(Value::String(text));
        }
        let text = self.unquoted()?;
        Ok(match text {
            _ if text.eq_ignore_ascii_case("null") => Value::Null,
            _ if text.eq_ignore_ascii_case("true") => Value::Bool(true),
            _ if text.eq_ignore_ascii_case("false") => Value::Bool(false),
            _ => text.parse::<Number>().map_or_else(|_| text.into(), Value::Number),
        })
    }

    fn array(&mut self, depth: usize) -> Result<Vec<Value>, String> {
        let mut array = Vec::new();
        self.skip_space()?;
        if self.takes(']') {
            return Ok(array);
        }
        loop {
            self.skip_space()?;
            // Nothing between two commas, or after the last one, is null
            let is_empty = self.rest.starts_with([',', ';', ']']);
            array.push(if is_empty { Value::Null } else { self.value(depth + 1)? });
            self.skip_space()?;
            if self.takes(']') {
                return Ok(array);
            }
            if !self.takes(',') && !self.takes(';') {
                return Err("Unterminated array".into());
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Map<String, Value>, String> {
        let mut object = Map::new();
        self.skip_space()?;
        if self.takes('}') {
            return Ok(object);
        }
        loop {
            self.skip_space()?;
            let name = match self.quoted()? {
                Some(name) => name,
                None => self.unquoted().map_err(|_| "Expected name")?.to_owned(),
            };
            self.skip_space()?;
            if self.takes('=') {
                self.takes('>');
            } else if !self.takes(':') {
                return Err("Expected ':'".into());
            }
            object.insert(name, self.value(depth + 1)?);
            self.skip_space()?;
            if self.takes('}') {
                return Ok(object);
            }
            if !self.takes(',') && !self.takes(';') {
                return Err("Unterminated object".into());
            }
        }
    }

    fn takes(&mut self, char: char) -> bool {
        let rest = self.rest.strip_prefix(char);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    /// Skips spaces and comments
    fn skip_space(&mut self) -> Result<(), String> {
        loop {
            self.rest = self.rest.trim_start_matches(SPACES);
            if let Some(comment) = self.rest.strip_prefix("/*") {
                let end = comment.find("*/").ok_or("Unterminated comment")?;
                self.rest = &comment[end + 2..];
            } else if self.rest.starts_with("//") || self.rest.starts_with('#') {
                self.rest = &self.rest[self.rest.find(['\n', '\r']).unwrap_or(self.rest.len())..];
            } else {
                return Ok(());
            }
        }
    }

    /// A text in one of both quotes, if there is one. It can have line breaks and tabs.
    fn quoted(&mut self) -> Result<Option<String>, String> {
        let Some(quote) = self.rest.chars().next().filter(|char| matches!(char, '"' | '\'')) else {
            return Ok(None);
        };
        self.takes(quote);
        // Characters outside of the first 65,536 are two escapes
        let mut text = Vec::new();
        loop {
            let char = self.next().ok_or("Unterminated string")?;
            if char == quote {
                return Ok(Some(String::from_utf16_lossy(&text)));
            }
            let char = if char == '\\' { self.escape()? } else { Ok(char) };
            match char {
                Ok(char) => text.extend_from_slice(char.encode_utf16(&mut [0; 2])),
                Err(unit) => text.push(unit),
            }
        }
    }

    /// What a `\` stands for, a character or a half of one
    fn escape(&mut self) -> Result<Result<char, u16>, String> {
        Ok(Ok(match self.next().ok_or("Unterminated escape sequence")? {
            'u' => {
                let digits = self.rest.get(..4).filter(|digits| digits.bytes().all(|it| it.is_ascii_hexdigit()));
                let unit = digits.and_then(|digits| u16::from_str_radix(digits, 16).ok());
                let unit = unit.ok_or("Malformed Unicode escape")?;
                self.rest = &self.rest[4..];
                return Ok(Err(unit));
            }
            't' => '\t',
            'b' => '\u{8}',
            'n' => '\n',
            'r' => '\r',
            'f' => '\u{c}',
            char @ ('\n' | '\'' | '"' | '\\' | '/') => char,
            _ => return Err("Invalid escape sequence".into()),
        }))
    }

    /// Everything up to the next character with a meaning
    fn unquoted(&mut self) -> Result<&'a str, String> {
        const ENDS: &[char] = &['/', '\\', ';', '#', '=', '{', '}', '[', ']', ':', ',', ' ', '\t', '\u{c}', '\r', '\n'];
        let (text, rest) = self.rest.split_at(self.rest.find(ENDS).unwrap_or(self.rest.len()));
        if text.is_empty() {
            let error = if rest.is_empty() { "End of input" } else { "Expected value" };
            return Err(error.into());
        }
        self.rest = rest;
        Ok(text)
    }

    fn next(&mut self) -> Option<char> {
        let mut chars = self.rest.chars();
        let next = chars.next();
        self.rest = chars.as_str();
        next
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn valid_json_stays_what_it_is() {
        for json in [
            r#"{"a": [1, -2.5, 1e3, true, false, null, "b", {}, []], "ä": "\u00e4\ud83d\ude00\n\"\\\/"}"#,
            "[]",
            " 1 ",
            r#""text""#,
        ] {
            assert_eq!(parse(json).unwrap(), serde_json::from_str::<Value>(json).unwrap(), "{json}");
        }
    }

    #[test]
    fn what_gson_allows() {
        for (json, expected) in [
            ("[1, 2,]", json!([1, 2, null])),
            ("[,]", json!([null, null])),
            (" // nothing", json!(null)),
            ("null and more", json!(null)),
            (")]}'\n[1]", json!([1])),
            ("[1; 2]", json!([1, 2])),
            ("{'a': 'it\\'s \"b\"', c = d; e => 1}", json!({ "a": "it's \"b\"", "c": "d", "e": 1 })),
            ("{minecraft: TRUE, b: 01, c: 1.5.2}", json!({ "minecraft": true, "b": "01", "c": "1.5.2" })),
            ("[\"a\tb\nc\"]", json!(["a\tb\nc"])),
            ("{\"a\": 1, \"a\": 2}", json!({ "a": 2 })),
            (
                "\u{feff}// first\n{ # second\n \"a//b\": \"#1 \\\" /* no */\", /* more\n lines */ \"ä\": 1 }\n",
                json!({ "a//b": "#1 \" /* no */", "ä": 1 }),
            ),
        ] {
            assert_eq!(parse(json).unwrap(), expected, "{json}");
        }
    }

    #[test]
    fn what_gson_refuses() {
        for (json, error) in [
            ("[1,", "End of input at line 1 column 4"),
            ("{\"a\": 1,}", "Expected name at line 1 column 9"),
            ("{\n \"a\": 1\n \"b\": 2}", "Unterminated object at line 3 column 2"),
            ("[1", "Unterminated array at line 1 column 3"),
            ("{} {}", "Did not consume the entire document at line 1 column 4"),
            ("{} // the end", "Did not consume the entire document at line 1 column 4"),
            ("{\"a\"}", "Expected ':' at line 1 column 5"),
            ("{\"a\": }", "Expected value at line 1 column 7"),
            ("/* a", "Unterminated comment at line 1 column 1"),
            ("\"a", "Unterminated string at line 1 column 3"),
            (r#""\x""#, "Invalid escape sequence at line 1 column 4"),
            (r#""\u12ä4""#, "Malformed Unicode escape at line 1 column 4"),
        ] {
            assert_eq!(parse(json), Err(error.to_owned()), "{json}");
        }
        assert!(parse(&"[".repeat(1_000_000)).unwrap_err().starts_with("Nesting limit 255 reached"));
    }
}
