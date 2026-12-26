//! Large packets that several clients get, like a chunk that all players around it see, are only compressed once
//!
//! The data of deflate consists of blocks. Those of such a packet end with a whole byte and refer to nothing before
//! them, so they can be put into the data of any batch. No client can tell.
//!
//! No Java counterpart: Java compresses a chunk again for everybody.

use std::io;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

/// The sizes for which this is worth it: less is compressed as fast as looked up, and more is rarely the same
const SIZES: std::ops::RangeInclusive<usize> = 8 * 1024..=512 * 1024;

/// Players who are at the same place get the same within this time
const KEPT: Duration = Duration::from_secs(10);

/// How many compressed bytes are kept at most
const MOST_BYTES: usize = 2 * 1024 * 1024;

/// What a packet takes besides its compressed bytes. Many tiny ones would cost nothing without it.
const OVERHEAD: usize = 160;

/// Whoever gets a packet first compresses it, and the others wait for that. Nothing in it if that failed.
type Blocks = Arc<OnceLock<Option<Box<[u8]>>>>;

struct Known {
    /// Of the packet and the level
    hash: [u8; 32],
    blocks: Blocks,
    last_used: Instant,
}

impl Known {
    fn bytes(&self) -> usize {
        self.blocks.get().and_then(Option::as_ref).map_or(0, |blocks| blocks.len()) + OVERHEAD
    }
}

#[derive(Default)]
struct Table {
    /// The ones that were used last come last
    known: Vec<Known>,
}

impl Table {
    fn blocks(&mut self, hash: [u8; 32], now: Instant) -> Blocks {
        let known = match self.known.iter().rposition(|known| known.hash == hash) {
            Some(index) => Known { last_used: now, ..self.known.remove(index) },
            None => Known { hash, blocks: Blocks::default(), last_used: now },
        };
        let blocks = known.blocks.clone();
        self.known.push(known);
        self.forget_old(now);
        blocks
    }

    fn forget_old(&mut self, now: Instant) {
        let mut bytes = 0;
        // Of the last one nobody knows yet how many it has
        let kept = self.known.iter().rev().take_while(|known| {
            bytes += known.bytes();
            bytes <= MOST_BYTES && now.duration_since(known.last_used) < KEPT
        });
        let forgotten = self.known.len() - kept.count();
        self.known.drain(..forgotten);
        if self.known.is_empty() {
            self.known = Vec::new();
        }
    }
}

static TABLE: Mutex<Table> = Mutex::new(Table { known: Vec::new() });

fn table() -> MutexGuard<'static, Table> {
    TABLE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Frees what nobody needed for some time. For when a client leaves, as there may be nobody else.
pub(super) fn forget_old() {
    table().forget_old(Instant::now());
}

/// Whether a packet has a size for which [`append`] is worth it
pub(super) fn is_worth_it(packet: &[u8]) -> bool {
    SIZES.contains(&packet.len())
}

/// Appends the blocks of a large packet. `compress` appends them if nobody made them yet.
pub(super) fn append(
    packet: &[u8],
    level: u32,
    output: &mut Vec<u8>,
    mut compress: impl FnMut(&mut Vec<u8>) -> io::Result<()>,
) -> io::Result<()> {
    let hash = Sha256::new().chain_update(level.to_le_bytes()).chain_update(packet).finalize().into();
    let blocks = table().blocks(hash, Instant::now());
    let mut compressed = None;
    let known = blocks.get_or_init(|| {
        let start = output.len();
        let result = compress(output);
        let blocks = result.is_ok().then(|| output[start..].into());
        compressed = Some(result);
        blocks
    });
    match (compressed, known) {
        (Some(result), _) => result,
        (None, Some(blocks)) => {
            output.extend_from_slice(blocks);
            Ok(())
        }
        // It failed for somebody else
        (None, None) => compress(output),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table_with(sizes: &[usize], now: Instant) -> Table {
        let mut table = Table::default();
        for (index, size) in sizes.iter().enumerate() {
            let blocks = table.blocks([index as u8; 32], now);
            blocks.set(Some(vec![0; *size].into())).unwrap();
        }
        table
    }

    #[test]
    fn keeps_what_was_used_last() {
        let now = Instant::now();
        let mut table = table_with(&[MOST_BYTES / 2, MOST_BYTES / 4, MOST_BYTES / 4 - 3 * OVERHEAD], now);
        assert_eq!(table.known.len(), 3);
        // The first one is used again, so the second one has to go
        assert!(table.blocks([0; 32], now).get().is_some());
        table.blocks([3; 32], now).set(Some(vec![0; 1].into())).unwrap();
        table.forget_old(now);
        assert_eq!(table.known.iter().map(|known| known.hash[0]).collect::<Vec<_>>(), [2, 0, 3]);

        table.forget_old(now + KEPT);
        assert_eq!(table.known.capacity(), 0);
    }

    #[test]
    fn one_compresses_and_the_others_take_it() {
        let packet = vec![0x5A; 9000];
        let compressed = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    let mut output = vec![1];
                    let result = append(&packet, 77, &mut output, |blocks| {
                        compressed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        std::thread::sleep(Duration::from_millis(20));
                        blocks.push(2);
                        Ok(())
                    });
                    result.unwrap();
                    assert_eq!(output, [1, 2]);
                });
            }
        });
        assert_eq!(compressed.into_inner(), 1);
        // Another level has other blocks, and whoever comes after a failure tries it again
        assert!(append(&packet, 78, &mut Vec::new(), |_| Err(io::Error::other("failed"))).is_err());
        let mut output = Vec::new();
        append(&packet, 78, &mut output, |blocks| {
            blocks.push(3);
            Ok(())
        }).unwrap();
        assert_eq!(output, [3]);
    }

    #[test]
    fn only_some_sizes_are_worth_it() {
        let is_worth_it = |size| is_worth_it(&vec![0; size]);
        assert!(is_worth_it(8 * 1024) && is_worth_it(512 * 1024));
        assert!(!is_worth_it(8 * 1024 - 1) && !is_worth_it(512 * 1024 + 1));
    }

    #[test]
    fn many_tiny_blocks_have_a_limit_too() {
        let now = Instant::now();
        let mut table = Table::default();
        for number in 0..20_000u32 {
            let mut hash = [0; 32];
            hash[..4].copy_from_slice(&number.to_le_bytes());
            table.blocks(hash, now).set(Some(vec![0; 30].into())).unwrap();
        }
        assert!(table.known.len() <= MOST_BYTES / OVERHEAD, "{}", table.known.len());
    }
}
