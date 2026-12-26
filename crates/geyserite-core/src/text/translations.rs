//! The texts of a language in as little memory as possible
//!
//! No Java counterpart: Java has a map with a `String` for every key and every text.

use std::sync::Arc;

/// Many texts, which all lie behind each other
#[derive(Debug, Default, PartialEq)]
struct Texts {
    text: Box<str>,
    /// Where each of them ends
    ends: Box<[u32]>,
}

impl Texts {
    fn new<'a>(texts: impl ExactSizeIterator<Item = &'a str> + Clone) -> Self {
        let mut text = String::with_capacity(texts.clone().map(str::len).sum());
        let mut ends = Vec::with_capacity(texts.len());
        for it in texts {
            text.push_str(it);
            ends.push(u32::try_from(text.len()).expect("a language has less than 4 GB"));
        }
        Self { text: text.into(), ends: ends.into() }
    }

    fn get(&self, index: usize) -> &str {
        let start = index.checked_sub(1).map_or(0, |index| self.ends[index]);
        &self.text[start as usize..self.ends[index] as usize]
    }

    /// Where a text is, if they are sorted
    fn find(&self, text: &str) -> Option<usize> {
        let (mut low, mut high) = (0, self.ends.len());
        while low < high {
            let middle = (low + high) / 2;
            match self.get(middle).cmp(text) {
                std::cmp::Ordering::Less => low = middle + 1,
                std::cmp::Ordering::Equal => return Some(middle),
                std::cmp::Ordering::Greater => high = middle,
            }
        }
        None
    }
}

/// The texts of a language by their keys
#[derive(Debug, Default)]
pub(super) struct Translations {
    /// Sorted. Shared by the languages that have the same ones.
    keys: Arc<Texts>,
    values: Texts,
}

impl Translations {
    /// If a key is there several times, its last text counts
    pub fn new<K: AsRef<str>, V: AsRef<str>>(entries: impl IntoIterator<Item = (K, V)>) -> Self {
        let mut entries: Vec<_> = entries.into_iter().collect();
        // Keeps the order of equal ones, so the last one of them is the first when seen from the end
        entries.sort_by(|(left, _), (right, _)| left.as_ref().cmp(right.as_ref()));
        entries.reverse();
        entries.dedup_by(|(later, _), (kept, _)| later.as_ref() == kept.as_ref());
        Self {
            keys: Arc::new(Texts::new(entries.iter().rev().map(|(key, _)| key.as_ref()))),
            values: Texts::new(entries.iter().rev().map(|(_, value)| value.as_ref())),
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.keys.find(key).map(|index| self.values.get(index))
    }

    pub fn len(&self) -> usize {
        self.keys.ends.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Uses the keys of one of the other languages if they are the same
    pub fn share_keys<'a>(&mut self, others: impl IntoIterator<Item = &'a Self>) {
        if let Some(other) = others.into_iter().find(|other| other.keys == self.keys) {
            self.keys = other.keys.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_text_of_a_key_counts() {
        let texts = Translations::new([("b", "1"), ("", "empty"), ("b", "2"), ("a", ""), ("b", "3")]);
        assert_eq!(["", "a", "b", "c"].map(|key| texts.get(key)), [Some("empty"), Some(""), Some("3"), None]);
        assert_eq!((texts.len(), texts.is_empty()), (3, false));
        let nothing = Translations::new::<&str, &str>([]);
        assert!(nothing.is_empty() && nothing.get("").is_none());
    }

    #[test]
    fn languages_with_the_same_keys_share_them() {
        let english = Translations::new([("a", "Stone"), ("b", "Dirt")]);
        let mut german = Translations::new([("b", "Erde"), ("a", "Stein")]);
        german.share_keys([&Translations::default(), &english]);
        assert!(Arc::ptr_eq(&german.keys, &english.keys));
        assert_eq!((german.get("a"), german.get("b")), (Some("Stein"), Some("Erde")));

        let mut other = Translations::new([("a", "Pierre")]);
        other.share_keys([&english, &german]);
        assert_eq!((other.get("a"), other.get("b")), (Some("Pierre"), None));
    }
}
