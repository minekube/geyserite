//! The file a host keeps its registration in.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderStateStore.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderStateStore.java

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

const MAX_BYTES: u64 = 256 * 1024;

/// A directory that belongs to one running server. Two of them with one registration would push
/// each other out over and over.
pub struct StateStore {
    directory: PathBuf,
    /// Held as long as the store lives.
    _lock: File,
}

impl StateStore {
    pub fn open(directory: &Path) -> io::Result<Self> {
        let mut create = std::fs::DirBuilder::new();
        create.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut create, 0o700);
        create.create(directory)?;

        refuse_link(directory)?;
        refuse_link(&directory.join("provider-state.json"))?;
        #[cfg(unix)]
        std::fs::set_permissions(directory, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
        // With all that is in it now or later
        #[cfg(windows)]
        geyserite_windows::files::restrict_or_warn(directory);

        let lock_file = directory.join("provider.lock");
        refuse_link(&lock_file)?;
        let lock = owner_only().create(true).truncate(false).open(lock_file)?;
        lock.try_lock().map_err(|_| io::Error::other("State directory is already active"))?;
        Ok(Self { directory: directory.to_owned(), _lock: lock })
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    fn file(&self) -> PathBuf {
        self.directory.join("provider-state.json")
    }

    /// What was written last, empty at first.
    pub(super) fn read(&self) -> io::Result<Map<String, Value>> {
        let file = self.file();
        let metadata = match std::fs::metadata(&file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Map::new()),
            metadata => metadata?,
        };
        if metadata.len() > MAX_BYTES {
            return Err(io::Error::other("State exceeds limit"));
        }
        #[cfg(unix)]
        std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
        Ok(serde_json::from_slice(&std::fs::read(file)?)?)
    }

    /// Replaces the file at once, so that a crash leaves either the old state or the new one.
    pub(super) fn write(&self, state: &Map<String, Value>) -> io::Result<()> {
        self.replace("provider-state.json", &serde_json::to_vec(state)?)
    }

    /// Writes a file only this user can read.
    pub fn replace(&self, name: &str, contents: &[u8]) -> io::Result<()> {
        let temporary = self.directory.join(format!(".{name}-{:016x}.tmp", rand::random::<u64>()));
        let written = owner_only()
            .create_new(true)
            .open(&temporary)
            .and_then(|mut file| {
                file.write_all(contents)?;
                file.sync_all()
            })
            .and_then(|()| std::fs::rename(&temporary, self.directory.join(name)));
        if written.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        written?;
        // Makes the rename itself last
        #[cfg(unix)]
        File::open(&self.directory)?.sync_all()?;
        Ok(())
    }
}

fn owner_only() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

pub(super) fn refuse_link(path: &Path) -> io::Result<()> {
    if path.is_symlink() {
        return Err(io::Error::other(format!("{} must not be a symbolic link", path.display())));
    }
    Ok(())
}

/// Ported from: org/cloudburstmc/netty/signaling/ProviderStateStoreTest.java
#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn state(revision: u32) -> Map<String, Value> {
        json!({"revision": revision}).as_object().unwrap().clone()
    }

    #[test]
    fn keeps_the_state_for_one_owner_at_a_time() {
        let parent = tempfile::tempdir().unwrap();
        let directory = parent.path().join("a/b");
        let store = StateStore::open(&directory).unwrap();
        assert_eq!(store.read().unwrap(), Map::new());
        store.write(&state(1)).unwrap();
        store.write(&state(2)).unwrap();
        assert!(StateStore::open(&directory).is_err(), "it is still in use");

        drop(store);
        let next = StateStore::open(&directory).unwrap();
        assert_eq!(next.read().unwrap(), state(2));
        let mut files: Vec<_> = std::fs::read_dir(&directory).unwrap().map(|file| file.unwrap().file_name()).collect();
        files.sort();
        assert_eq!(files, ["provider-state.json", "provider.lock"], "nothing temporary stays");
    }

    #[test]
    fn refuses_a_state_that_is_no_state() {
        let directory = tempfile::tempdir().unwrap();
        let store = StateStore::open(directory.path()).unwrap();
        std::fs::write(store.file(), "[]").unwrap();
        assert!(store.read().is_err());
        std::fs::write(store.file(), format!("{{\"a\":\"{}\"}}", "x".repeat(MAX_BYTES as usize))).unwrap();
        assert_eq!(store.read().unwrap_err().to_string(), "State exceeds limit");
    }

    #[cfg(unix)]
    #[test]
    fn nobody_else_can_read_it_and_links_are_refused() {
        use std::os::unix::fs::{symlink, PermissionsExt};

        let parent = tempfile::tempdir().unwrap();
        let directory = parent.path().join("state");
        let store = StateStore::open(&directory).unwrap();
        store.write(&state(1)).unwrap();
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&directory), 0o700);
        assert_eq!(mode(&store.file()), 0o600);
        drop(store);

        let link = parent.path().join("link");
        symlink(&directory, &link).unwrap();
        assert!(StateStore::open(&link).is_err());
        let other = parent.path().join("other");
        std::fs::create_dir(&other).unwrap();
        symlink(directory.join("provider-state.json"), other.join("provider-state.json")).unwrap();
        assert!(StateStore::open(&other).is_err());
    }
}
