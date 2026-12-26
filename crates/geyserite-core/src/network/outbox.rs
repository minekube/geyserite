//! What waits to be sent to a Bedrock client
//!
//! Small packets are put one behind the other as they are in a batch, with their lengths in front. A player gets
//! hundreds of them a second, so none has an allocation of its own or wakes up the task that sends them.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/netty/codec/batch/BedrockBatchEncoder.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-connection/src/main/java/org/cloudburstmc/protocol/bedrock/netty/codec/batch/BedrockBatchEncoder.java

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use bedrock_protocol_rs::network::size_in_batch;
use bedrock_protocol_rs::types::VarIntWrite;
use bytes::{Bytes, BytesMut};
use parking_lot::Mutex;
use tokio::sync::{Notify, Semaphore, SemaphorePermit};

/// How long the first packet of a batch waits for others. Like in Cloudburst's `BedrockPeer`.
const FLUSH_DELAY: Duration = Duration::from_millis(1);

/// A packet with more bytes is not copied to the others, as that would need more time and memory than it saves
const LARGEST_COPIED: usize = 1024;

/// The room for the first small packets of a batch
const SMALL_PACKETS: usize = 1024;

/// How many large packets exist at a time in the whole process. Each only exists until it is
/// compressed, which never waits for a client.
static LARGE_PACKETS: Semaphore = Semaphore::const_new(2);

/// Writes a packet. Nothing if that fails.
pub(super) type WriteLarge = Box<dyn FnOnce() -> Option<Bytes> + Send>;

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

static ALL: AllWaiting = AllWaiting { bytes: AtomicUsize::new(0), players: AtomicUsize::new(0) };

impl AllWaiting {
    /// How many bytes may wait for one player, or nothing as long as there is room
    fn share(&self) -> Option<usize> {
        let is_full = self.bytes.load(Ordering::Relaxed) > MAX_BYTES_OF_ALL;
        is_full.then(|| MAX_BYTES_OF_ALL / self.players.load(Ordering::Relaxed).max(1))
    }
}

enum Waiting {
    /// They may be in the same batch
    Packets(Framed),
    /// A packet that must not share its batch
    Alone(Framed),
    /// A packet that needs a lot of memory, so it isn't written yet
    Large(WriteLarge),
    Close,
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
    all: &'static AllWaiting,
}

impl Outbox {
    pub fn new(max_batch_size: usize) -> Self {
        Self::among(max_batch_size, &ALL)
    }

    fn among(max_batch_size: usize, all: &'static AllWaiting) -> Self {
        Self {
            all,
            waiting: Mutex::default(),
            arrived: Notify::new(),
            max_batch_size,
            packets: AtomicUsize::new(0),
            bytes: AtomicUsize::new(0),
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

    /// Whether so much waits for all players that nothing more may come for this one, as they have more than
    /// their share. That gets less without the client: everything here only waits for the processor.
    pub fn has_too_much(&self) -> bool {
        self.all.share().is_some_and(|share| self.bytes() > share)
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
        if bytes > 0 {
            self.all.bytes.fetch_add(bytes, Ordering::Relaxed);
            if self.bytes.fetch_add(bytes, Ordering::Relaxed) == 0 {
                self.all.players.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    fn uncount(&self, bytes: usize) {
        if bytes > 0 {
            self.all.bytes.fetch_sub(bytes, Ordering::Relaxed);
            if self.bytes.fetch_sub(bytes, Ordering::Relaxed) == bytes {
                self.all.players.fetch_sub(1, Ordering::Relaxed);
            }
        }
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
        self.uncount(batch.taken_bytes);
    }

    /// Whether the next batch has to wait for more
    fn has_only_packets(&self) -> bool {
        matches!(self.waiting.lock().front(), Some(Waiting::Packets(_)))
    }

    /// Takes the next packets that go out as one batch, which is everything that is there after a moment.
    /// `in_a_row` tells if there was more behind the last batch, as that already waited together with it.
    ///
    /// A large packet has a batch of its own, so that nothing has to wait for it.
    pub async fn next_batch(&self, in_a_row: &mut bool, ready_for_large: impl AsyncFnOnce()) -> Batch {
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
            next
        };
        match next {
            Some(Waiting::Packets(packets) | Waiting::Alone(packets)) => packets.into(),
            Some(Waiting::Large(write)) => {
                ready_for_large().await;
                let large = LARGE_PACKETS.acquire().await.ok();
                let packet = write().map(|packet| Framed::from(Packet::Owned(packet)));
                let parts = packet.map(Framed::into_parts).unwrap_or_default();
                Batch { parts, taken: 1, large, ..Batch::default() }
            }
            Some(Waiting::Close) | None => Batch { is_last: true, ..Batch::default() },
        }
    }
}

/// What was never sent doesn't wait anymore
impl Drop for Outbox {
    fn drop(&mut self) {
        self.uncount(self.bytes());
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use bedrock_protocol_rs::network::PacketCodec;

    use super::*;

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
            let batch = outbox.next_batch(&mut in_a_row, async || {}).await;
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
        const PACKET: usize = 1024 * 1024;
        let push = |outbox: &Outbox, packets| (0..packets).for_each(|_| outbox.push(Packet::Owned(vec![0; PACKET].into())));
        let outboxes: Vec<_> = (0..4).map(|_| Outbox::among(usize::MAX, &ALL)).collect();
        let too_much = || outboxes.iter().map(Outbox::has_too_much).collect::<Vec<_>>();

        // One alone may have everything
        push(&outboxes[0], MAX_BYTES_OF_ALL / PACKET);
        assert_eq!(too_much(), [false; 4]);
        push(&outboxes[1], 1);
        push(&outboxes[2], 5);
        // The share is a third, and the last one has nothing yet
        assert_eq!(too_much(), [true, false, true, false]);

        let mut in_a_row = false;
        let batch = outboxes[0].next_batch(&mut in_a_row, async || {}).await;
        // It still needs its memory
        assert!(outboxes[0].has_too_much());
        outboxes[0].sent(&batch);
        assert_eq!(too_much(), [false; 4]);
        assert_eq!(ALL.players.load(Ordering::Relaxed), 2);
        drop(outboxes);
        assert_eq!((ALL.players.load(Ordering::Relaxed), ALL.bytes.load(Ordering::Relaxed)), (0, 0));
    }

    #[tokio::test]
    async fn large_packets_are_written_in_their_turn() {
        let outbox = Outbox::new(1000);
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
        let first = outbox.next_batch(&mut in_a_row, async || {}).await;
        assert_eq!(read(&first), ["1"]);
        assert_eq!(written.load(Ordering::Relaxed), 0);
        let second = outbox.next_batch(&mut in_a_row, async || {}).await;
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
        let (batch, ()) = tokio::join!(outbox.next_batch(&mut in_a_row, async || {}), async {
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
