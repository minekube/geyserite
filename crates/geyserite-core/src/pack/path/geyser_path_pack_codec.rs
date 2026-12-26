//! Path-based resource pack codec
//!
//! Ported from: org/geysermc/geyser/pack/path/GeyserPathPackCodec.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/path/GeyserPathPackCodec.java

use crate::erosion::off_workers;
use crate::pack::GeyserResourcePack;
use crate::registry::loader::ResourcePackLoader;
use crate::util::file_utils::calculate_sha256;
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
                panic!("Could not check last modified time: {e}");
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
        // That takes a while for a large pack. Players who need it at the same time wait for one of them.
        off_workers(|| {
            self.check_last_modified();
            let calculate = || calculate_sha256(&self.path).expect("Could not calculate pack hash");
            self.sha256.lock().get_or_insert_with(calculate).clone()
        })
    }

    fn size(&self) -> u64 {
        self.check_last_modified();
        let known = *self.size.lock();
        if let Some(size) = known {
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
    use sha2::{Digest, Sha256};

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

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn the_hash_of_a_large_pack_holds_up_nobody() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("pack.zip");
        std::fs::write(&file, "pack").unwrap();
        let codec = std::sync::Arc::new(GeyserPathPackCodec::new(file));
        // As if somebody else is calculating it
        let calculating = codec.sha256.lock();
        let (started, has_started) = std::sync::mpsc::channel();
        let waiting = tokio::spawn({
            let codec = codec.clone();
            async move {
                started.send(()).unwrap();
                codec.sha256()
            }
        });
        has_started.recv().unwrap();
        // There is only one thread for tasks
        let (done, is_done) = std::sync::mpsc::channel();
        tokio::spawn(async move { done.send(()) });
        is_done.recv_timeout(std::time::Duration::from_secs(10)).expect("the other task was held up");
        drop(calculating);
        assert_eq!(waiting.await.unwrap(), Sha256::digest("pack").to_vec());
    }
}
