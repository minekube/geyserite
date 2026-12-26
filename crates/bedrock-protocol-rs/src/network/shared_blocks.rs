//! Large packets that several clients get, like a chunk that all players around it see, are only compressed once
//!
//! The data of deflate consists of blocks. Those of such a packet end with a whole byte and refer to nothing before
//! them, so they can be put into the data of any batch. No client can tell.
//!
//! No Java counterpart: Java compresses a chunk again for everybody.

use std::collections::{HashMap, VecDeque};
use std::io;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

/// The sizes for which this is worth it: less is compressed as fast as looked up, and more is rarely the same
const SIZES: std::ops::RangeInclusive<usize> = 8 * 1024..=512 * 1024;

/// Players who are at the same place get the same within this time
const KEPT: Duration = Duration::from_secs(10);

/// How many compressed bytes are kept at most
const MOST_BYTES: usize = 2 * 1024 * 1024;

/// With no more bytes than this it is small, like a skin. Those have room of their own, or the chunks of one player
/// who joins would replace the skins that the next one needs.
const SMALL: usize = 12 * 1024;
const MOST_SMALL_BYTES: usize = 1024 * 1024;

/// What a packet takes besides its compressed bytes. Many tiny ones would cost nothing without it.
const OVERHEAD: usize = 160;

/// How long blocks stay in the store that several clients got at different times, like those who join one after the
/// other in a lobby. There everybody needs all the chunks, which are more than fit into [`MOST_BYTES`].
const KEPT_IN_STORE: Duration = Duration::from_secs(60);

/// Of how many packets it is known that somebody got them. Only the second one shows that others are at the same place,
/// so the chunks of a player who is alone are never stored.
const ASKED_FOR: usize = 4096;

/// Where blocks are kept for longer, as they don't have to be in memory for that
pub trait BlockStore: Send + Sync {
    fn store(&self, blocks: &[u8]) -> Arc<dyn StoredBlocks>;

    /// How many bytes may be in there now
    fn room(&self) -> usize;
}

pub trait StoredBlocks: Send + Sync {
    /// Nothing if they are lost
    fn read(&self) -> Option<Arc<[u8]>>;
}

static STORE: OnceLock<Box<dyn BlockStore>> = OnceLock::new();

/// Without a store blocks are only kept for a moment. The first one stays.
pub fn keep_blocks_in(store: Box<dyn BlockStore>) {
    let _ = STORE.set(store);
}

/// Whoever gets a packet first compresses it, and the others wait for that. Nothing in it if that failed.
type Blocks = Arc<OnceLock<Option<Box<[u8]>>>>;

struct Known {
    /// Of the packet and the level
    hash: [u8; 32],
    blocks: Blocks,
    since: Instant,
    last_used: Instant,
}

impl Known {
    fn bytes(&self) -> usize {
        self.blocks.get().and_then(Option::as_ref).map_or(0, |blocks| blocks.len()) + OVERHEAD
    }
}

struct Stored {
    blocks: Arc<dyn StoredBlocks>,
    bytes: usize,
    last_used: Instant,
}

/// The blocks that go around in a crowd
#[derive(Default)]
struct Repeated {
    /// The start of the hashes, the last ones come last
    asked_for: VecDeque<u64>,
    stored: HashMap<[u8; 32], Stored>,
    bytes: usize,
}

impl Repeated {
    /// Whether somebody asked for the packet before. From now on somebody did.
    fn ask_for(&mut self, hash: &[u8; 32]) -> bool {
        let start = u64::from_le_bytes(std::array::from_fn(|index| hash[index]));
        if self.asked_for.contains(&start) {
            return true;
        }
        if self.asked_for.len() == ASKED_FOR {
            self.asked_for.pop_front();
        }
        self.asked_for.push_back(start);
        false
    }

    fn get(&mut self, hash: &[u8; 32], now: Instant) -> Option<Arc<dyn StoredBlocks>> {
        let stored = self.stored.get_mut(hash)?;
        stored.last_used = now;
        Some(stored.blocks.clone())
    }

    fn add(&mut self, hash: [u8; 32], blocks: Arc<dyn StoredBlocks>, bytes: usize, room: usize, now: Instant) {
        self.bytes += bytes;
        if let Some(before) = self.stored.insert(hash, Stored { blocks, bytes, last_used: now }) {
            self.bytes -= before.bytes;
        }
        self.forget_old(room, now);
    }

    fn remove(&mut self, hash: &[u8; 32]) {
        if let Some(stored) = self.stored.remove(hash) {
            self.bytes -= stored.bytes;
        }
    }

    fn forget_old(&mut self, room: usize, now: Instant) {
        let bytes = &mut self.bytes;
        self.stored.retain(|_, stored| {
            let stays = now.duration_since(stored.last_used) < KEPT_IN_STORE;
            *bytes -= if stays { 0 } else { stored.bytes };
            stays
        });
        while self.bytes > room {
            // The newest ones go first. When a crowd needs more than there is room for, everybody still finds the rest,
            // while without the oldest ones nobody would find anything.
            let Some(hash) = self.stored.iter().max_by_key(|(_, stored)| stored.last_used).map(|(hash, _)| *hash) else { break };
            self.remove(&hash);
        }
        if self.stored.is_empty() {
            self.stored = HashMap::new();
        }
    }
}

