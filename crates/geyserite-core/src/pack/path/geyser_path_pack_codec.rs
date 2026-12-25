//! Path-based resource pack codec
//!
//! Ported from: org/geysermc/geyser/pack/path/GeyserPathPackCodec.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/path/GeyserPathPackCodec.java

use crate::pack::GeyserResourcePack;
use crate::registry::loader::ResourcePackLoader;
use crate::util::FileUtils;
use crate::GeyserImpl;
use geyserite_api::pack::{PackCodec, PathPackCodec, ReadSeek};
use parking_lot::Mutex;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Path-based resource pack codec
///
/// Reads resource packs from the filesystem and caches their SHA256 and size.
pub struct GeyserPathPackCodec {
    path: PathBuf,
    last_modified: Mutex<Option<SystemTime>>,
    sha256: Mutex<Option<Vec<u8>>>,
    size: Mutex<Option<u64>>,
}

impl Clone for GeyserPathPackCodec {
    fn clone(&self) -> Self {
        Self::new(self.path.clone())
    }
}

impl GeyserPathPackCodec {
    /// Creates a new path pack codec
    ///
    /// # Arguments
    /// * `path` - The path to the resource pack file
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            last_modified: Mutex::new(None),
            sha256: Mutex::new(None),
            size: Mutex::new(None),
        }
    }

    /// Checks if the file has been modified and invalidates caches if so
    fn check_last_modified(&self) {
        match std::fs::metadata(&self.path) {
            Ok(metadata) => {
                if let Ok(modified) = metadata.modified() {
                    let mut last_modified = self.last_modified.lock();
                    if let Some(last_mod) = *last_modified {
                        if modified > last_mod {
                            GeyserImpl::instance()
                                .logger()
                                .warning(&format!(
                                    "Detected a change in the resource pack {:?}. \
                                    This is likely to cause undefined behavior for new clients joining. \
                                    It is suggested you restart Geyser.",
                                    self.path
                                ));
                            *last_modified = Some(modified);
                            *self.sha256.lock() = None;
                            *self.size.lock() = None;
                        }
                    } else {
                        *last_modified = Some(modified);
                    }
                }
            }
            Err(e) => {
                panic!("Could not check last modified time: {}", e);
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

    /// Creates a resource pack from this codec
    pub fn create(&self) -> Result<GeyserResourcePack, String> {
        ResourcePackLoader::read_pack(&self.path)
    }
}

impl PackCodec for GeyserPathPackCodec {
    fn sha256(&self) -> Vec<u8> {
        self.check_last_modified();
        if let Some(ref sha256) = *self.sha256.lock() {
            return sha256.clone();
        }

        let sha256 = FileUtils::calculate_sha256(&self.path);
        *self.sha256.lock() = Some(sha256.clone());
        sha256
    }

    fn size(&self) -> u64 {
        self.check_last_modified();
        if let Some(size) = *self.size.lock() {
            return size;
        }

        match std::fs::metadata(&self.path) {
            Ok(metadata) => {
                let size = metadata.len();
                *self.size.lock() = Some(size);
                size
            }
            Err(e) => {
                panic!("Could not get file size of path {:?}: {}", self.path, e);
            }
        }
    }

    fn serialize(&self) -> io::Result<Box<dyn ReadSeek>> {
        Ok(Box::new(File::open(&self.path)?))
    }

    fn as_path_codec(&self) -> Option<&dyn PathPackCodec> {
        Some(self)
    }
}

impl PathPackCodec for GeyserPathPackCodec {
    fn path(&self) -> &Path {
        self.check_last_modified();
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Panics are caught, and the pack is still for everybody
    #[test]
    fn packs_can_be_read_after_a_panic() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("pack.zip");
        std::fs::write(&file, "pack").unwrap();
        let codec = GeyserPathPackCodec::new(file);
        std::thread::scope(|scope| {
            let panicked = scope.spawn(|| {
                let _held = (codec.last_modified.lock(), codec.sha256.lock(), codec.size.lock());
                panic!("on purpose");
            });
            panicked.join().unwrap_err();
        });
        assert_eq!((codec.size(), codec.sha256().len()), (4, 32));
    }
}
