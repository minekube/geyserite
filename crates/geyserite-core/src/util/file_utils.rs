//! File utility functions
//!
//! Ported from: org/geysermc/geyser/util/FileUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/FileUtils.java

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;

use serde::de::DeserializeOwned;

/// Error type for file operations
#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("IO error: {0}")]
    Io(#[from] io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("YAML error: {0}")]
    Yaml(String),
}

/// Load JSON from an input stream/reader
///
/// Ported from: org/geysermc/geyser/util/FileUtils.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/FileUtils.java
pub fn load_json<T: DeserializeOwned, R: Read>(reader: R) -> Result<T, FileError> {
    serde_json::from_reader(reader).map_err(FileError::Json)
}

/// Load JSON from a file path
pub fn load_json_file<T: DeserializeOwned>(path: impl AsRef<Path>) -> Result<T, FileError> {
    let file = File::open(path)?;
    load_json(file)
}

/// Write JSON to a file
pub fn write_json<T: serde::Serialize>(path: impl AsRef<Path>, value: &T) -> Result<(), FileError> {
    let file = File::create(path)?;
    serde_json::to_writer_pretty(file, value)?;
    Ok(())
}

/// Read a file to string
pub fn read_to_string(path: impl AsRef<Path>) -> Result<String, FileError> {
    fs::read_to_string(path).map_err(FileError::Io)
}

/// Read a file to bytes
pub fn read_to_bytes(path: impl AsRef<Path>) -> Result<Vec<u8>, FileError> {
    fs::read(path).map_err(FileError::Io)
}

/// Writes a file that only the user who runs Geyser may read, for logins and keys.
///
/// Only the owner of a file may change who reads it. If it belongs to somebody else, it is written all the same,
/// as Java does, and a warning says so.
pub fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    write_after(path, contents, |file| {
        #[cfg(unix)]
        file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
        #[cfg(windows)]
        geyserite_windows::files::restrict(path)?;
        #[cfg(windows)]
        let _ = file;
        Ok(())
    })
}

/// The old contents stay until `restrict` has been tried, so that nobody else can read the new ones
fn write_after(path: &Path, contents: &[u8], restrict: impl FnOnce(&File) -> io::Result<()>) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(false);
    // Only for new files
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    #[cfg(windows)]
    geyserite_windows::files::hold_if_new(&mut options, path);
    let mut file = options.open(path)?;
    if let Err(error) = restrict(&file) {
        tracing::warn!("Other users of this machine may be able to read {}: {error}", path.display());
    }
    file.set_len(0)?;
    file.write_all(contents)
}

/// Write string to a file
pub fn write_string(path: impl AsRef<Path>, contents: &str) -> Result<(), FileError> {
    fs::write(path, contents).map_err(FileError::Io)
}

/// Write bytes to a file
pub fn write_bytes(path: impl AsRef<Path>, contents: &[u8]) -> Result<(), FileError> {
    fs::write(path, contents).map_err(FileError::Io)
}

/// Copy a file or resource to a destination, creating if it doesn't exist
///
/// Ported from: org/geysermc/geyser/util/FileUtils.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/FileUtils.java
pub fn file_or_copied_from_resource<F>(dest: impl AsRef<Path>, resource_data: &[u8], format: F) -> Result<(), FileError>
where
    F: FnOnce(&str) -> String,
{
    let path = dest.as_ref();
    if !path.exists() {
        // Create parent directories if needed
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let content = String::from_utf8_lossy(resource_data);
        let formatted = format(&content);

        let mut file = File::create(path)?;
        file.write_all(formatted.as_bytes())?;
    }
    Ok(())
}

/// Ensure a directory exists
pub fn ensure_dir(path: impl AsRef<Path>) -> Result<(), FileError> {
    let path = path.as_ref();
    if !path.exists() {
        fs::create_dir_all(path)?;
    }
    Ok(())
}

/// Calculate SHA-256 hash of file contents
///
/// Returns the raw 32-byte SHA-256 hash of the file contents.
pub fn calculate_sha256(path: impl AsRef<Path>) -> Result<Vec<u8>, FileError> {
    Ok(hash_of_file::<sha2::Sha256>(path)?)
}

/// Java reads all of the file at once, but a pack can be larger than what a small container has
pub fn hash_of_file<D: sha2::Digest>(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    let mut hash = D::new();
    let mut part = [0; 8192];
    loop {
        match file.read(&mut part) {
            Ok(0) => return Ok(hash.finalize().to_vec()),
            Ok(length) => hash.update(&part[..length]),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

/// FileUtils struct for Java-style static method access
pub struct FileUtils;

impl FileUtils {
    pub fn load_json<T: DeserializeOwned, R: Read>(reader: R) -> Result<T, FileError> {
        load_json(reader)
    }

    pub fn load_json_file<T: DeserializeOwned>(path: impl AsRef<Path>) -> Result<T, FileError> {
        load_json_file(path)
    }

    pub fn write_json<T: serde::Serialize>(path: impl AsRef<Path>, value: &T) -> Result<(), FileError> {
        write_json(path, value)
    }

    pub fn read_to_string(path: impl AsRef<Path>) -> Result<String, FileError> {
        read_to_string(path)
    }

    pub fn read_to_bytes(path: impl AsRef<Path>) -> Result<Vec<u8>, FileError> {
        read_to_bytes(path)
    }

    pub fn write_string(path: impl AsRef<Path>, contents: &str) -> Result<(), FileError> {
        write_string(path, contents)
    }

    pub fn write_bytes(path: impl AsRef<Path>, contents: &[u8]) -> Result<(), FileError> {
        write_bytes(path, contents)
    }

    pub fn ensure_dir(path: impl AsRef<Path>) -> Result<(), FileError> {
        ensure_dir(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn a_large_file_has_the_hash_of_all_its_parts() {
        use sha2::{Digest, Sha256};

        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("file");
        for length in [0, 1, 8192, 20_000] {
            let content: Vec<_> = (0..length).map(|index| (index % 251) as u8).collect();
            fs::write(&file, &content).unwrap();
            assert_eq!(calculate_sha256(&file).unwrap(), Sha256::digest(&content).to_vec(), "{length}");
        }
    }

    #[test]
    fn a_private_file_of_somebody_else_is_written_all_the_same() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("file");
        fs::write(&path, "the old contents").unwrap();
        write_after(&path, b"new", |_| {
            assert_eq!(fs::read_to_string(&path).unwrap(), "the old contents");
            Err(io::ErrorKind::PermissionDenied.into())
        })
        .unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_reads_a_private_file() {
        use std::os::unix::fs::PermissionsExt;

        let folder = tempfile::tempdir().unwrap();
        let old = folder.path().join("old");
        fs::write(&old, "the old contents").unwrap();
        fs::set_permissions(&old, fs::Permissions::from_mode(0o644)).unwrap();
        for path in [old, folder.path().join("new")] {
            write_private(&path, b"secret").unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), "secret");
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn test_load_json() {
        let json = r#"{"name": "test", "value": 42}"#;
        let cursor = Cursor::new(json);

        #[derive(serde::Deserialize)]
        struct TestData {
            name: String,
            value: i32,
        }

        let data: TestData = load_json(cursor).unwrap();
        assert_eq!(data.name, "test");
        assert_eq!(data.value, 42);
    }
}
