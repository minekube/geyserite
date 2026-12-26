//! What waits to be sent to a Bedrock client
//!
//! Small packets are put one behind the other as they are in a batch, with their lengths in front. A player gets
//! hundreds of them a second, so none has an allocation of its own or wakes up the task that sends them.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/netty/codec/batch/BedrockBatchEncoder.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-connection/src/main/java/org/cloudburstmc/protocol/bedrock/netty/codec/batch/BedrockBatchEncoder.java

use std::collections::VecDeque;
use std::ops::Range;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use bedrock_protocol_rs::network::size_in_batch;
use bedrock_protocol_rs::types::VarIntWrite;
use bytes::{Bytes, BytesMut};
use flate2::bufread::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use parking_lot::Mutex;
use tokio::sync::{Notify, Semaphore, SemaphorePermit};

use crate::util::byte_store::{self, StoredBytes};

/// How long the first packet of a batch waits for others. Like in Cloudburst's `BedrockPeer`.
const FLUSH_DELAY: Duration = Duration::from_millis(1);

/// How many bytes the packets of a batch have at most, if there is more than one. In Java it is what one message of
/// the transport can have, but then a client that is behind could get megabytes at once.
const MAX_BATCH_SIZE: usize = 128 * 1024;

/// A batch with fewer bytes stays as it is while it waits
const LEAST_STORED: usize = 4 * 1024;

/// A packet with more bytes is not copied to the others, as that would need more time and memory than it saves
const LARGEST_COPIED: usize = 1024;

/// The room for the first small packets of a batch
const SMALL_PACKETS: usize = 1024;

/// How many large packets exist at a time in the whole process. Each only exists until it is
/// compressed, which never waits for a client.
static LARGE_PACKETS: Semaphore = Semaphore::const_new(2);

/// A packet that needed a lot of memory to be written
#[derive(Default)]
pub struct LargePacket {
    pub data: Bytes,
    /// Where the parts are in it that others get as well, like a skin. They are only compressed once.
    pub shared: Vec<Range<usize>>,
}

impl From<Bytes> for LargePacket {
    fn from(data: Bytes) -> Self {
        Self { data, shared: Vec::new() }
    }
}

/// Writes a packet. Nothing if that fails.
pub(super) type WriteLarge = Box<dyn FnOnce() -> Option<LargePacket> + Send>;

/// What waits to be sent to all players, before it is compressed
///
/// A chunk needs several times as much as the client gets of it. When many players need chunks at the same time
/// the processor can't compress them as fast as the servers send them.
struct AllWaiting {
    bytes: AtomicUsize,
    /// The players for whom something waits
    players: AtomicUsize,
}

/// How many bytes that may be. One more packet of each player always fits, so that everybody gets on.
const MAX_BYTES_OF_ALL: usize = 8 * 1024 * 1024;

/// With many players a share would get smaller than a chunk
const LEAST_SHARE: usize = 64 * 1024;

static ALL: AllWaiting = AllWaiting { bytes: AtomicUsize::new(0), players: AtomicUsize::new(0) };

impl AllWaiting {
    /// How many bytes may wait for one player, or nothing as long as there is room
    fn share(&self) -> Option<usize> {
        let is_full = self.bytes.load(Ordering::Relaxed) > MAX_BYTES_OF_ALL;
        is_full.then(|| (MAX_BYTES_OF_ALL / self.players.load(Ordering::Relaxed).max(1)).max(LEAST_SHARE))
    }
}

enum Waiting {
    /// They may be in the same batch
    Packets(Framed),
    /// A packet that must not share its batch
    Alone(Framed),
    /// A packet that needs a lot of memory, so it isn't written yet
    Large(WriteLarge),
    /// Any of the first two that has to wait for longer
    Stored(Stored),
    Close,
}

/// A batch that waits compressed, and in a file if the memory is short
struct Stored {
    data: StoredBytes,
    compressed: usize,
    size: usize,
    packets: usize,
}

