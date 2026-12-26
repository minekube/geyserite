//! What waits to be sent to a Bedrock client
//!
//! Small packets are put one behind the other as they are in a batch, with their lengths in front. A player gets
//! hundreds of them a second, so none has an allocation of its own or wakes up the task that sends them.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/netty/codec/batch/BedrockBatchEncoder.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-connection/src/main/java/org/cloudburstmc/protocol/bedrock/netty/codec/batch/BedrockBatchEncoder.java

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::network::size_in_batch;
use bedrock_protocol_rs::types::VarIntWrite;
use bytes::{Bytes, BytesMut};
use flate2::bufread::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use parking_lot::Mutex;
use tokio::sync::{Notify, Semaphore, SemaphorePermit};

use crate::session::waiting_budget::{Place, Share};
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

/// Writes a packet. Nothing if that fails.
pub(super) type WriteLarge = Box<dyn FnOnce() -> Option<Bytes> + Send>;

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
    /// What isn't stored, but only waits for the client: a batch that can still get more, and what is hardly anything
    waits_for_client: AtomicUsize,
    /// Knows the rest of them, which isn't compressed yet
    share: Arc<Share>,
    /// In microseconds
    lowest_ping: AtomicU64,
}

impl Outbox {
    pub fn new(max_batch_size: usize, share: Arc<Share>) -> Self {
        Self {
            share,
            lowest_ping: AtomicU64::new(u64::MAX),
            waiting: Mutex::default(),
            arrived: Notify::new(),
            max_batch_size: max_batch_size.min(MAX_BATCH_SIZE),
            packets: AtomicUsize::new(0),
            bytes: AtomicUsize::new(0),
            stored: AtomicUsize::new(0),
            waits_for_client: AtomicUsize::new(0),
        }
    }

    /// How long the way to the client and back is without anything that waits, which is the lowest `ping` there was. The
    /// ones of now would not do: a ping waits behind everything that is on its way, so the more that is, the more could
    /// be. That is also why it isn't the lowest of a while, as a client can be behind for longer.
    pub fn round_trip(&self, ping: Duration) -> Duration {
        let now = u64::try_from(ping.as_micros()).unwrap_or(u64::MAX);
        // Nothing is known before the first one
        let lowest = if now == 0 { self.lowest_ping.load(Ordering::Relaxed) } else { self.lowest_ping.fetch_min(now, Ordering::Relaxed).min(now) };
        if lowest == u64::MAX { ping } else { Duration::from_micros(lowest) }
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
        self.share.bytes(Place::Uncompressed) > LARGEST_COPIED
    }

    /// The part of this player of what may wait for all players
    pub fn share(&self) -> &Share {
        &self.share
    }

    /// To be called after something has changed
    fn tell_all(&self) {
        let not_stored = self.bytes().saturating_sub(self.stored.load(Ordering::Relaxed));
        let uncompressed = not_stored.saturating_sub(self.waits_for_client.load(Ordering::Relaxed));
        self.share.set(Place::Uncompressed, uncompressed);
        self.share.set(Place::Stored, self.bytes_in_memory().saturating_sub(uncompressed));
    }

    /// Those of them that need memory, so without what is in the file or gets there soon
    pub fn bytes_in_memory(&self) -> usize {
        let stored = self.stored.load(Ordering::Relaxed);
        // Whether the file works is only asked if it matters
        let in_file = if stored > 0 && byte_store::frees_memory() { stored } else { 0 };
        self.bytes().saturating_sub(in_file)
    }

    /// The client gets more now, so the processor has to do something with what waited for that
    pub fn client_has_room(&self) {
        if self.waits_for_client.swap(0, Ordering::Relaxed) > 0 {
            self.tell_all();
        }
    }

    /// Compresses and stores what waits, as the client can't get it yet. Only for the task that sends the batches.
    pub async fn store_waiting(&self) {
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
                let Some(found) = found else { break };
                index += found;
                match &mut waiting[index] {
                    Waiting::Packets(batch) | Waiting::Alone(batch) => std::mem::take(batch),
                    _ => break,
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
            // There can be megabytes, and the transport has to answer meanwhile
            tokio::task::yield_now().await;
        }
        // Nobody else should have to wait for the rest of it
        let not_stored = self.bytes().saturating_sub(self.stored.load(Ordering::Relaxed));
        self.waits_for_client.store(not_stored, Ordering::Relaxed);
        self.tell_all();
    }

