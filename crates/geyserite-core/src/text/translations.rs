//! The texts of a language, which are read from the disk when somebody needs one
//!
//! They are a hash table in a file without a name, so nobody can change it, and it is gone with the process.
//! What is used often stays in the page cache, which the system can take back.
//!
//! No Java counterpart: Java has a map with a `String` for every key and every text.

use std::fs::{File, OpenOptions};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, BufWriter, ErrorKind, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::runtime::{Handle, RuntimeFlavor};

/// The lengths of the key and of the text in front of them, as little endian `u32`
const LENGTHS: usize = 8;
/// A place in the hash table: the hash of the key, and where its text is plus one. 0 if there is none.
const PLACE: usize = 8;
/// How many places are read at once. One read is nearly always enough.
const PLACES_AT_ONCE: usize = 8;
/// Nearly all texts are shorter, with their key
const USUAL_LENGTH: usize = 256;

/// The texts of a language by their keys
#[derive(Debug, Default)]
pub(super) struct Translations {
    content: Content,
    /// Where the hash table starts, behind the texts
    table: u32,
    /// The size of the hash table, which is a power of two or 0
    places: u32,
    count: usize,
}

#[derive(Debug)]
enum Content {
    File { file: File, has_failed: AtomicBool },
    /// If nothing can be written
    Memory(Vec<u8>),
}

impl Default for Content {
    fn default() -> Self {
        Self::Memory(Vec::new())
    }
}

impl Translations {
    /// Writes what `add_all` adds into a file in the folder. If a key is added several times, its last text
    /// counts. If the file can't be written it is called again, and everything stays in memory.
    pub fn new(folder: Option<&Path>, add_all: impl Fn(&mut Writer) -> io::Result<()>) -> io::Result<Self> {
        let in_file = folder.map(|folder| Self::in_file(folder, &add_all));
        if let Some(Ok(translations)) = in_file {
            return Ok(translations);
        }
        let mut memory = Vec::new();
        let mut translations = Self::write(&mut memory, &add_all)?;
        memory.shrink_to_fit();
        translations.content = Content::Memory(memory);
        if let Some(Err(error)) = in_file {
            // Once is enough, as it is the same for every language
            static IS_KNOWN: AtomicBool = AtomicBool::new(false);
            if !IS_KNOWN.swap(true, Ordering::Relaxed) {
                tracing::warn!(%error, "The config folder is not writable, so all translations stay in memory");
            }
        }
        Ok(translations)
    }

    fn in_file(folder: &Path, add_all: impl Fn(&mut Writer) -> io::Result<()>) -> io::Result<Self> {
        let mut output = BufWriter::new(file_without_name(folder)?);
        let mut translations = Self::write(&mut output, add_all)?;
        let file = output.into_inner().map_err(|error| error.into_error())?;
        translations.content = Content::File { file, has_failed: AtomicBool::new(false) };
        Ok(translations)
    }

    fn write(output: &mut dyn Write, add_all: impl Fn(&mut Writer) -> io::Result<()>) -> io::Result<Self> {
        let mut writer = Writer { output, length: 0, texts: Vec::new() };
        add_all(&mut writer)?;
        writer.finish()
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.find(key).unwrap_or_else(|error| {
            let Content::File { has_failed, .. } = &self.content else { unreachable!("{error}") };
            if !has_failed.swap(true, Ordering::Relaxed) {
                tracing::warn!(%error, "Unable to read translations from the disk");
            }
            None
        })
    }

    fn find(&self, key: &str) -> io::Result<Option<String>> {
        if self.places == 0 {
            return Ok(None);
        }
        let hash = hash_of(key);
        // Those with the same hash are in the order that they were added in
        let mut found = Vec::new();
        let mut place = hash & (self.places - 1);
        'places: loop {
            let count = PLACES_AT_ONCE.min((self.places - place) as usize);
            let mut places = [0; PLACES_AT_ONCE * PLACE];
            let places = &mut places[..count * PLACE];
            self.content.read(u64::from(self.table) + u64::from(place) * PLACE as u64, places)?;
            for place in places.chunks_exact(PLACE) {
                match (number(place), number(&place[4..])) {
                    (_, 0) => break 'places,
                    (its_hash, text) if its_hash == hash => found.push(text - 1),
                    _ => {}
                }
            }
            place = (place + count as u32) & (self.places - 1);
        }
        for text in found.into_iter().rev() {
            if let Some(text) = self.text_of(key, text)? {
                return Ok(Some(text));
            }
        }
        Ok(None)
    }

    /// The text at this place, if it is the one of the key
    fn text_of(&self, key: &str, start: u32) -> io::Result<Option<String>> {
        let known = USUAL_LENGTH.min((self.table - start) as usize);
        let mut entry = vec![0; known];
        self.content.read(start.into(), &mut entry)?;
        let (key_length, text_length) = (number(&entry) as usize, number(&entry[4..]) as usize);
        if key_length != key.len() {
            return Ok(None);
        }
        entry.resize(LENGTHS + key_length + text_length, 0);
        if let Some(rest) = entry.get_mut(known..) {
            self.content.read(u64::from(start) + known as u64, rest)?;
        }
        if entry[LENGTHS..][..key_length] != *key.as_bytes() {
            return Ok(None);
        }
        entry.drain(..LENGTHS + key_length);
        String::from_utf8(entry).map(Some).map_err(|error| io::Error::new(ErrorKind::InvalidData, error))
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

impl Content {
    fn read(&self, start: u64, bytes: &mut [u8]) -> io::Result<()> {
        match self {
            Self::File { file, .. } => read_exact_at(file, start, bytes),
            Self::Memory(content) => {
                bytes.copy_from_slice(&content[start as usize..][..bytes.len()]);
                Ok(())
            }
        }
    }
}

/// Writes the texts one after the other, and only keeps where they are
pub(super) struct Writer<'a> {
    output: &'a mut dyn Write,
    length: usize,
    /// The hash of the key of every text, and where it starts
    texts: Vec<(u32, u32)>,
}

