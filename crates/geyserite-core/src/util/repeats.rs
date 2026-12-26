//! Packets that change the same thing again and again
//!
//! No Java counterpart: Java handles every entry, however many there are.

use std::collections::HashSet;
use std::hash::Hash;

/// If there are more entries than keys can be, some keys are there more than once. Then only the last
/// entry of each stays, which is what a player sees in the end.
///
/// What we make of an entry can be far larger than the entry, so a packet
/// with millions of them would take all memory.
pub fn keep_last_entries<T, K: Eq + Hash>(entries: &mut Vec<T>, keys: usize, key: impl Fn(&T) -> K) {
    if entries.len() <= keys {
        return;
    }
    let mut seen = HashSet::with_capacity(keys);
    entries.reverse();
    entries.retain(|entry| seen.insert(key(entry)));
    entries.reverse();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_entries_stay() {
        let keep_last = |keys| {
            let mut entries = vec![(1, 'a'), (2, 'b'), (1, 'c'), (3, 'd'), (2, 'e')];
            keep_last_entries(&mut entries, keys, |(key, _)| *key);
            entries
        };
        assert_eq!(keep_last(3), [(1, 'c'), (3, 'd'), (2, 'e')]);
        // Nothing changes for normal packets
        assert_eq!(keep_last(5).len(), 5);
    }
}
