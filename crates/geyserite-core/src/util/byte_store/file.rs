//! What nobody reads moves to a file when the memory is short
//!
//! A read costs a few microseconds as long as the system still has that part of the file in its own
//! memory, which it takes away only when the container has nothing else left.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, OnceLock};

use parking_lot::Mutex;
use tracing::{debug, warn};

use super::disk::Disk;
use super::table::{Place, Table};
use super::ContentHash;

/// So many are written before their memory is given back
const BATCH_COUNT: usize = 1024;

type Open = Box<dyn Fn() -> io::Result<Box<dyn Disk>> + Send + Sync>;

pub(super) struct ByteFile {
    /// How many bytes may be in memory
    budget: usize,
    /// Only opened once it is needed
    open: Open,
    disk: OnceLock<Box<dyn Disk>>,
    wake: SyncSender<()>,
    /// After that nothing is written anymore. What is in memory stays there.
    has_failed: AtomicBool,
    was_full: AtomicBool,
}

impl ByteFile {
    /// The receiver gets something when [`Self::sweep`] has to be called
    pub fn new(budget: usize, open: Open) -> (Self, Receiver<()>) {
        let (wake, woken) = sync_channel(1);
        let has_failed = AtomicBool::new(false);
        (Self { budget, open, disk: OnceLock::new(), wake, has_failed, was_full: AtomicBool::new(false) }, woken)
    }

    pub fn budget(&self) -> usize {
        self.budget
    }

    pub fn wake(&self) {
        // An error means that it is awake already
        let _ = self.wake.try_send(());
    }

    /// May wait for the disk. Bytes that aren't the ones that were written are an error.
    pub fn read(&self, place: Place, content: ContentHash) -> io::Result<Arc<[u8]>> {
        let disk = self.disk.get().ok_or(io::ErrorKind::NotFound)?;
        let mut bytes = vec![0; place.length as usize];
        disk.read(&mut bytes, place.position.into())?;
        if ContentHash::of(&bytes) != content {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "not what was written"));
        }
        Ok(bytes.into())
    }

    /// Moves bytes to the file until there is some room again. Takes as long as the disk needs, so
    /// it has a thread of its own.
    pub fn sweep(&self, table: &Mutex<Table>) {
        while !self.has_failed() {
            let batch = {
                let mut table = table.lock();
                if !table.has_too_much_loaded() {
                    break;
                }
                table.choose(self.budget / 4 * 3, BATCH_COUNT)
            };
            if batch.is_empty() {
                // All of them were in the file already
                table.lock().set_wake_at(self.budget);
                break;
            }
            let places = self.write(table, &batch);
            let mut table = table.lock();
            let mut is_full = false;
            for (index, (number, _)) in batch.iter().enumerate() {
                let place = places.as_ref().ok().and_then(|places| places.get(index).copied());
                is_full |= place.is_none();
                table.set_written(*number, place);
            }
            if let Err(error) = places {
                drop(table);
                self.fail(&format!("could not write: {error}"));
            } else if is_full {
                let loaded = table.loaded_bytes();
                table.set_wake_at(self.budget.max(loaded + self.budget / 4));
                drop(table);
                if !self.was_full.swap(true, Ordering::Relaxed) {
                    warn!("The file for rarely used data is full, more of it stays in memory");
                }
                break;
            } else {
                table.set_wake_at(self.budget);
            }
        }
        self.cut(table);
    }

    /// Returns where they are, for all that fit into the file
    fn write(&self, table: &Mutex<Table>, batch: &[(u32, Arc<[u8]>)]) -> io::Result<Vec<Place>> {
        let disk = match self.disk.get() {
            Some(disk) => disk,
            None => {
                let disk = (self.open)()?;
                self.disk.get_or_init(|| disk)
            }
        };
        let mut places = Vec::with_capacity(batch.len());
        for (_, bytes) in batch {
            let Some(place) = table.lock().take_place(bytes.len()) else { break };
            disk.write(bytes, place.position.into())?;
            places.push(place);
        }
        disk.sync()?;
        Ok(places)
    }

    /// Gives the end of the file back to the disk if much of it is free
    fn cut(&self, table: &Mutex<Table>) {
        if self.has_failed() {
            return;
        }
        let Some(length) = table.lock().cut_file() else { return };
        if let Some(Err(error)) = self.disk.get().map(|disk| disk.set_length(length.into())) {
            self.fail(&format!("could not make it smaller: {error}"));
        }
    }

    pub fn has_failed(&self) -> bool {
        self.has_failed.load(Ordering::Relaxed)
    }

    pub fn fail(&self, reason: &str) {
        if !self.has_failed.swap(true, Ordering::Relaxed) {
            warn!("Rarely used data stays in memory from now on. The file for it doesn't work: {reason}");
        } else {
            debug!("The file for rarely used data: {reason}");
        }
    }
}
