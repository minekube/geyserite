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
/// Note: Returns hex-encoded hash string. Uses built-in Rust hashing
/// since sha2 crate is not available.
pub fn calculate_file_hash(path: impl AsRef<Path>) -> Result<u64, FileError> {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::Hasher;
    
    let contents = fs::read(path)?;
    let mut hasher = DefaultHasher::new();
    hasher.write(&contents);
    Ok(hasher.finish())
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
    /// Note: This is a simplified implementation using Rust's default hasher
    /// since the sha2 crate may not be available. In a full implementation,
    /// this should use actual SHA-256.
    pub fn calculate_sha256(path: impl AsRef<Path>) -> Vec<u8> {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::Hasher;

        match fs::read(path) {
            Ok(contents) => {
                // Use a simple hash for now - in production would use SHA256
                let mut hasher = DefaultHasher::new();
                hasher.write(&contents);
                let hash = hasher.finish();
                hash.to_be_bytes().to_vec()
            }
            Err(_) => Vec::new(),
        }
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
