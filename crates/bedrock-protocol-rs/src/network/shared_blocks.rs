//! Large packets that several clients get, like a chunk that all players around it see, are only compressed once
//!
//! The data of deflate consists of blocks. Those of such a packet end with a whole byte and refer to nothing before
//! them, so they can be put into the data of any batch. No client can tell.
//!
//! No Java counterpart: Java compresses a chunk again for everybody.

use std::collections::{HashMap, VecDeque};
use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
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
/// How many of those are for the small ones that were used last. Whoever joins some chunks behind somebody else only
/// finds these.
const MOST_RECENT_BYTES: usize = MOST_SMALL_BYTES / 4 * 3;

/// What a packet takes besides its compressed bytes. Many tiny ones would cost nothing without it.
const OVERHEAD: usize = 160;

/// How long blocks stay that several clients got at different times, like those who join one after the other in a
/// lobby. There everybody needs all the chunks, which are more than fit into [`MOST_BYTES`].
const KEPT_FOR_CROWD: Duration = Duration::from_secs(60);

/// Of how many packets it is known that somebody got them. Only what is asked for again is kept for a crowd, so
/// nothing of a player who walks alone, unless they come back soon.
const ASKED_FOR: usize = 4096;

/// How many bytes there may be for crowds
static ROOM_FOR_CROWDS: AtomicUsize = AtomicUsize::new(0);

/// Allows to keep so many compressed bytes for players who come to the same place at different times. Without this
/// nothing is kept for them.
pub fn set_room_for_crowds(bytes: usize) {
    ROOM_FOR_CROWDS.store(bytes, Ordering::Relaxed);
    forget_old();
}