impl Writer<'_> {
    pub fn add(&mut self, key: &str, text: &str) -> io::Result<()> {
        self.texts.push((hash_of(key), length_as_u32(self.length)?));
        for length in [key, text].map(str::len) {
            self.output.write_all(&length_as_u32(length)?.to_le_bytes())?;
        }
        self.output.write_all(key.as_bytes())?;
        self.output.write_all(text.as_bytes())?;
        self.length += LENGTHS + key.len() + text.len();
        Ok(())
    }

    fn finish(self) -> io::Result<Translations> {
        let count = self.texts.len();
        if count == 0 {
            return Ok(Translations::default());
        }
        let table = length_as_u32(self.length)?;
        // At most two thirds are used, so that the next free place is near
        let mut places = vec![[0; 2]; (count * 3 / 2 + 1).next_power_of_two()];
        let mask = places.len() - 1;
        for (hash, text) in self.texts {
            let mut place = hash as usize & mask;
            while places[place][1] != 0 {
                place = (place + 1) & mask;
            }
            places[place] = [hash, text + 1];
        }
        for number in places.iter().flatten() {
            self.output.write_all(&number.to_le_bytes())?;
        }
        Ok(Translations { content: Content::default(), table, places: places.len() as u32, count })
    }
}

fn length_as_u32(length: usize) -> io::Result<u32> {
    // One more is still possible
    u32::try_from(length)
        .ok()
        .filter(|length| *length < u32::MAX)
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "a language has less than 4 GB"))
}

fn hash_of(key: &str) -> u32 {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish() as u32
}

/// The little endian number at the start of the bytes
fn number(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(std::array::from_fn(|index| bytes[index]))
}

/// A new file that only this process has
fn file_without_name(folder: &Path) -> io::Result<File> {
    let path = folder.join(format!(".{:016x}.tmp", rand::random::<u64>()));
    let file = OpenOptions::new().read(true).write(true).create_new(true).open(&path)?;
    // It stays readable as long as it is open
    std::fs::remove_file(path)?;
    Ok(file)
}

