//! Path-based resource pack codec
//!
//! Ported from: org/geysermc/geyser/pack/path/GeyserPathPackCodec.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/path/GeyserPathPackCodec.java

use crate::pack::ResourcePackBuilder;
use crate::registry::loader::ResourcePackLoader;
use crate::util::FileUtils;
use crate::GeyserImpl;
use std::fs::File;
use std::io::{self, Read, Seek};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Path-based resource pack codec
///
/// Reads resource packs from the filesystem and caches their SHA256 and size.
pub struct GeyserPathPackCodec {
    path: PathBuf,
    last_modified: Option<SystemTime>,
    sha256: Option<Vec<u8>>,
    size: Option<u64>,
}

impl GeyserPathPackCodec {
    /// Creates a new path pack codec
    ///
    /// # Arguments
    /// * `path` - The path to the resource pack file
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            last_modified: None,
            sha256: None,
            size: None,
        }
    }

    /// Returns the path to the resource pack
    pub fn path(&mut self) -> &Path {
        self.check_last_modified();
        &self.path
    }

    /// Returns the SHA256 hash of the resource pack
    pub fn sha256(&mut self) -> &[u8] {
        self.check_last_modified();
        if let Some(ref sha256) = self.sha256 {
            return sha256;
        }

        let sha256 = FileUtils::calculate_sha256(&self.path);
        self.sha256 = Some(sha256);
        self.sha256.as_ref().unwrap()
    }

    /// Returns the size of the resource pack file
    pub fn size(&mut self) -> u64 {
        self.check_last_modified();
        if let Some(size) = self.size {
            return size;
        }

        match std::fs::metadata(&self.path) {
            Ok(metadata) => {
                let size = metadata.len();
                self.size = Some(size);
                size
            }
            Err(e) => {
                panic!("Could not get file size of path {:?}: {}", self.path, e);
            }
        }
    }

    /// Serializes the resource pack to a seekable byte channel
    ///
    /// # Returns
    /// A file handle positioned at the start of the pack
    pub fn serialize(&self) -> io::Result<File> {
        File::open(&self.path)
    }

    /// Creates a resource pack builder from this codec
    pub fn create_builder(&self) -> ResourcePackBuilder {
        ResourcePackLoader::read_pack(&self.path)
    }

    /// Creates a resource pack from this codec
    pub fn create(&self) -> ResourcePack {
        self.create_builder().build()
    }

    /// Checks if the file has been modified and invalidates caches if so
    fn check_last_modified(&mut self) {
        match std::fs::metadata(&self.path) {
            Ok(metadata) => {
                if let Ok(modified) = metadata.modified() {
                    if let Some(last_modified) = self.last_modified {
                        if modified > last_modified {
                            GeyserImpl::instance()
                                .logger()
                                .warning(&format!(
                                    "Detected a change in the resource pack {:?}. \
                                    This is likely to cause undefined behavior for new clients joining. \
                                    It is suggested you restart Geyser.",
                                    self.path
                                ));
                            self.last_modified = Some(modified);
                            self.sha256 = None;
                            self.size = None;
                        }
                    } else {
                        self.last_modified = Some(modified);
                    }
                }
            }
            Err(e) => {
                panic!("Could not check last modified time: {}", e);
            }
        }
    }
}

/// Placeholder for ResourcePack
pub struct ResourcePack;
