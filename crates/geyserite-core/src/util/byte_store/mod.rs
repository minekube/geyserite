//! Bytes that many players need but nobody reads often, each of them once for the whole process
//!
//! Whoever stores bytes gets a number. That is all they need memory for, no matter how many others
//! have stored the same.
//!
//! No Java counterpart: there every player has a copy.

mod table;

use std::sync::{Arc, LazyLock};

use parking_lot::Mutex;
use sha2::{Digest as _, Sha256};

use table::Table;

static STORE: LazyLock<ByteStore> = LazyLock::new(ByteStore::default);

/// An owner of stored bytes. They are gone with the last one.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct StoredBytes(u32);

impl StoredBytes {
    /// The same number if somebody has the same bytes
    pub fn new(bytes: &[u8]) -> Self {
        Self(STORE.add(bytes))
    }

    /// The bytes that were made from this, see [`Self::set_source`]
    pub fn from_source(source: SourceHash) -> Option<Self> {
        STORE.table.lock().share_source(source).map(Self)
    }

    /// Allows to find the bytes by something else than their content, as long as somebody has them.
    /// Only the last source is remembered.
    pub fn set_source(&self, source: SourceHash) {
        STORE.table.lock().set_source(self.0, source);
    }

    pub fn read(&self) -> Arc<[u8]> {
        STORE.table.lock().bytes(self.0)
    }

    /// No other bytes have this number as long as these have an owner
    pub fn number(&self) -> u32 {
        self.0
    }
}

impl Clone for StoredBytes {
    fn clone(&self) -> Self {
        STORE.table.lock().add_owner(self.0);
        Self(self.0)
    }
}

impl Drop for StoredBytes {
    fn drop(&mut self) {
        STORE.remove_owner(self.0);
    }
}

/// A part of the SHA-256 of bytes, so that a server can't choose bytes that are taken for others
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ContentHash([u64; 2]);

impl ContentHash {
    fn of(bytes: &[u8]) -> Self {
        let [first, second, ..] = sha256(&[bytes]);
        Self([first, second])
    }
}

/// The hash of what bytes were made from
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceHash(u64);

impl SourceHash {
    /// Stands for no source
    const NONE: Self = Self(0);

    pub fn of(parts: &[&[u8]]) -> Self {
        Self(sha256(parts)[0].max(1))
    }
}

fn sha256(parts: &[&[u8]]) -> [u64; 4] {
    let mut hash = Sha256::new();
    parts.iter().for_each(|part| hash.update(part));
    let hash = hash.finalize();
    std::array::from_fn(|index| u64::from_le_bytes(std::array::from_fn(|byte| hash[index * 8 + byte])))
}

/// Nothing that takes long happens while the table is locked
#[derive(Default)]
struct ByteStore {
    table: Mutex<Table>,
}

impl ByteStore {
    fn add(&self, bytes: &[u8]) -> u32 {
        let content = ContentHash::of(bytes);
        if let Some(number) = self.table.lock().share(content) {
            return number;
        }
        let bytes = bytes.into();
        self.table.lock().add(content, bytes)
    }

    fn remove_owner(&self, number: u32) {
        let unused = self.table.lock().remove_owner(number);
        drop(unused);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_bytes_have_the_same_number() {
        let one = StoredBytes::new(b"the same bytes");
        let other = StoredBytes::new(b"the same bytes");
        assert_eq!(one, other);
        assert_ne!(one, StoredBytes::new(b"other bytes"));
        drop(one);
        assert_eq!(&*other.read(), b"the same bytes");
        assert_eq!(other.clone(), other);
        assert_eq!(size_of::<StoredBytes>(), 4);
    }

    #[test]
    fn bytes_are_found_by_their_source_until_the_last_owner_is_gone() {
        let source = SourceHash::of(&[b"a source", b"of two parts"]);
        assert_ne!(source, SourceHash::of(&[b"a source"]));
        assert_eq!(StoredBytes::from_source(source), None);
        let bytes = StoredBytes::new(b"bytes with a source");
        bytes.set_source(source);
        assert_eq!(StoredBytes::from_source(source).as_ref(), Some(&bytes));
        drop(bytes);
        assert_eq!(StoredBytes::from_source(source), None);
    }
}