impl Stored {
    fn new(batch: Framed) -> Self {
        let (size, packets) = (batch.size, batch.packets);
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::fast());
        for part in batch.into_parts() {
            // A Vec takes everything
            let _ = encoder.write_all(&part);
        }
        let data = encoder.finish().unwrap_or_default();
        Self { data: StoredBytes::new(&data), compressed: data.len(), size, packets }
    }

    /// `None` if a broken disk has lost it
    fn read(&self) -> Option<Bytes> {
        let mut data = Vec::with_capacity(self.size);
        DeflateDecoder::new(&*self.data.read()?).read_to_end(&mut data).ok()?;
        (data.len() == self.size).then(|| data.into())
    }
}

/// Packets with their lengths, as they are in a batch
#[derive(Default)]
struct Framed {
    /// These come first
    done: Vec<Bytes>,
    small: BytesMut,
    /// With the lengths
    size: usize,
    /// How many packets there are, and how many bytes they have without their lengths
    packets: usize,
    bytes: usize,
}

impl Framed {
    fn push(&mut self, packet: Packet) {
        let bytes = packet.bytes();
        if self.small.capacity() == 0 {
            self.small.reserve(SMALL_PACKETS);
        }
        self.small.write_unsigned_var_int(bytes.len() as u32);
        self.size += size_in_batch(bytes);
        self.packets += 1;
        self.bytes += bytes.len();
        match packet {
            Packet::Owned(packet) if packet.len() > LARGEST_COPIED => {
                self.done.extend([self.small.split().freeze(), packet]);
            }
            packet => self.small.extend_from_slice(packet.bytes()),
        }
    }

    /// A batch with only this packet
    fn large(packet: LargePacket) -> Self {
        let mut framed = Self::from(Packet::Owned(packet.data.clone()));
        if framed.done.pop_if(|part| part.len() == packet.data.len()).is_none() {
            return framed;
        }
        let mut start = 0;
        for shared in packet.shared {
            framed.done.extend([packet.data.slice(start..shared.start), packet.data.slice(shared.clone())]);
            start = shared.end;
        }
        framed.done.push(packet.data.slice(start..));
        framed
    }

    fn into_parts(mut self) -> Vec<Bytes> {
        if !self.small.is_empty() {
            self.done.push(self.small.freeze());
        }
        self.done
    }
}

impl From<Packet<'_>> for Framed {
    fn from(packet: Packet) -> Self {
        let mut framed = Self::default();
        framed.push(packet);
        framed
    }
}

/// A packet that is queued, with its id
pub(super) enum Packet<'a> {
    Owned(Bytes),
    /// Somebody else needs the memory again
    Borrowed(&'a [u8]),
}

impl Packet<'_> {
    fn bytes(&self) -> &[u8] {
        match self {
            Self::Owned(packet) => packet,
            Self::Borrowed(packet) => packet,
        }
    }
}

/// Packets that go out together
#[derive(Default)]
pub(super) struct Batch {
    /// What is in it, with the lengths of the packets. The parts can begin and end anywhere.
    pub parts: Vec<Bytes>,
    /// How many were taken out of the queue, and how many bytes they counted there
    pub taken: usize,
    pub taken_bytes: usize,
    /// Whether nothing comes after it
    pub is_last: bool,
    /// Whether what should be in it can't be read anymore. It must not be skipped.
    pub is_lost: bool,
    /// Held as long as there is a large packet
    #[allow(dead_code, reason = "nobody has to look at it")]
    pub large: Option<SemaphorePermit<'static>>,
}

impl From<Framed> for Batch {
    fn from(packets: Framed) -> Self {
        let (taken, taken_bytes) = (packets.packets, packets.bytes);
        Self { parts: packets.into_parts(), taken, taken_bytes, ..Self::default() }
    }
}

