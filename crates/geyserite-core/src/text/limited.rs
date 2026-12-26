//! Texts for the log that cannot become too long.
//!
//! No Java counterpart: Java writes messages of any length to its log.

use std::fmt::Write;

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
