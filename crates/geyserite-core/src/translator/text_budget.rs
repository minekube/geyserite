//! How long the texts of the server can become.
//!
//! A small component can be a text of any length: translations show an argument more than once, so
//! nested ones double it at every level, and every line gets its formats again. What doesn't fit here
//! is cut off.
//!
//! No Java counterpart: Java works on that until its memory is full, and then loses the packet.

use std::cell::Cell;

use super::text::COLOR_ESCAPE;

/// The bytes of a reset, a color and all decorations. A text can have them at its start and in every
/// new line.
const FORMATS_SIZE: usize = 15;

/// How many bytes of components can be looked at for a byte that is written. Some show nothing.
const WORK_FACTOR: usize = 4;

/// In bytes of the converted texts
#[derive(Clone, Copy)]
pub struct TextBudget {
    /// For all texts
    room: usize,
    /// For each of them
    text_room: usize,
    work: usize,
}

thread_local! {
    /// What is left for the texts that belong together. Texts are converted without any await.
    static CURRENT: Cell<Option<TextBudget>> = const { Cell::new(None) };
}

impl TextBudget {
    /// A text that belongs to nothing else. In vanilla, a string in NBT can't be longer.
    const TEXT: Self = Self::new(64 * 1024);
    /// The name, the lore and the pages of an item, or everything in a block entity
    pub const ITEM: Self = Self::new(128 * 1024);
    pub const FORM: Self = Self::new(256 * 1024);
    /// All block entities of a chunk
    pub const CHUNK: Self = Self::new(1024 * 1024);
    /// The name of an entity or a line, or what a team adds to it. There can be thousands of them.
    pub const NAME: Self = Self::new(4 * 1024);

    const fn new(room: usize) -> Self {
        let text_room = if room < 64 * 1024 { room } else { 64 * 1024 };
        Self { room, text_room, work: room * WORK_FACTOR }
    }

    /// For one text that can have all of the room
    pub const fn for_one(room: usize) -> Self {
        Self { room, text_room: room, work: room * WORK_FACTOR }
    }

    /// Limits all texts that `convert` converts on this thread. They also count for the budget around
    /// this one.
    pub fn run<R>(self, convert: impl FnOnce() -> R) -> R {
        /// Also after a panic
        struct Restore(Option<TextBudget>, TextBudget);
        impl Drop for Restore {
            fn drop(&mut self) {
                let left = CURRENT.take().unwrap_or(self.1);
                CURRENT.set(self.0.map(|outer| outer.without(self.1.room - left.room, self.1.work - left.work)));
            }
        }

        let outer = CURRENT.get();
        let budget = outer.map_or(self, |outer| Self {
            room: self.room.min(outer.room),
            text_room: self.text_room,
            work: self.work.min(outer.work),
        });
        CURRENT.set(Some(budget));
        let _restore = Restore(outer, budget);
        convert()
    }

    fn without(self, room: usize, work: usize) -> Self {
        Self { room: self.room.saturating_sub(room), work: self.work.saturating_sub(work), ..self }
    }
}

/// There is no room left, the rest isn't shown
#[derive(Debug)]
pub(super) struct Full;

/// The room for one text, and what it has used of that
pub(super) struct TextRoom {
    room: usize,
    work: usize,
    used: usize,
    worked: usize,
}

impl TextRoom {
    pub(super) fn new() -> Self {
        let budget = CURRENT.get().unwrap_or(TextBudget::TEXT);
        Self { room: budget.room.min(budget.text_room), work: budget.work, used: 0, worked: 0 }
    }

    /// Counts what has to be looked at
    pub(super) fn work(&mut self, size: usize) -> Result<(), Full> {
        self.worked = (self.worked + size).min(self.work);
        if self.worked == self.work {
            self.fail()
        } else {
            Ok(())
        }
    }

    /// Gives as much of the text as there is room for with its formats
    pub(super) fn fit<'t>(&mut self, text: &'t str) -> (&'t str, Result<(), Full>) {
        if text.is_empty() {
            return (text, Ok(()));
        }
        let mut used = self.used + FORMATS_SIZE;
        for (position, c) in text.char_indices() {
            used += c.len_utf8()
                + match c {
                    '\n' => FORMATS_SIZE,
                    // A color code can get a reset in front of it
                    COLOR_ESCAPE => 3,
                    _ => 0,
                };
            if used > self.room {
                let text = &text[..position];
                return (text.strip_suffix(COLOR_ESCAPE).unwrap_or(text), self.fail());
            }
        }
        self.used = used;
        (text, Ok(()))
    }

    fn fail(&mut self) -> Result<(), Full> {
        // Only once for texts that belong together
        if self.room > 0 {
            tracing::debug!("Cut off a text of the server, it is longer than {} bytes", self.room);
        }
        self.used = self.room;
        Err(Full)
    }
}

impl Drop for TextRoom {
    fn drop(&mut self) {
        CURRENT.set(CURRENT.get().map(|budget| budget.without(self.used, self.worked)));
    }
}

/// A small component whose text is a thousand lines in red, bold, italic and obfuscated, which are
/// doubled this many times. Something blue follows them.
#[cfg(test)]
pub(crate) fn growing_text(doublings: usize) -> serde_json::Value {
    use serde_json::json;
    let lines = json!({"text": "\n".repeat(1000), "color": "red", "bold": true, "italic": true, "obfuscated": true});
    let doubled =
        (0..doublings).fold(lines, |inner, _| json!({"translate": "no.key", "fallback": "%1$s%1$s", "with": [inner]}));
    json!({"text": "", "extra": [doubled, {"text": "b", "color": "blue"}]})
}