/// Packets are queued for a task that sends them, so sending never waits and keeps their order.
pub(super) struct Outbox {
    waiting: Mutex<VecDeque<Waiting>>,
    /// There is something again
    arrived: Notify,
    /// How many bytes the packets of a batch may have with their lengths, if there is more than one
    max_batch_size: usize,
    packets: AtomicUsize,
    bytes: AtomicUsize,
    /// The part of the bytes that is stored
    stored: AtomicUsize,
    /// The part that isn't compressed, as `all` knows it
    uncompressed: AtomicUsize,
    all: &'static AllWaiting,
}

impl Outbox {
    pub fn new(max_batch_size: usize) -> Self {
        Self::among(max_batch_size, &ALL)
    }

    fn among(max_batch_size: usize, all: &'static AllWaiting) -> Self {
        Self {
            uncompressed: AtomicUsize::new(0),
            all,
            waiting: Mutex::default(),
            arrived: Notify::new(),
            max_batch_size: max_batch_size.min(MAX_BATCH_SIZE),
            packets: AtomicUsize::new(0),
            bytes: AtomicUsize::new(0),
            stored: AtomicUsize::new(0),
        }
    }

    /// How many packets wait to be sent, with those that are sent right now
    pub fn packets(&self) -> usize {
        self.packets.load(Ordering::Relaxed)
    }

    /// How many bytes they have, without the large packets that aren't written yet
    pub fn bytes(&self) -> usize {
        self.bytes.load(Ordering::Relaxed)
    }

    /// Whether more than some small packets waits to be compressed
    pub fn has_uncompressed(&self) -> bool {
        self.uncompressed.load(Ordering::Relaxed) > LARGEST_COPIED
    }

    /// Whether as much waits for all players as may
    pub fn is_full(&self) -> bool {
        self.all.share().is_some()
    }

    /// Whether so much waits for all players that nothing more may come for this one, as they have more than
    /// their share, which is at least so many bytes
    pub fn has_more_than_share(&self, least: usize) -> bool {
        self.all.share().is_some_and(|share| self.uncompressed.load(Ordering::Relaxed) > share.max(least))
    }

    /// To be called after something has changed
    fn tell_all(&self) {
        let now = self.bytes().saturating_sub(self.stored.load(Ordering::Relaxed));
        let before = self.uncompressed.swap(now, Ordering::Relaxed);
        // Wraps around if it is less now
        self.all.bytes.fetch_add(now.wrapping_sub(before), Ordering::Relaxed);
        match (before, now) {
            (0, 1..) => _ = self.all.players.fetch_add(1, Ordering::Relaxed),
            (1.., 0) => _ = self.all.players.fetch_sub(1, Ordering::Relaxed),
            _ => {}
        }
    }

    /// Those of them that need memory, so without what is in the file or gets there soon
    pub fn bytes_in_memory(&self) -> usize {
        let stored = self.stored.load(Ordering::Relaxed);
        // Whether the file works is only asked if it matters
        let in_file = if stored > 0 && byte_store::frees_memory() { stored } else { 0 };
        self.bytes().saturating_sub(in_file)
    }

    /// Compresses and stores what waits, as the client can't get it yet. Only for the task that sends the batches.
    pub fn store_waiting(&self) {
        let mut index = 0;
        loop {
            let batch = {
                let mut waiting = self.waiting.lock();
                let last = waiting.len().saturating_sub(1);
                // The last one can still get more packets
                let found = waiting.range_mut(index.min(last)..last).position(|batch| match batch {
                    Waiting::Packets(batch) | Waiting::Alone(batch) => batch.size >= LEAST_STORED,
                    _ => false,
                });
                let Some(found) = found else { return };
                index += found;
                match &mut waiting[index] {
                    Waiting::Packets(batch) | Waiting::Alone(batch) => std::mem::take(batch),
                    _ => return,
                }
            };
            // Without the lock, as the session sends more meanwhile. That only comes behind it.
            let bytes = batch.bytes;
            let stored = Stored::new(batch);
            self.stored.fetch_add(stored.compressed, Ordering::Relaxed);
            self.bytes.fetch_add(stored.compressed, Ordering::Relaxed);
            self.bytes.fetch_sub(bytes, Ordering::Relaxed);
            self.waiting.lock()[index] = Waiting::Stored(stored);
            self.tell_all();
            index += 1;
        }
    }

