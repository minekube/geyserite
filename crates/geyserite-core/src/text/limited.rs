//! Texts for the log that cannot become too long.
//!
//! No Java counterpart: Java writes messages of any length to its log.

use std::fmt::{self, Display, Write};

/// How much of a text the log shows if a server or a player decides what is in it, in bytes
pub const BRIEF: usize = 1024;

/// The beginning of a text. The rest is never in memory.
#[derive(Debug, Default)]
pub struct Limited {
    pub text: String,
    /// How many bytes are not in it
    pub missing: usize,
}

impl Limited {
    /// In bytes. A Java server can make texts as large as its packets, and programs that read our output
    /// line by line give up at a line that is too long for them.
    pub const LIMIT: usize = 16 * 1024;

    /// Control characters would let players change what the terminal shows.
    pub fn finish(self) -> String {
        let Self { mut text, missing } = self;
        text.retain(|character| !character.is_control() || matches!(character, '\n' | '\t'));
        if missing > 0 {
            // Writing to a string cannot fail
            let _ = write!(text, "... ({missing} more bytes)");
        }
        text
    }
}

impl Write for Limited {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        let mut end = if self.missing > 0 { 0 } else { text.len().min(Self::LIMIT - self.text.len()) };
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        self.text.push_str(&text[..end]);
        self.missing += text.len() - end;
        Ok(())
    }
}

/// The start of a text of a server or a player for the log. The rest isn't even written: a packet with everything in
/// it can have many megabytes. Control characters are escaped, as a line break could make up lines of the log.
pub fn brief(text: impl Display) -> String {
    struct Start(String);
    impl Write for Start {
        fn write_str(&mut self, text: &str) -> fmt::Result {
            text.chars().try_for_each(|character| self.write_char(character))
        }

        fn write_char(&mut self, character: char) -> fmt::Result {
            let before = self.0.len();
            if character.is_control() {
                self.0.extend(character.escape_default());
            } else {
                self.0.push(character);
            }
            if self.0.len() > BRIEF {
                self.0.truncate(before);
                return Err(fmt::Error);
            }
            Ok(())
        }
    }
    let mut start = Start(String::new());
    if write!(start, "{text}").is_err() {
        start.0.push_str("...");
    }
    start.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_are_cut() {
        assert_eq!(brief("short"), "short");
        let long = "\u{20ac}".repeat(BRIEF);
        let cut = brief(format_args!("a{long}"));
        assert!(cut.starts_with("a\u{20ac}") && cut.ends_with("\u{20ac}..."), "{cut}");
        assert!((BRIEF - 3..=BRIEF + 3).contains(&cut.len()));
        // Many short pieces, as from a list
        assert_eq!(brief(format_args!("{:?}", vec![1; 1_000_000])).len(), BRIEF + 3);
        assert!(brief("\n".repeat(BRIEF)).len() <= BRIEF + 3);
    }

    #[test]
    fn nobody_can_make_up_a_line_of_the_log() {
        assert_eq!(brief("a\r\n[INFO] b\u{1b}[2J\u{85}\u{e4}"), "a\\r\\n[INFO] b\\u{1b}[2J\\u{85}\u{e4}");
    }
}
