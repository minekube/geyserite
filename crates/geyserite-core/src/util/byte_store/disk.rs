//! The file itself, which has no name and is gone with the process
//!
//! No Java counterpart: there every player has a copy in memory.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// Everything can be slow, and is called without a lock that others need
pub(super) trait Disk: Send + Sync {
    fn read(&self, buffer: &mut [u8], position: u64) -> io::Result<()>;
    fn write(&self, data: &[u8], position: u64) -> io::Result<()>;
    /// Until it is really written. Only then an error can't come anymore, and only then the system
    /// can use the memory for something else.
    fn sync(&self) -> io::Result<()>;
    fn set_length(&self, length: u64) -> io::Result<()>;
    /// How many bytes are free on the disk
    fn free(&self) -> io::Result<u64>;
}

impl Disk for File {
    #[cfg(unix)]
    fn read(&self, buffer: &mut [u8], position: u64) -> io::Result<()> {
        std::os::unix::fs::FileExt::read_exact_at(self, buffer, position)
    }

    #[cfg(windows)]
    fn read(&self, mut buffer: &mut [u8], mut position: u64) -> io::Result<()> {
        while !buffer.is_empty() {
            let count = std::os::windows::fs::FileExt::seek_read(self, buffer, position)?;
            if count == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            buffer = &mut buffer[count..];
            position += count as u64;
        }
        Ok(())
    }

    #[cfg(unix)]
    fn write(&self, data: &[u8], position: u64) -> io::Result<()> {
        std::os::unix::fs::FileExt::write_all_at(self, data, position)
    }

    #[cfg(windows)]
    fn write(&self, mut data: &[u8], mut position: u64) -> io::Result<()> {
        while !data.is_empty() {
            let count = std::os::windows::fs::FileExt::seek_write(self, data, position)?;
            if count == 0 {
                return Err(io::ErrorKind::WriteZero.into());
            }
            data = &data[count..];
            position += count as u64;
        }
        Ok(())
    }

    fn sync(&self) -> io::Result<()> {
        self.sync_data()
    }

    fn set_length(&self, length: u64) -> io::Result<()> {
        self.set_len(length)
    }

    #[cfg(unix)]
    fn free(&self) -> io::Result<u64> {
        use std::os::fd::AsRawFd;

        let mut system = std::mem::MaybeUninit::<libc::statvfs>::zeroed();
        // SAFETY: the file is open and the buffer is what the function fills
        let system = unsafe {
            if libc::fstatvfs(self.as_raw_fd(), system.as_mut_ptr()) != 0 {
                return Err(io::Error::last_os_error());
            }
            system.assume_init()
        };
        // Without what is only for the administrator
        #[expect(trivial_numeric_casts, reason = "their type is another one on each system")]
        let (blocks, size) = (system.f_bavail as u64, system.f_frsize as u64);
        Ok(blocks.saturating_mul(size))
    }

    #[cfg(windows)]
    fn free(&self) -> io::Result<u64> {
        geyserite_windows::files::free_space(self)
    }
}

/// A file without a name in the first of these folders that allows it. Also tells where it is, and
/// why it isn't in one of the others.
pub(super) fn open(folders: &[PathBuf]) -> io::Result<(File, String)> {
    let mut errors = Vec::new();
    for folder in folders {
        match open_in(folder) {
            Ok(file) => {
                let skipped =
                    if errors.is_empty() { String::new() } else { format!(" (not in {})", errors.join(", ")) };
                return Ok((file, format!("{}{skipped}", folder.display())));
            }
            Err(error) => errors.push(format!("{}: {error}", folder.display())),
        }
    }
    Err(io::Error::other(errors.join(", ")))
}

fn open_in(folder: &Path) -> io::Result<File> {
    let file = tempfile::tempfile_in(folder)?;
    // It never had a name that others could open, but the file can still be found through the process
    // Windows opens it for nobody else
    #[cfg(unix)]
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    if is_in_memory(&file)? {
        return Err(io::Error::other("its files are in the memory"));
    }
    Ok(file)
}

/// The files of some systems are in the memory, often the ones in `/tmp`
#[cfg(target_os = "linux")]
fn is_in_memory(file: &File) -> io::Result<bool> {
    use std::os::fd::AsRawFd;

    const RAMFS_MAGIC: u32 = 0x8584_58F6;
    let mut system = std::mem::MaybeUninit::<libc::statfs>::zeroed();
    // SAFETY: the file is open and the buffer is what the function fills
    let system = unsafe {
        if libc::fstatfs(file.as_raw_fd(), system.as_mut_ptr()) != 0 {
            return Err(io::Error::last_os_error());
        }
        system.assume_init()
    };
    Ok([libc::TMPFS_MAGIC as u32, RAMFS_MAGIC].contains(&(system.f_type as u32)))
}

#[cfg(not(target_os = "linux"))]
fn is_in_memory(_: &File) -> io::Result<bool> {
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_else_can_find_the_file() {
        let folder = tempfile::tempdir().unwrap();
        // The first folder that works
        let folders = [folder.path().join("missing"), folder.path().to_owned()];
        let (file, place) = open(&folders).unwrap();
        assert!(place.starts_with(&*folder.path().to_string_lossy()) && place.contains("missing: "), "{place}");
        file.write(b"0123456789", 5).unwrap();
        Disk::sync(&file).unwrap();
        let mut read = [0; 3];
        Disk::read(&file, &mut read, 7).unwrap();
        assert_eq!(&read, b"234");
        assert!(Disk::read(&file, &mut read, 13).is_err());
        assert!(Disk::free(&file).unwrap() > 0);
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
            let metadata = file.metadata().unwrap();
            assert_eq!((metadata.nlink(), metadata.mode() & 0o777), (0, 0o600));
        }
    }

    #[test]
    fn every_folder_that_does_not_work_is_named() {
        let folder = tempfile::tempdir().unwrap();
        let error = open(&[folder.path().join("one"), folder.path().join("two")]).unwrap_err().to_string();
        assert!(error.contains("one: ") && error.contains("two: "), "{error}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_in_the_memory_does_not_help() {
        let shared_memory = PathBuf::from("/dev/shm");
        assert!(open(std::slice::from_ref(&shared_memory)).unwrap_err().to_string().contains("are in the memory"));
        // The next folder is on a disk, unless the machine has none
        let config_folder = tempfile::tempdir_in(".").unwrap();
        let (file, place) = open(&[shared_memory, config_folder.path().to_owned()]).unwrap();
        assert!(place.contains("(not in /dev/shm: its files are in the memory)"), "{place}");
        assert!(!is_in_memory(&file).unwrap());
    }
}