    /// Drops everything, as nobody gets it anymore
    pub fn clear(&self) {
        let waiting = std::mem::take(&mut *self.waiting.lock());
        drop(waiting);
        for count in [&self.packets, &self.bytes, &self.stored] {
            count.store(0, Ordering::Relaxed);
        }
        self.tell_all();
    }

    /// Queues a packet that shares its batch with others. It starts a new one if it doesn't fit anymore.
    pub fn push(&self, packet: Packet) {
        self.count(packet.bytes().len());
        let mut waiting = self.waiting.lock();
        if let Some(Waiting::Packets(packets)) = waiting.back_mut() {
            if packets.size + size_in_batch(packet.bytes()) <= self.max_batch_size {
                return packets.push(packet);
            }
        }
        waiting.push_back(Waiting::Packets(packet.into()));
        self.tell(waiting.len());
    }

    /// Queues a packet that the client gets in a batch of its own
    pub fn push_alone(&self, packet: Bytes) {
        self.count(packet.len());
        self.push_other(Waiting::Alone(Packet::Owned(packet).into()));
    }

    pub fn push_large(&self, write: WriteLarge) {
        self.count(0);
        self.push_other(Waiting::Large(write));
    }

    /// Nothing is sent after what waits now
    pub fn close(&self) {
        self.push_other(Waiting::Close);
    }

    fn push_other(&self, other: Waiting) {
        let mut waiting = self.waiting.lock();
        waiting.push_back(other);
        self.tell(waiting.len());
    }

    fn count(&self, bytes: usize) {
        self.packets.fetch_add(1, Ordering::Relaxed);
        self.bytes.fetch_add(bytes, Ordering::Relaxed);
        self.tell_all();
    }

    /// The task only waits if there was nothing
    fn tell(&self, waiting: usize) {
        if waiting == 1 {
            self.arrived.notify_one();
        }
    }

    /// To be called once a batch is on its way
    pub fn sent(&self, batch: &Batch) {
        self.packets.fetch_sub(batch.taken, Ordering::Relaxed);
        self.bytes.fetch_sub(batch.taken_bytes, Ordering::Relaxed);
        self.tell_all();
    }

    /// Whether the next batch has to wait for more
    fn has_only_packets(&self) -> bool {
        matches!(self.waiting.lock().front(), Some(Waiting::Packets(_)))
    }

    /// Takes the next packets that go out as one batch, which is everything that is there after a moment.
    /// `in_a_row` tells if there was more behind the last batch, as that already waited together with it.
    ///
    /// A large packet has a batch of its own, so that nothing has to wait for it.
    pub async fn next_batch(&self, in_a_row: &mut bool) -> Batch {
        while self.waiting.lock().is_empty() {
            *in_a_row = false;
            self.arrived.notified().await;
        }
        if !*in_a_row && self.has_only_packets() {
            tokio::time::sleep(FLUSH_DELAY).await;
        }
        let next = {
            let mut waiting = self.waiting.lock();
            let next = waiting.pop_front();
            *in_a_row = !waiting.is_empty();
            if waiting.is_empty() && waiting.capacity() > 32 {
                // It would keep room for the most that ever waited
                *waiting = VecDeque::new();
            }
            next
        };
        match next {
            Some(Waiting::Packets(packets) | Waiting::Alone(packets)) => packets.into(),
            Some(Waiting::Large(write)) => {
                let large = LARGE_PACKETS.acquire().await.ok();
                let packet = write().map(Framed::large);
                let parts = packet.map(Framed::into_parts).unwrap_or_default();
                Batch { parts, taken: 1, large, ..Batch::default() }
            }
            Some(Waiting::Stored(stored)) => {
                self.stored.fetch_sub(stored.compressed, Ordering::Relaxed);
                let batch = stored.read();
                Batch {
                    is_lost: batch.is_none(),
                    parts: batch.into_iter().collect(),
                    taken: stored.packets,
                    taken_bytes: stored.compressed,
                    ..Batch::default()
                }
            }
            Some(Waiting::Close) | None => Batch { is_last: true, ..Batch::default() },
        }
    }
}