    /// Drops everything, as nobody gets it anymore
    pub fn clear(&self) {
        let waiting = std::mem::take(&mut *self.waiting.lock());
        drop(waiting);
        for count in [&self.packets, &self.bytes, &self.stored, &self.waits_for_client] {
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
                let packet = write().map(|packet| Framed::from(Packet::Owned(packet)));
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

/// Of a budget that nobody else has
#[cfg(test)]
pub(crate) fn share_for_test() -> Arc<Share> {
    use crate::session::waiting_budget::Budget;
    let budget: &Budget = Box::leak(Box::new(Budget::new(None)));
    Arc::new(budget.share())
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
    use bedrock_protocol_rs::network::PacketCodec;

    use crate::session::waiting_budget::Budget;
    use super::*;

    fn outbox(max_batch_size: usize) -> Outbox {
        Outbox::new(max_batch_size, share_for_test())
    }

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
        let outbox = outbox(1000);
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
    async fn the_budget_knows_what_waits() {
        const PACKET: usize = 100_000;
        let budget: &Budget = Box::leak(Box::new(Budget::new(Some(64 << 20))));
        let outbox = Outbox::new(usize::MAX, Arc::new(budget.share()));
        let push = |packets| (0..packets).for_each(|_| outbox.push(Packet::Owned(vec![7; PACKET].into())));
        let uncompressed = || (outbox.share().bytes(Place::Uncompressed), budget.for_processor());
        push(95);
        assert_eq!(uncompressed(), (95 * PACKET, 95 * PACKET));
        assert!(outbox.has_uncompressed() && outbox.share().is_full());

        let batch = outbox.next_batch(&mut false).await;
        // It still needs its memory
        assert_eq!(uncompressed().0, 95 * PACKET);
        outbox.sent(&batch);
        assert_eq!(uncompressed().0, 94 * PACKET);

        // What is compressed is no work anymore. The last ones may still get more into their batch.
        outbox.store_waiting().await;
        assert_eq!(uncompressed(), (0, 0));
        assert_eq!(outbox.share().bytes(Place::Stored), outbox.bytes_in_memory());
        push(2);
        assert_eq!(uncompressed(), (2 * PACKET, 2 * PACKET));
        outbox.client_has_room();
        assert_eq!(uncompressed(), (3 * PACKET, 3 * PACKET));
        assert!(!outbox.share().is_full());

        push(20);
        outbox.clear();
        assert_eq!((uncompressed(), outbox.share().bytes(Place::Stored)), ((0, 0), 0));
        // Somebody may send something late
        push(1);
        drop(outbox);
        assert_eq!(budget.for_processor(), 0);
    }

    #[tokio::test]
    async fn what_was_stored_comes_back_in_order() {
        let outbox = outbox(1_000_000);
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
            outbox.store_waiting().await;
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
        let outbox = outbox(1_000_000);
        (0..10).for_each(|_| outbox.push(Packet::Owned(vec![5; 5000].into())));
        outbox.store_waiting().await;
        assert_eq!((outbox.bytes(), outbox.stored.load(Ordering::Relaxed)), (50_000, 0));
        (0..1000).for_each(|_| outbox.push(Packet::Owned(vec![5; 5000].into())));
        outbox.push_large(Box::new(|| None));
        outbox.close();
        outbox.store_waiting().await;
        assert!(outbox.bytes() < 200_000 && outbox.waiting.lock().len() < 60, "{}", outbox.bytes());
        // There is no file in tests
        assert_eq!(outbox.bytes_in_memory(), outbox.bytes());
        assert_eq!(batches(&outbox).await.concat(), vec![vec![5; 5000]; 1010]);
        assert_eq!(outbox.bytes(), 0);
    }

    #[tokio::test]
    async fn large_packets_are_written_in_their_turn() {
        let outbox = outbox(1000);
        let written = Arc::new(AtomicUsize::new(0));
        let large = |data: Option<&'static [u8]>| {
            let written = written.clone();
            outbox.push_large(Box::new(move || {
                written.fetch_add(1, Ordering::Relaxed);
                data.map(Bytes::from_static)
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
        let outbox = outbox(300);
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
        let outbox = outbox(1000);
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
