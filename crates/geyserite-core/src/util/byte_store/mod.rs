//! Bytes that many players need but nobody reads often, each of them once for the whole process
//!
//! Whoever stores bytes gets a number. That is all they need memory for, no matter how many others
//! have stored the same.
//!
//! In a container with a memory limit, what nobody has read for a while moves to a file without a
//! name, see [`start_file`].
//!
//! No Java counterpart: there every player has a copy.

mod disk;
mod file;
mod space;
mod table;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::Path;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::Duration;

use parking_lot::Mutex;
use sha2::{Digest as _, Sha256};
use tracing::{info, warn};

use crate::erosion::off_workers;
use file::ByteFile;
use table::{Found, Table};

/// Turns the file off if it is `false`, or is how large it may get, such as `1g`
const SWITCH: &str = "GEYSER_MEMORY_FILE";
/// The part of the container's memory that stored bytes may use before they move to the file
const MEMORY_SHARE: u64 = 16;
/// How much larger than the container's memory the file may get
const FILE_SHARE: u64 = 4;
/// How often a full disk is tried again
const RETRY_INTERVAL: Duration = Duration::from_secs(60);

/// Uses a file as soon as the memory of the container gets short. Without a limit there is none, as
/// the system can move memory to the disk by itself then.
pub fn start_file(config_folder: &Path) {
    let setting = std::env::var(SWITCH).ok();
    if setting.as_ref().is_some_and(|value| value.eq_ignore_ascii_case("false")) {
        info!("{SWITCH} is false, so rarely used data stays in memory");
        return;
    }
    let Some(limit) = crate::memory::limit() else { return };
    let maximum = maximum_length(setting.as_deref(), limit);
    let (file, place) = match disk::open(&[std::env::temp_dir(), config_folder.to_owned()]) {
        Ok(opened) => opened,
        Err(error) => return warn!("Rarely used data stays in memory, as there is no place for a file: {error}"),
    };
    let budget = usize::try_from(limit / MEMORY_SHARE).unwrap_or(usize::MAX);
    let (file, woken) = ByteFile::new(budget, Box::new(file));
    if STORE.use_file(file, maximum) {
        let sweeping = std::thread::Builder::new()
            .name("memory-file".to_owned())
            .spawn(move || loop {
                match woken.recv_timeout(RETRY_INTERVAL) {
                    Ok(()) => STORE.sweep(),
                    Err(RecvTimeoutError::Timeout) => STORE.try_again(),
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            });
        match sweeping {
            Ok(_) => info!(
                "The container has {} MB. Rarely used data moves to a file in {place} when it needs more than {} MB",
                limit >> 20,
                budget >> 20
            ),
            Err(error) => warn!("Rarely used data stays in memory: {error}"),
        }
    }
}

/// No more than 4 GiB, as the places in the file have 32 bits
fn maximum_length(setting: Option<&str>, limit: u64) -> u32 {
    let set = setting.filter(|value| !value.eq_ignore_ascii_case("true"));
    let bytes = set.and_then(|value| {
        let bytes = crate::memory::parse_bytes(value);
        if bytes.is_none() {
            warn!("{SWITCH} is ignored: it is no size such as 512m or 1g, and not false");
        }
        bytes
    });
    u32::try_from(bytes.unwrap_or(limit.saturating_mul(FILE_SHARE))).unwrap_or(u32::MAX)
}

/// Whether what is stored leaves the memory when that is short
pub fn frees_memory() -> bool {
    // Some tests have a file, and others must not depend on whether they came first
    !cfg!(test) && STORE.frees_memory()
}

/// Bytes without what the store itself needs for them
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sizes {
    pub in_memory: usize,
    /// Those that are only in the file
    pub in_file: usize,
}

/// With the holes in it
pub fn file_length() -> u32 {
    STORE.table.lock().file_length()
}

/// How large the bytes with these numbers are, and all the others
pub fn sizes(numbers: &HashSet<u32>) -> [Sizes; 2] {
    STORE.table.lock().sizes(numbers)
}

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

    /// `None` if they were in the file, which had something else or nothing at their place. May wait
    /// for the disk, but nobody else waits with it.
    pub fn read(&self) -> Option<Arc<[u8]>> {
        STORE.read(self.0)
    }

    /// Whether they can be read without waiting for the disk
    pub fn is_in_memory(&self) -> bool {
        STORE.table.lock().is_loaded(self.0)
    }

    /// No other bytes have this number as long as these have an owner
    pub fn number(&self) -> u32 {
        self.0
    }
}

