//! The files of packs that were downloaded from a URL
//!
//! No Java counterpart: this is different on purpose. Java writes a new file each time it looks whether the pack at a URL
//! is another one now, which clients can cause every 15 minutes, and only deletes them an hour later at the next start.
//! That can fill the disk of a server. Here a download that isn't used is deleted right away, and one that was replaced
//! as soon as no player can ask for it anymore.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};

use parking_lot::Mutex;

use crate::pack::path::GeyserPathPackCodec;
use crate::util::web::RemotePackMetadata;
use crate::util::web_utils::save_pack_metadata;

/// The pack of each URL that new players get, by the file with its metadata
static IN_USE: LazyLock<Mutex<HashMap<PathBuf, Arc<RemotePack>>>> = LazyLock::new(Mutex::default);

/// A file that is deleted when this is dropped, unless it is kept
pub(crate) struct RemotePackFile {
    path: PathBuf,
    is_kept: AtomicBool,
}

impl RemotePackFile {
    pub(crate) fn temporary(path: PathBuf) -> Self {
        Self { path, is_kept: AtomicBool::new(false) }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for RemotePackFile {
    fn drop(&mut self) {
        if self.is_kept.load(Ordering::Acquire) {
            return;
        }
        match fs::remove_file(&self.path) {
            Ok(()) => tracing::debug!("Deleted the resource pack {} as it is not in use", self.path.display()),
            // It could also not be created, or was deleted because it changed before a reload
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => tracing::warn!("Could not delete the resource pack {}: {error}", self.path.display()),
        }
    }
}

/// A pack that was downloaded. Everybody who can read it has the same one.
pub(crate) struct RemotePack {
    codec: GeyserPathPackCodec,
    file: RemotePackFile,
    /// Tells the next start whether it has to be downloaded again. There is one for each URL.
    metadata_file: PathBuf,
    metadata: RemotePackMetadata,
}

impl RemotePack {
    /// A new download, which is only for a moment until `use_from_now_on`
    pub(crate) fn downloaded(file: RemotePackFile, metadata_file: PathBuf, metadata: RemotePackMetadata) -> Self {
        Self { codec: GeyserPathPackCodec::new(file.path().to_owned()), file, metadata_file, metadata }
    }

    /// One of an earlier start
    pub(crate) fn cached(metadata_file: PathBuf, metadata: RemotePackMetadata) -> Self {
        let file = RemotePackFile { path: metadata.file_path.clone(), is_kept: AtomicBool::new(true) };
        Self::downloaded(file, metadata_file, metadata)
    }

    pub(crate) fn codec(&self) -> &GeyserPathPackCodec {
        &self.codec
    }

    pub(crate) fn path(&self) -> &Path {
        self.file.path()
    }

    /// New players get this one instead of the last one from the URL, which is deleted once nobody has it anymore.
    /// If the same file is in use already, as for a URL that is in the configuration twice, that one is returned: only
    /// then everybody who can read the file is known.
    pub(crate) fn use_from_now_on(self) -> Result<Arc<Self>, String> {
        if !self.file.is_kept.load(Ordering::Acquire) {
            save_pack_metadata(&self.metadata_file, &self.metadata).map_err(|error| {
                // A part of it would be worse than nothing
                let _ = fs::remove_file(&self.metadata_file);
                format!("Failed to write cached pack metadata: {error}")
            })?;
            self.file.is_kept.store(true, Ordering::Release);
        }
        let pack = Arc::new(self);
        let mut in_use = IN_USE.lock();
        if let Some(same) = in_use.get(&pack.metadata_file).filter(|last| last.path() == pack.path()) {
            return Ok(same.clone());
        }
        let last = in_use.insert(pack.metadata_file.clone(), pack.clone());
        drop(in_use);
        if let Some(last) = last {
            last.file.is_kept.store(false, Ordering::Release);
        }
        Ok(pack)
    }
}
