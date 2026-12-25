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
pub fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    // The mode above is only for new files
    #[cfg(unix)]
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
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
pub fn file_or_copied_from_resource<F>(
    dest: impl AsRef<Path>,
    resource_data: &[u8],
    format: F,
) -> Result<(), FileError>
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
    use sha2::{Sha256, Digest};

    let contents = fs::read(path)?;
    let hash = Sha256::digest(&contents);
    Ok(hash.to_vec())
}

/// Calculate SHA-1 hash of file contents
///
/// Returns the raw 20-byte SHA-1 hash of the file contents.
pub fn calculate_sha1(path: impl AsRef<Path>) -> Result<Vec<u8>, FileError> {
    use sha1::{Sha1, Digest};

    let contents = fs::read(path)?;
    let hash = Sha1::digest(&contents);
    Ok(hash.to_vec())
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

    /// Calculate SHA-256 hash of a file
    ///
    /// Returns raw 32-byte SHA-256 hash of file contents, or empty vec on error.
    pub fn calculate_sha256(path: impl AsRef<Path>) -> Vec<u8> {
        calculate_sha256(path).unwrap_or_default()
    }

    /// Calculate SHA-1 hash of a file
    ///
    /// Returns raw 20-byte SHA-1 hash of file contents, or empty vec on error.
    pub fn calculate_sha1(path: impl AsRef<Path>) -> Vec<u8> {
        calculate_sha1(path).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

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