fn read_exact_at(file: &File, mut start: u64, mut bytes: &mut [u8]) -> io::Result<()> {
    while !bytes.is_empty() {
        match read_at(file, start, bytes) {
            Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
            Ok(count) => {
                bytes = &mut bytes[count..];
                start += count as u64;
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// If the bytes aren't in the page cache, other tasks of this thread go on elsewhere until the disk has
/// answered.
fn read_at(file: &File, start: u64, bytes: &mut [u8]) -> io::Result<usize> {
    if let Some(count) = read_from_page_cache(file, start, bytes) {
        return Ok(count);
    }
    // Only a runtime with several threads can do that
    match Handle::try_current().map(|runtime| runtime.runtime_flavor()) {
        Ok(RuntimeFlavor::MultiThread) => tokio::task::block_in_place(|| read_from_disk(file, start, bytes)),
        _ => read_from_disk(file, start, bytes),
    }
}

fn read_from_disk(file: &File, start: u64, bytes: &mut [u8]) -> io::Result<usize> {
    #[cfg(unix)]
    return std::os::unix::fs::FileExt::read_at(file, bytes, start);
    #[cfg(windows)]
    return std::os::windows::fs::FileExt::seek_read(file, bytes, start);
}

/// Reads without waiting for the disk. `None` if that isn't possible.
#[cfg(target_os = "linux")]
fn read_from_page_cache(file: &File, start: u64, bytes: &mut [u8]) -> Option<usize> {
    use std::os::fd::AsRawFd;

    let part = libc::iovec { iov_base: bytes.as_mut_ptr().cast(), iov_len: bytes.len() };
    // The kernel wants the offset in two halves if a `long` is too small for it. A file has less than 4 GB.
    let (low, high) = (start as libc::c_long, 0 as libc::c_long);
    // SAFETY: `part` is one buffer, which stays borrowed until the call is over
    let count = unsafe {
        libc::syscall(libc::SYS_preadv2, file.as_raw_fd(), std::ptr::from_ref(&part), 1 as libc::c_long, low, high, libc::RWF_NOWAIT)
    };
    usize::try_from(count).ok().filter(|count| *count > 0)
}

/// Other systems can't tell
#[cfg(not(target_os = "linux"))]
fn read_from_page_cache(_: &File, _: u64, _: &mut [u8]) -> Option<usize> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(folder: Option<&Path>, texts: &[(&str, &str)]) -> Translations {
        Translations::new(folder, |writer| texts.iter().try_for_each(|(key, text)| writer.add(key, text))).unwrap()
    }

    #[test]
    fn the_last_text_of_a_key_counts() {
        let folder = tempfile::tempdir().unwrap();
        for folder in [None, Some(folder.path())] {
            let texts = with(folder, &[("b", "1"), ("", "empty"), ("b", "2"), ("a", ""), ("b", "3")]);
            let found = ["", "a", "b", "c"].map(|key| texts.get(key));
            assert_eq!(found.each_ref().map(Option::as_deref), [Some("empty"), Some(""), Some("3"), None]);
            assert!(!texts.is_empty() && matches!(texts.content, Content::File { .. }) == folder.is_some());
            let nothing = with(folder, &[]);
            assert!(nothing.is_empty() && nothing.get("").is_none());
        }
    }

    #[test]
    fn every_text_is_found_however_long_it_is() {
        let folder = tempfile::tempdir().unwrap();
        for count in [1, 2, 7, 1000] {
            let texts: Vec<_> = (0..count).map(|number| (format!("key.{number}"), "ä".repeat(number))).collect();
            let texts: Vec<_> = texts.iter().map(|(key, text)| (key.as_str(), text.as_str())).collect();
            let translations = with(Some(folder.path()), &texts);
            for (key, text) in texts {
                assert_eq!(translations.get(key).as_deref(), Some(text), "{key} of {count}");
                assert_eq!(translations.get(&format!("{key}.")), None);
            }
        }
        // The files have no name
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[test]
    fn the_texts_stay_in_memory_if_nothing_can_be_written() {
        let folder = tempfile::tempdir().unwrap();
        let missing = folder.path().join("missing");
        let texts = with(Some(&missing), &[("a", "Stein")]);
        assert!(matches!(texts.content, Content::Memory(_)));
        assert_eq!(texts.get("a").as_deref(), Some("Stein"));

        let failed = Translations::new(Some(folder.path()), |writer| {
            writer.add("a", "b")?;
            Err(io::Error::other("bad texts"))
        });
        assert_eq!(failed.unwrap_err().to_string(), "bad texts");
    }

    /// Nothing panics, and the caller falls back to English
    #[test]
    fn a_text_that_cannot_be_read_is_missing() {
        let folder = tempfile::tempdir().unwrap();
        let texts = with(Some(folder.path()), &[("a", "Stein")]);
        let Content::File { file, has_failed } = &texts.content else { panic!("it's in memory") };
        file.set_len(3).unwrap();
        assert_eq!(texts.get("a"), None);
        assert!(has_failed.load(Ordering::Relaxed));
    }

    /// Otherwise nobody would notice that every read waits for the disk, as the result is the same
    #[cfg(target_os = "linux")]
    #[test]
    fn what_was_just_written_is_read_from_the_page_cache() {
        // The temporary folder can be in memory, which older kernels don't support
        let folder = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let mut file = file_without_name(folder.path()).unwrap();
        file.write_all(&[7; 5000]).unwrap();
        file.write_all(b"behind the first page").unwrap();
        let mut bytes = [0; 100];
        let count = read_from_page_cache(&file, 5007, &mut bytes);
        if count.is_none() && io::Error::last_os_error().raw_os_error() == Some(libc::EOPNOTSUPP) {
            eprintln!("Not tested, as the file system of {} can't do that", folder.path().display());
            return;
        }
        assert_eq!(&bytes[..count.expect("it is in the page cache")], b"the first page");
        assert_eq!(read_from_page_cache(&file, 6000, &mut bytes), None);
    }

    #[test]
    fn texts_can_be_read_in_every_thread() {
        let folder = tempfile::tempdir().unwrap();
        let texts = with(Some(folder.path()), &[("a", "Stein")]);
        let read = async { assert_eq!(texts.get("a").as_deref(), Some("Stein")) };
        tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(read);
        let several = tokio::runtime::Builder::new_multi_thread().worker_threads(1).build().unwrap();
        let texts = std::sync::Arc::new(texts);
        several.block_on(several.spawn(async move { texts.get("a") })).unwrap().unwrap();
    }
}