fn room() -> usize {
    ROOM_FOR_CROWDS.load(Ordering::Relaxed)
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

struct Kept {
    blocks: Arc<[u8]>,
    last_used: Instant,
}

impl Kept {
    fn bytes(&self) -> usize {
        self.blocks.len() + OVERHEAD
    }
}

/// The blocks that go around in a crowd
#[derive(Default)]
struct Repeated {
    /// The start of the hashes, the last ones come last
    asked_for: VecDeque<u64>,
    kept: HashMap<[u8; 32], Kept>,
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

    fn get(&mut self, hash: &[u8; 32], now: Instant) -> Option<Arc<[u8]>> {
        let kept = self.kept.get_mut(hash)?;
        kept.last_used = now;
        Some(kept.blocks.clone())
    }

    fn add(&mut self, hash: [u8; 32], blocks: &[u8], room: usize, now: Instant) {
        if self.kept.contains_key(&hash) {
            return;
        }
        let bytes = blocks.len() + OVERHEAD;
        if self.bytes + bytes > room {
            // The crowd may have moved on
            self.keep_used_within(KEPT, now);
        }
        // If all of it is in use the new ones have to stay out. Everybody then finds the same part, while nobody would
        // find anything if the oldest ones made room, which are the next that somebody needs.
        if self.bytes + bytes <= room {
            self.bytes += bytes;
            self.kept.insert(hash, Kept { blocks: blocks.into(), last_used: now });
        }
    }

    fn keep_used_within(&mut self, time: Duration, now: Instant) {
        self.kept.retain(|_, kept| now.duration_since(kept.last_used) < time);
        self.bytes = self.kept.values().map(Kept::bytes).sum();
        if self.kept.is_empty() {
            self.kept = HashMap::new();
        }
    }

    fn forget_old(&mut self, room: usize, now: Instant) {
        if room == 0 {
            *self = Self::default();
        } else {
            self.keep_used_within(KEPT_FOR_CROWD, now);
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
        // But not the ones that were used just now: whoever joins at the same moment needs them next.
        let mut small = bytes(&self.known, true);
        if small > MOST_SMALL_BYTES {
            let mut recent = 0;
            let mut of_last = self.known.iter().enumerate().rev().filter(|(_, known)| is_small(known));
            let older = of_last.find(|(_, known)| {
                recent += known.bytes();
                recent > MOST_RECENT_BYTES
            });
            let mut first_recent = older.map_or(0, |(index, _)| index + 1);
            while small > MOST_SMALL_BYTES {
                let older = self.known[..first_recent].iter().enumerate().filter(|(_, known)| is_small(known));
                let Some((newest, _)) = older.max_by_key(|(_, known)| known.since) else { break };
                small -= self.known.remove(newest).bytes();
                first_recent -= 1;
            }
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
    let (now, room) = (Instant::now(), room());
    let (kept, blocks, is_repeated) = {
        let mut table = table();
        match table.repeated.get(&hash, now) {
            Some(kept) => (Some(kept), Blocks::default(), false),
            None => (None, table.blocks(hash, now), room > 0 && table.repeated.ask_for(&hash)),
        }
    };
    if let Some(kept) = kept {
        output.extend_from_slice(&kept);
        return Ok(());
    }
    let mut compressed = None;
    let known = blocks.get_or_init(|| {
        let start = output.len();
        let result = compress(output);
        let blocks = result.is_ok().then(|| output[start..].into());
        compressed = Some(result);
        blocks
    });
    if let Some(blocks) = known.as_ref().filter(|blocks| is_repeated && blocks.len() > SMALL) {
        table().repeated.add(hash, blocks, room, now);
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

    /// They join one after the other, and each needs more chunks than are kept for ten seconds
    #[test]
    fn a_crowd_needs_each_chunk_compressed_only_twice() {
        const CHUNKS: u32 = 330;
        let join = |place: u32| {
            let mut compressed = 0;
            for number in 0..CHUNKS {
                let packet = [&(place * CHUNKS + number).to_le_bytes()[..], &[0xC5; 20_000]].concat();
                let mut output = vec![9];
                append(&packet, 6, &mut output, |output| {
                    compressed += 1;
                    output.extend_from_slice(&packet);
                    Ok(())
                })
                .unwrap();
                assert!(output[0] == 9 && output[1..] == packet);
            }
            compressed
        };
        set_room_for_crowds(8 * 1024 * 1024);
        assert_eq!([join(0), join(0), join(0), join(0)], [CHUNKS, CHUNKS, 0, 0]);
        // Without room nothing stays
        set_room_for_crowds(0);
        assert_eq!([join(0), join(0)], [CHUNKS, CHUNKS]);
        assert!(table().repeated.kept.is_empty() && table().repeated.asked_for.is_empty());
    }

    #[test]
    fn what_is_kept_for_crowds_has_a_limit_and_an_end() {
        const BYTES: usize = 20_000;
        const ROOM: usize = 50 * (BYTES + OVERHEAD);
        let start = Instant::now();
        let mut repeated = Repeated::default();
        let known = |repeated: &Repeated| {
            (0..=255).filter(|number| repeated.kept.contains_key(&[*number; 32])).collect::<Vec<u8>>()
        };
        for number in 0..100u8 {
            assert!(!repeated.ask_for(&[number; 32]));
            assert!(repeated.ask_for(&[number; 32]));
            repeated.add([number; 32], &[0; BYTES], ROOM, start);
        }
        // If there isn't room for all, everybody finds the same ones instead of nothing
        assert_eq!((known(&repeated), repeated.bytes), ((0..50).collect(), ROOM));

        // The crowd moves on. A few stay behind and still need theirs.
        let later = start + KEPT;
        (0..5).for_each(|number| assert!(repeated.get(&[number; 32], later).is_some()));
        for number in 150..200u8 {
            repeated.add([number; 32], &[0; BYTES], ROOM, later);
        }
        assert_eq!((known(&repeated), repeated.bytes), ((0..5).chain(150..195).collect(), ROOM));

        repeated.forget_old(ROOM, later + KEPT_FOR_CROWD.saturating_sub(Duration::from_secs(1)));
        assert_eq!(repeated.kept.len(), 50);
        repeated.forget_old(ROOM, later + KEPT_FOR_CROWD);
        assert_eq!((repeated.kept.capacity(), repeated.bytes), (0, 0));

        for number in 0..5000u32 {
            let mut hash = [0xFF; 32];
            hash[..4].copy_from_slice(&number.to_le_bytes());
            assert!(!repeated.ask_for(&hash));
        }
        assert_eq!(repeated.asked_for.len(), ASKED_FOR);
        repeated.forget_old(0, later);
        assert_eq!(repeated.asked_for.capacity(), 0);
    }

    #[test]
    fn one_compresses_and_the_others_take_it() {
        let packet = vec![0x5A; 9000];
        let compressed = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    let mut output = vec![1];
                    let result = append(&packet, 77, &mut output, |blocks| {
                        compressed.fetch_add(1, Ordering::Relaxed);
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
        })
        .unwrap();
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

    /// Many chunks are small as well, and all of them together don't fit
    #[test]
    fn who_joins_together_finds_all_small_ones() {
        const CHUNKS: usize = 330;
        const SIZE: usize = 8000;
        // How many players, and how many chunks each is behind the one before
        for (players, behind) in [(10, 0), (50, 0), (5, 4), (5, 16), (2, 40)] {
            let start = Instant::now();
            let mut table = Table::default();
            let mut compressed = 0;
            for step in 0..CHUNKS + players * behind {
                let now = start + Duration::from_millis(step as u64);
                let chunks = (0..players).filter_map(|player| step.checked_sub(player * behind));
                for chunk in chunks.filter(|chunk| *chunk < CHUNKS) {
                    let mut hash = [0; 32];
                    hash[..8].copy_from_slice(&chunk.to_le_bytes());
                    let blocks = table.blocks(hash, now);
                    if blocks.get().is_none() {
                        compressed += 1;
                        blocks.set(Some(vec![0; SIZE].into())).unwrap();
                    }
                    assert!(table.known.iter().map(Known::bytes).sum::<usize>() <= MOST_SMALL_BYTES + SMALL);
                }
            }
            assert_eq!(compressed, CHUNKS, "{players} players, {behind} chunks behind each other");
        }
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
        // The ones that were used last have their own part, and come around too late to be found
        let fit = (MOST_SMALL_BYTES - MOST_RECENT_BYTES) / SMALL;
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