/// What was never sent doesn't wait anymore
impl Drop for Outbox {
    fn drop(&mut self) {
        self.clear();
    }
}

/// Bytes that no compression helps with
#[cfg(test)]
pub(crate) fn noise(seed: u64, size: usize) -> Bytes {
    use rand::{Rng, SeedableRng};
    let mut noise = vec![0; size];
    rand::rngs::StdRng::seed_from_u64(seed).fill(&mut noise[..]);
    noise.into()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use bedrock_protocol_rs::network::PacketCodec;

    use super::*;
    use crate::test_allocator::is_alone;

    fn packet(bytes: &'static [u8]) -> Packet<'static> {
        Packet::Borrowed(bytes)
    }

    /// The packets of a batch as the client reads them
    fn read(batch: &Batch) -> Vec<Bytes> {
        PacketCodec::uncompressed().decode_batch(batch.parts.concat().into()).unwrap()
    }

    /// The packets of every batch until the queue is closed
    async fn batches(outbox: &Outbox) -> Vec<Vec<Bytes>> {
        let mut batches = Vec::new();
        let mut in_a_row = false;
        loop {
            let batch = outbox.next_batch(&mut in_a_row).await;
            if batch.is_last {
                return batches;
            }
            outbox.sent(&batch);
            batches.push(read(&batch));
        }
    }

    #[tokio::test]
    async fn some_packets_get_a_batch_of_their_own() {
        let outbox = Outbox::new(1000);
        outbox.push(packet(b"1"));
        outbox.push(packet(b"2"));
        outbox.push_alone(Bytes::from_static(b"3"));
        outbox.push_alone(Bytes::from_static(b"4"));
        outbox.push(packet(b"5"));
        outbox.close();
        outbox.push(packet(b"too late"));
        assert_eq!(batches(&outbox).await, [vec!["1", "2"], vec!["3"], vec!["4"], vec!["5"]]);
        assert_eq!((outbox.packets(), outbox.bytes()), (1, 8));
    }

    #[tokio::test]
    async fn only_who_has_more_than_their_share_waits() {
        static ALL: AllWaiting = AllWaiting { bytes: AtomicUsize::new(0), players: AtomicUsize::new(0) };
        const PACKET: usize = 100 * 1024;
        const FULL: usize = MAX_BYTES_OF_ALL / PACKET;
        let push = |outbox: &Outbox, packets| (0..packets).for_each(|_| outbox.push(Packet::Owned(vec![0; PACKET].into())));
        let outboxes: Vec<_> = (0..4).map(|_| Outbox::among(usize::MAX, &ALL)).collect();
        let too_much = || outboxes.iter().map(|outbox| outbox.has_more_than_share(0)).collect::<Vec<_>>();

        // One alone may have everything
        push(&outboxes[0], FULL);
        assert_eq!(too_much(), [false; 4]);
        push(&outboxes[1], 1);
        push(&outboxes[2], FULL / 2);
        // The share is a third, and the last one has nothing yet
        assert_eq!(too_much(), [true, false, true, false]);
        assert!(outboxes[3].is_full());

        let mut in_a_row = false;
        let batch = outboxes[1].next_batch(&mut in_a_row).await;
        // It still needs its memory
        assert_eq!(ALL.players.load(Ordering::Relaxed), 3);
        outboxes[1].sent(&batch);
        assert_eq!(ALL.players.load(Ordering::Relaxed), 2);
        // What is compressed doesn't count, only the last batch still waits for more
        outboxes[0].store_waiting();
        assert_eq!(too_much(), [false; 4]);
        drop(outboxes);
        assert_eq!((ALL.players.load(Ordering::Relaxed), ALL.bytes.load(Ordering::Relaxed)), (0, 0));
    }

    /// Or the limit would soon always be exceeded
    #[tokio::test]
    async fn nothing_counts_for_a_player_who_left() {
        static ALL: AllWaiting = AllWaiting { bytes: AtomicUsize::new(0), players: AtomicUsize::new(0) };
        let all = || (ALL.bytes.load(Ordering::Relaxed), ALL.players.load(Ordering::Relaxed));
        let outbox = Outbox::among(usize::MAX, &ALL);
        let push = |packets| (0..packets).for_each(|_| outbox.push(Packet::Owned(vec![7; 100_000].into())));
        push(95);
        assert_eq!(all(), (9_500_000, 1));
        assert!(outbox.has_more_than_share(0));
        assert!(!outbox.has_more_than_share(9_500_000));
        // What is compressed is no work anymore. The last ones may still get more into their batch.
        outbox.store_waiting();
        assert!(outbox.stored.load(Ordering::Relaxed) > 0);
        assert!(all().0 <= MAX_BATCH_SIZE && all().1 == 1, "{:?}", all());
        push(20);
        outbox.clear();
        assert_eq!(all(), (0, 0));
        // It can still be asked, and somebody may send something late
        assert!(!outbox.has_more_than_share(0));
        push(1);
        drop(outbox);
        assert_eq!(all(), (0, 0));
    }

    #[tokio::test]
    async fn what_was_stored_comes_back_in_order() {
        let outbox = Outbox::new(1_000_000);
        // Of all sizes, also larger than a batch
        let packet = |index: usize| Bytes::from(vec![index as u8; [1, 200, 9000, 150_000][index % 4]]);
        let mut in_a_row = false;
        let (mut sent, mut received, mut stored) = (0, 0, 0);
        while received < 3000 {
            for _ in 0..[7, 90, 1][received % 3].min(3000 - sent) {
                if sent % 100 == 0 {
                    outbox.push_alone(packet(sent));
                } else {
                    outbox.push(Packet::Owned(packet(sent)));
                }
                sent += 1;
            }
            outbox.store_waiting();
            stored += outbox.stored.load(Ordering::Relaxed);
            for _ in 0..3 {
                if outbox.packets() == 0 {
                    break;
                }
                let batch = outbox.next_batch(&mut in_a_row).await;
                for next in read(&batch) {
                    assert!(next == packet(received), "{received}");
                    received += 1;
                }
                outbox.sent(&batch);
            }
        }
        assert!(stored > 0);
        assert_eq!((outbox.packets(), outbox.bytes(), outbox.stored.load(Ordering::Relaxed)), (0, 0, 0));
    }

    #[tokio::test]
    async fn only_much_is_stored_and_the_end_comes_last() {
        if !is_alone("network::outbox::tests::only_much_is_stored_and_the_end_comes_last") {
            return;
        }
        let outbox = Outbox::new(1_000_000);
        (0..10).for_each(|_| outbox.push(Packet::Owned(vec![5; 5000].into())));
        outbox.store_waiting();
        assert_eq!((outbox.bytes(), outbox.stored.load(Ordering::Relaxed)), (50_000, 0));
        (0..1000).for_each(|_| outbox.push(Packet::Owned(vec![5; 5000].into())));
        outbox.push_large(Box::new(|| None));
        outbox.close();
        outbox.store_waiting();
        assert!(outbox.bytes() < 200_000 && outbox.waiting.lock().len() < 60, "{}", outbox.bytes());
        // There is no file here, unlike in other tests
        assert_eq!(outbox.bytes_in_memory(), outbox.bytes());
        assert_eq!(batches(&outbox).await.concat(), vec![vec![5; 5000]; 1010]);
        assert_eq!(outbox.bytes(), 0);
    }

    #[tokio::test]
    async fn large_packets_are_written_in_their_turn() {
        let outbox = Outbox::new(1000);
        let written = Arc::new(AtomicUsize::new(0));
        let large = |data: Option<&'static [u8]>| {
            let written = written.clone();
            outbox.push_large(Box::new(move || {
                written.fetch_add(1, Ordering::Relaxed);
                data.map(|data| Bytes::from_static(data).into())
            }));
        };
        outbox.push(packet(b"1"));
        large(Some(b"2"));
        outbox.push(packet(b"3"));
        large(Some(b"4"));
        // Could not be written
        large(None);
        outbox.push_alone(Bytes::from_static(b"5"));
        outbox.close();
        assert_eq!((outbox.packets(), outbox.bytes()), (6, 3));

        let mut in_a_row = false;
        let first = outbox.next_batch(&mut in_a_row).await;
        assert_eq!(read(&first), ["1"]);
        assert_eq!(written.load(Ordering::Relaxed), 0);
        let second = outbox.next_batch(&mut in_a_row).await;
        assert_eq!(read(&second), ["2"]);
        assert_eq!((second.taken, second.taken_bytes), (1, 0));
        assert!(second.large.is_some());
        assert_eq!(written.load(Ordering::Relaxed), 1);
        drop(second);
        assert_eq!(batches(&outbox).await, [vec!["3"], vec!["4"], vec![], vec!["5"]]);
        assert_eq!(written.load(Ordering::Relaxed), 3);
    }

    #[tokio::test]
    async fn a_batch_has_only_so_many_bytes_but_any_packet_goes_out() {
        let outbox = Outbox::new(300);
        // With their lengths, 1 + 99 + 2 + 198 are exactly 300 bytes
        for size in [99, 198, 1, 5000, 1] {
            outbox.push(Packet::Owned(vec![0; size].into()));
        }
        outbox.close();
        let batches = batches(&outbox).await;
        let sizes: Vec<Vec<_>> = batches.iter().map(|batch| batch.iter().map(Bytes::len).collect()).collect();
        assert_eq!(sizes, [vec![99, 198], vec![1], vec![5000], vec![1]]);
    }

    #[tokio::test(start_paused = true)]
    async fn packets_sent_shortly_after_each_other_share_a_batch() {
        let outbox = Outbox::new(1000);
        let mut in_a_row = false;
        let (batch, ()) = tokio::join!(outbox.next_batch(&mut in_a_row), async {
            outbox.push(packet(b"1"));
            tokio::task::yield_now().await;
            outbox.push(packet(b"2"));
        });
        assert_eq!(read(&batch), ["1", "2"]);
    }

    /// The client gets the same bytes as if every packet was put into the batch on its own
    #[test]
    fn the_batch_is_the_one_of_single_packets() {
        let sizes = [1, 127, 128, LARGEST_COPIED - 1, LARGEST_COPIED, LARGEST_COPIED + 1, 20_000, 3, 70_000, 40_000, 2];
        let packet = |(number, size)| (0..size).map(|at| (at * at / 7) as u8 ^ number).collect::<Bytes>();
        let packets: Vec<Bytes> = (0..).zip(sizes).map(packet).collect();
        for borrowed in [false, true] {
            let mut framed = Framed::default();
            for packet in &packets {
                framed.push(if borrowed { Packet::Borrowed(packet) } else { Packet::Owned(packet.clone()) });
            }
            assert_eq!((framed.packets, framed.bytes), (packets.len(), packets.iter().map(Bytes::len).sum()));
            let size = framed.size;
            let parts = framed.into_parts();
            assert_eq!(parts.iter().map(Bytes::len).sum::<usize>(), size);

            let mut codec = PacketCodec::uncompressed();
            assert_eq!(codec.encode_framed(&parts).unwrap(), codec.encode_batch(&packets).unwrap());
            for level in [1, 6] {
                codec.enable_compression(bedrock_protocol_rs::network::CompressionAlgorithm::Zlib, 256, level);
                assert_eq!(codec.decode_batch(codec.encode_framed(&parts).unwrap()).unwrap(), packets);
            }
        }
    }
}