#[derive(Default)]
struct Table {
    /// The ones that were used last come last
    known: Vec<Known>,
    repeated: Repeated,
}

impl Table {
    fn blocks(&mut self, hash: [u8; 32], now: Instant) -> Blocks {
        let known = match self.known.iter().rposition(|known| known.hash == hash) {
            Some(index) => Known { last_used: now, ..self.known.remove(index) },
            None => Known { hash, blocks: Blocks::default(), since: now, last_used: now },
        };
        let blocks = known.blocks.clone();
        self.known.push(known);
        self.forget_old(now);
        blocks
    }

    fn forget_old(&mut self, now: Instant) {
        self.known.retain(|known| now.duration_since(known.last_used) < KEPT);
        let is_small = |known: &Known| known.bytes() <= SMALL;
        let bytes = |known: &[Known], small: bool| -> usize {
            known.iter().filter(|known| is_small(known) == small).map(Known::bytes).sum()
        };
        // Players who walk together need the last chunks
        let mut large = bytes(&self.known, false);
        while large > MOST_BYTES {
            let Some(oldest) = self.known.iter().position(|known| !is_small(known)) else { break };
            large -= self.known.remove(oldest).bytes();
        }
        // Everybody who joins needs all skins in the same order, so the one that was used the longest ago is the next.
        // If there isn't room for all, the ones that came last have to go, and the others are found every time.
        let mut small = bytes(&self.known, true);
        while small > MOST_SMALL_BYTES {
            let small_ones = self.known.iter().enumerate().filter(|(_, known)| is_small(known));
            let Some((newest, _)) = small_ones.max_by_key(|(_, known)| known.since) else { break };
            small -= self.known.remove(newest).bytes();
        }
        if self.known.is_empty() {
            self.known = Vec::new();
        }
    }
}

static TABLE: LazyLock<Mutex<Table>> = LazyLock::new(Mutex::default);

fn table() -> MutexGuard<'static, Table> {
    TABLE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Frees what nobody needed for some time. For when nothing may be compressed anymore, like after a client left.
pub fn forget_old() {
    let now = Instant::now();
    let mut table = table();
    table.forget_old(now);
    table.repeated.forget_old(room(), now);
}

fn room() -> usize {
    STORE.get().map_or(0, |store| store.room())
}

/// The blocks if they are in the store. Reading them can wait for the disk, which nobody else waits for.
fn read_stored(hash: &[u8; 32]) -> Option<Arc<[u8]>> {
    let stored = table().repeated.get(hash, Instant::now())?;
    let blocks = stored.read();
    if blocks.is_none() {
        table().repeated.remove(hash);
    }
    blocks
}

