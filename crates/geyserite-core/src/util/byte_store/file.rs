//! What nobody reads moves to a file when the memory is short
//!
//! A read costs a few microseconds as long as the system still has that part of the file in its own
//! memory, which it takes away only when the container has nothing else left.
//!
//! No Java counterpart: there every player has a copy in memory.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;

use parking_lot::Mutex;
use tracing::{debug, warn};

use super::disk::Disk;
use super::space::PAGE;
use super::table::{Place, Table};
use super::ContentHash;

/// So many are written before their memory is given back
const BATCH_COUNT: usize = 1024;
/// So much is written at once
const BLOCK: usize = 64 * 1024;

/// The part of the disk that the file may have, of what is free without it. Others need it as well.
const DISK_SHARE: u64 = 4;

pub(super) struct ByteFile {
    /// How many bytes may be in memory
    budget: usize,
    disk: Box<dyn Disk>,
    wake: SyncSender<()>,
    /// After that nothing is written anymore. What is in memory stays there.
    has_failed: AtomicBool,
    was_full: AtomicBool,
}

impl ByteFile {
    /// The receiver gets something when [`Self::sweep`] has to be called
    pub fn new(budget: usize, disk: Box<dyn Disk>) -> (Self, Receiver<()>) {
        let (wake, woken) = sync_channel(1);
        let has_failed = AtomicBool::new(false);
        (Self { budget, disk, wake, has_failed, was_full: AtomicBool::new(false) }, woken)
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
        let mut bytes = vec![0; place.length as usize];
        self.disk.read(&mut bytes, place.position.into())?;
        if ContentHash::of(&bytes) != content {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "not what was written"));
        }
        Ok(bytes.into())
    }

    /// Moves bytes to the file until there is some room again. Takes as long as the disk needs, so
    /// it has a thread of its own.
    pub fn sweep(&self, table: &Mutex<Table>) {
        while !self.has_failed() {
            // If nobody knows it, the disk says when it is full
            let free = self.disk.free().unwrap_or(u64::MAX);
            let batch = {
                let mut table = table.lock();
                if !table.has_too_much_loaded() {
                    break;
                }
                let length = table.file_length();
                table.allow_file(free.saturating_add(length.into()) / DISK_SHARE);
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
                    warn!("The file for rarely used data or its disk is full, so more of it stays in memory");
                }
                break;
            } else {
                table.set_wake_at(self.budget);
            }
        }
        self.cut(table);
    }

    /// After the file or the disk was full, there may be room again
    pub fn try_again(&self, table: &Mutex<Table>) {
        if self.was_full.load(Ordering::Relaxed) {
            table.lock().set_wake_at(self.budget);
            self.sweep(table);
        }
    }

    /// Returns where they are, for all that fit into the file. That is none if the disk is full.
    fn write(&self, table: &Mutex<Table>, batch: &[(u32, Arc<[u8]>)]) -> io::Result<Vec<Place>> {
        let mut places = Vec::with_capacity(batch.len());
        let mut written = Ok(());
        while written.is_ok() && places.len() < batch.len() {
            let batch = &batch[places.len()..];
            let part = table.lock().take_places(batch.iter().map(|(_, bytes)| bytes.len()));
            let Some(first) = part.first() else { break };
            written = self.write_part(first.position.into(), &batch[..part.len()]);
            places.extend(part);
        }
        match written.and_then(|()| self.disk.sync()) {
            Err(error) if matches!(error.kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded) => {
                // Not even the ones before are sure to be there
                let mut table = table.lock();
                places.into_iter().for_each(|place| table.give_place_back(place));
                Ok(Vec::new())
            }
            result => result.map(|()| places),
        }
    }

    /// Writes them one after the other. Only whole pages, so that the system never has to read one.
    fn write_part(&self, mut position: u64, part: &[(u32, Arc<[u8]>)]) -> io::Result<()> {
        const PAGE_LENGTH: usize = PAGE as usize;
        let mut block = Vec::with_capacity(BLOCK);
        for (_, bytes) in part {
            block.extend_from_slice(bytes);
            if block.len() >= BLOCK {
                let pages = block.len() / PAGE_LENGTH * PAGE_LENGTH;
                self.disk.write(&block[..pages], position)?;
                block.drain(..pages);
                position += pages as u64;
            }
        }
        block.resize(block.len().next_multiple_of(PAGE_LENGTH), 0);
        if block.is_empty() {
            Ok(())
        } else {
            self.disk.write(&block, position)
        }
    }

    #[cfg(test)]
    pub fn move_one(&self, table: &Mutex<Table>, number: u32) {
        let batch = table.lock().choose_one(number);
        let places = self.write(table, &batch).unwrap();
        for ((number, _), place) in batch.iter().zip(places) {
            table.lock().set_written(*number, Some(place));
        }
    }

    /// Gives the end of the file back to the disk if much of it is free
    fn cut(&self, table: &Mutex<Table>) {
        if self.has_failed() {
            return;
        }
        let Some(length) = table.lock().cut_file() else { return };
        if let Some(Err(error)) = Some(self.disk.set_length(length.into())) {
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