#[cfg(test)]
impl StoredBytes {
    /// As if nobody had read them for a while in a small container
    pub(crate) fn move_to_file(&self) {
        static FILE: std::sync::Once = std::sync::Once::new();

        FILE.call_once(|| {
            let (file, _) = disk::open(&[std::env::temp_dir()]).unwrap();
            assert!(STORE.use_file(ByteFile::new(usize::MAX, Box::new(file)).0, u32::MAX));
        });
        STORE.file.get().unwrap().move_one(&STORE.table, self.0);
        assert!(!self.is_in_memory());
    }

    /// As if the disk had broken, so that they can't be read
    pub(crate) fn lose(&self) {
        self.move_to_file();
        STORE.table.lock().lose(self.0);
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

/// The hash of what bytes were made from. As long as the other one, or a server could search for a
/// chunk that players of another server get instead of theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceHash([u64; 2]);

impl SourceHash {
    /// Stands for no source
    const NONE: Self = Self([0; 2]);

    pub fn of(parts: &[&[u8]]) -> Self {
        let [first, second, ..] = sha256(parts);
        Self([first.max(1), second])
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
    file: OnceLock<ByteFile>,
}

impl ByteStore {
    fn add(&self, bytes: &[u8]) -> u32 {
        let content = ContentHash::of(bytes);
        let known = self.table.lock().share(content);
        if let Some(number) = known {
            return number;
        }
        let bytes = bytes.into();
        let mut table = self.table.lock();
        let number = table.add(content, bytes);
        self.wake_file(table.has_work());
        number
    }

    /// Not without a file, and not if it is full or slower than what comes
    fn frees_memory(&self) -> bool {
        self.file.get().is_some_and(|file| !file.has_failed() && self.table.lock().loaded_bytes() <= file.budget().saturating_mul(2))
    }

    fn read(&self, number: u32) -> Option<Arc<[u8]>> {
        // Not in the match, or the table would be locked for as long as the disk needs
        let found = self.table.lock().read(number);
        let (place, content) = match found {
            Found::Loaded(bytes) => return Some(bytes),
            Found::Lost => return None,
            Found::InFile(place, content) => (place, content),
        };
        // As long as the bytes have an owner, nothing else gets their place
        let file = self.file.get()?;
        match off_workers(|| file.read(place, content)) {
            Ok(bytes) => {
                let mut table = self.table.lock();
                table.load(number, bytes.clone());
                self.wake_file(table.has_work());
                Some(bytes)
            }
            Err(error) => {
                self.table.lock().lose(number);
                file.fail(&format!("could not read: {error}"));
                None
            }
        }
    }

    /// Returns whether there is no other file yet
    fn use_file(&self, file: ByteFile, maximum_length: u32) -> bool {
        let budget = file.budget();
        let is_new = self.file.set(file).is_ok();
        if is_new {
            self.table.lock().use_file(budget, maximum_length);
        }
        is_new
    }

    fn sweep(&self) {
        if let Some(file) = self.file.get() {
            file.sweep(&self.table);
        }
    }

    fn try_again(&self) {
        if let Some(file) = self.file.get() {
            file.try_again(&self.table);
        }
    }

    fn wake_file(&self, has_work: bool) {
        if let Some(file) = self.file.get().filter(|file| has_work && !file.has_failed()) {
            file.wake();
        }
    }

    fn remove_owner(&self, number: u32) {
        let mut table = self.table.lock();
        let unused = table.remove_owner(number);
        self.wake_file(table.has_work());
        drop(table);
        // Without the lock
        drop(unused);
    }
}