/// Keeps blocks for longer that more than one client got
fn store(hash: [u8; 32], blocks: &[u8]) {
    let Some(store) = STORE.get() else { return };
    let room = store.room();
    if blocks.len() > room || table().repeated.stored.contains_key(&hash) {
        return;
    }
    // Not with the lock, as the store has work with it
    let stored = store.store(blocks);
    table().repeated.add(hash, stored, blocks.len(), room, Instant::now());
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
    let hash: [u8; 32] = Sha256::new().chain_update(level.to_le_bytes()).chain_update(packet).finalize().into();
    if let Some(blocks) = read_stored(&hash) {
        output.extend_from_slice(&blocks);
        return Ok(());
    }
    let (blocks, is_repeated) = {
        let mut table = table();
        (table.blocks(hash, Instant::now()), table.repeated.ask_for(&hash))
    };
    let mut compressed = None;
    let known = blocks.get_or_init(|| {
        let start = output.len();
        let result = compress(output);
        let blocks = result.is_ok().then(|| output[start..].into());
        compressed = Some(result);
        blocks
    });
    if let Some(blocks) = known.as_ref().filter(|blocks| is_repeated && blocks.len() > SMALL) {
        store(hash, blocks);
    }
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
        table.blocks([3; 32], now).set(Some(vec![0; SMALL + 1].into())).unwrap();
        table.forget_old(now);
        assert_eq!(table.known.iter().map(|known| known.hash[0]).collect::<Vec<_>>(), [2, 0, 3]);

        table.forget_old(now + KEPT);
        assert_eq!(table.known.capacity(), 0);
    }

    /// Everything is there, or everything is lost
    #[derive(Default)]
    struct TestStore(Arc<std::sync::atomic::AtomicBool>);

    struct TestBlocks(Arc<[u8]>, Arc<std::sync::atomic::AtomicBool>);

    impl BlockStore for TestStore {
        fn store(&self, blocks: &[u8]) -> Arc<dyn StoredBlocks> {
            Arc::new(TestBlocks(blocks.into(), self.0.clone()))
        }

        fn room(&self) -> usize {
            32 * 1024 * 1024
        }
    }

    impl StoredBlocks for TestBlocks {
        fn read(&self) -> Option<Arc<[u8]>> {
            (!self.1.load(std::sync::atomic::Ordering::Relaxed)).then(|| self.0.clone())
        }
    }

    /// They join one after the other, and each needs more chunks than are kept without the store
    #[test]
    fn a_crowd_needs_each_chunk_compressed_only_twice() {
        const CHUNKS: u32 = 330;
        let is_lost = Arc::<std::sync::atomic::AtomicBool>::default();
        keep_blocks_in(Box::new(TestStore(is_lost.clone())));
        let chunk = |number: u32| [&number.to_le_bytes()[..], &[0xC5; 20_000]].concat();
        let join = || {
            let mut compressed = 0;
            for number in 0..CHUNKS {
                let packet = chunk(number);
                let mut output = vec![9];
                append(&packet, 6, &mut output, |output| {
                    compressed += 1;
                    Ok(output.extend_from_slice(&packet))
                })
                .unwrap();
                assert!(output[0] == 9 && output[1..] == packet);
            }
            compressed
        };
        assert_eq!([join(), join(), join(), join()], [CHUNKS, CHUNKS, 0, 0]);
        is_lost.store(true, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(join(), CHUNKS);
    }

    #[test]
    fn the_store_has_a_limit_and_an_end() {
        const ROOM: usize = 1_000_000;
        let now = Instant::now();
        let mut repeated = Repeated::default();
        let blocks: Arc<dyn StoredBlocks> = Arc::new(TestBlocks([].into(), Arc::default()));
        for number in 0..100u8 {
            assert!(!repeated.ask_for(&[number; 32]));
            assert!(repeated.ask_for(&[number; 32]));
            repeated.add([number; 32], blocks.clone(), 20_000, ROOM, now + Duration::from_millis(number.into()));
        }
        // If there isn't room for all, everybody finds the same ones instead of nothing
        assert_eq!((repeated.stored.len(), repeated.bytes), (50, ROOM));
        assert!((0..50).all(|number| repeated.stored.contains_key(&[number; 32])));

        let later = now + KEPT_IN_STORE;
        repeated.get(&[3; 32], later);
        repeated.forget_old(ROOM, later + Duration::from_secs(1));
        assert_eq!((repeated.stored.len(), repeated.bytes), (1, 20_000));
        repeated.forget_old(ROOM, later + KEPT_IN_STORE);
        assert_eq!((repeated.stored.capacity(), repeated.bytes), (0, 0));
        assert!(repeated.asked_for.len() == 100 && (0..5000u32).all(|number| {
            let mut hash = [0xFF; 32];
            hash[..4].copy_from_slice(&number.to_le_bytes());
            !repeated.ask_for(&hash)
        }));
        assert_eq!(repeated.asked_for.len(), ASKED_FOR);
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
        append(&packet, 78, &mut output, |blocks| Ok(blocks.push(3))).unwrap();
        assert_eq!(output, [3]);
    }

    #[test]
    fn only_some_sizes_are_worth_it() {
        let is_worth_it = |size| is_worth_it(&vec![0; size]);
        assert!(is_worth_it(8 * 1024) && is_worth_it(512 * 1024));
        assert!(!is_worth_it(8 * 1024 - 1) && !is_worth_it(512 * 1024 + 1));
    }

    /// Like the skins of a lobby, where everybody who joins needs all chunks as well
    #[test]
    fn small_ones_stay_while_large_ones_come_and_go() {
        let now = Instant::now();
        let mut table = table_with(&[SMALL / 4; 100], now);
        for number in 100..200 {
            table.blocks([number; 32], now).set(Some(vec![0; 50_000].into())).unwrap();
        }
        table.forget_old(now);
        assert!((0..100).all(|number| table.known.iter().any(|known| known.hash == [number; 32])));
        assert!(table.known.iter().map(Known::bytes).sum::<usize>() <= MOST_BYTES + MOST_SMALL_BYTES);
        table.forget_old(now + KEPT);
        assert!(table.known.is_empty());
    }

    /// With a table that forgets the oldest ones, nobody would find any of them
    #[test]
    fn most_skins_are_found_if_there_is_no_room_for_all() {
        const SKINS: usize = 100;
        const SIZE: usize = SMALL - OVERHEAD;
        let start = Instant::now();
        let mut table = Table::default();
        let mut found = 0;
        for step in 0..5 * SKINS {
            let now = start + Duration::from_millis(step as u64);
            let blocks = table.blocks([(step % SKINS) as u8; 32], now);
            if blocks.get().is_some() {
                found += 1;
            } else {
                blocks.set(Some(vec![0; SIZE].into())).unwrap();
            }
            assert!(table.known.iter().map(Known::bytes).sum::<usize>() <= MOST_SMALL_BYTES + SMALL);
        }
        let fit = MOST_SMALL_BYTES / SMALL;
        assert!(found >= 4 * (fit - 1), "{found} of {}, {fit} fit", 4 * SKINS);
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
        assert!(table.known.len() <= MOST_SMALL_BYTES / OVERHEAD, "{}", table.known.len());
    }
}
