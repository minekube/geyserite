//! What waits to be sent to a Bedrock client
//!
//! Small packets are put one behind the other as they are in a batch, with their lengths in front. A player gets
//! hundreds of them a second, so none has an allocation of its own or wakes up the task that sends them.
//!
//! A chunk that waits is dropped if something behind it makes it useless: the same chunk again or an empty one in its place,
//! or another dimension. Everything else keeps its order, so the client sees the same in the end. In Java it gets all of
//! them.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/netty/codec/batch/BedrockBatchEncoder.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-connection/src/main/java/org/cloudburstmc/protocol/bedrock/netty/codec/batch/BedrockBatchEncoder.java

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::ops::Range;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::network::size_in_batch;
use bedrock_protocol_rs::packet::{ChangeDimensionPacket, LevelChunkPacket, VersionedPacket};
use bedrock_protocol_rs::types::{VarIntRead, VarIntWrite};
use bytes::{Bytes, BytesMut};
use flate2::bufread::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use parking_lot::Mutex;
use tokio::sync::{Notify, Semaphore, SemaphorePermit};

use super::on_its_way::OnItsWay;
use crate::session::waiting_budget::{Place, Share};
use crate::util::byte_store::{self, StoredBytes};

/// How long the first packet of a batch waits for others. Like in Cloudburst's `BedrockPeer`.
const FLUSH_DELAY: Duration = Duration::from_millis(1);

/// How many bytes the packets of a batch have at most, if there is more than one. In Java it is what one message of
/// the transport can have, but then a client that is behind could get megabytes at once.
const MAX_BATCH_SIZE: usize = 128 * 1024;

/// The same while too much is on its way to all clients
const SMALL_BATCH: usize = 32 * 1024;

/// A batch with fewer bytes stays as it is while it waits
const LEAST_STORED: usize = 4 * 1024;

/// The same for the last batch, which could still get more packets. Many slow clients with a full one each would need
/// megabytes. Who has less never waits for the processor, as the rest only gets less if the client takes it.
pub(super) const LEAST_STORED_AT_END: usize = 16 * 1024;

/// The most that the length of a packet has in front of it
const MAX_LENGTH_SIZE: usize = 5;

/// A packet with more bytes is not copied to the others, as that would need more time and memory than it saves
const LARGEST_COPIED: usize = 1024;

/// The room for the first small packets of a batch, and the most that is reserved at once for more of them. A buffer
/// that doubles would need up to twice of what is in it, for every player who has to wait.
const SMALL_PACKETS: usize = 1024;
const MOST_RESERVED: usize = 8 * 1024;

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

/// Where a chunk is
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ChunkPosition {
    x: i32,
    z: i32,
    dimension: i32,
}

/// What a packet does to the chunks that wait
enum Effect {
    /// The same chunk is not needed anymore
    Replaces(ChunkPosition),
    /// None of them is
    ChangesDimension,
}

impl Effect {
    fn of(mut packet: &[u8]) -> Option<Self> {
        let id = packet.read_unsigned_var_int().ok()?;
        if id == ChangeDimensionPacket::packet_id() {
            return Some(Self::ChangesDimension);
        }
        if id != LevelChunkPacket::packet_id() {
            return None;
        }
        let mut next = || packet.read_var_int().ok();
        Some(Self::Replaces(ChunkPosition { x: next()?, z: next()?, dimension: next()? }))
    }
}

/// A chunk that waits
#[derive(Debug, Clone, Copy)]
struct Chunk {
    position: ChunkPosition,
    /// Whether another one was dropped for it. Then only an empty one takes its place, or a client that is slower than
    /// a server that sends it again and again would never get it.
    has_replaced: bool,
}

impl Chunk {
    fn is_useless(&self, effect: &Effect, is_empty: bool) -> bool {
        match effect {
            Effect::Replaces(position) => self.position == *position && (is_empty || !self.has_replaced),
            Effect::ChangesDimension => true,
        }
    }
}

/// A batch that waits compressed, and in a file if the memory is short
struct Stored {
    pieces: Vec<Piece>,
    packets: usize,
    dropped: usize,
}

/// A chunk, or what is between two of them
struct Piece {
    data: StoredBytes,
    compressed: usize,
    size: usize,
    chunk: Option<Chunk>,
}

impl Stored {
    fn new(mut batch: Framed) -> Self {
        let (packets, dropped, chunks) = (batch.packets, batch.dropped, std::mem::take(&mut batch.chunks));
        let parts = batch.into_parts();
        let (mut pieces, mut next) = (Vec::with_capacity(chunks.len() * 2 + 1), 0);
        for (index, chunk) in chunks {
            pieces.extend(Piece::new(&parts[next..index], None));
            next = index + 2;
            pieces.extend(Piece::new(&parts[index..next], Some(chunk)));
        }
        pieces.extend(Piece::new(&parts[next..], None));
        Self { pieces, packets, dropped }
    }

    fn compressed(&self) -> usize {
        self.pieces.iter().map(|piece| piece.compressed).sum()
    }

    /// `None` if a broken disk has lost it
    fn read(&self) -> Option<Vec<Bytes>> {
        self.pieces.iter().map(Piece::read).collect()
    }
}

impl Piece {
    fn new(parts: &[Bytes], chunk: Option<Chunk>) -> Option<Self> {
        let size = parts.iter().map(Bytes::len).sum();
        if size == 0 {
            return None;
        }
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::fast());
        for part in parts {
            // A Vec takes everything
            let _ = encoder.write_all(part);
        }
        let data = encoder.finish().unwrap_or_default();
        Some(Self { data: StoredBytes::new(&data), compressed: data.len(), size, chunk })
    }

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
    /// The chunks among them. The length of one is at this index, and the packet behind it.
    chunks: Vec<(usize, Chunk)>,
    small: BytesMut,
    /// With the lengths
    size: usize,
    /// How many packets there are, and how many bytes they have without their lengths
    packets: usize,
    bytes: usize,
    /// All the room that there ever was for small packets
    reserved: usize,
    /// How many of the packets are chunks that nobody needs anymore
    dropped: usize,
}

impl Framed {
    fn push(&mut self, packet: Packet, chunk: Option<Chunk>) {
        let bytes = packet.bytes();
        let is_large = bytes.len() > LARGEST_COPIED;
        let is_apart = is_large && (matches!(packet, Packet::Owned(_)) || chunk.is_some());
        let needed = MAX_LENGTH_SIZE + if is_apart { 0 } else { bytes.len() };
        if self.small.capacity() - self.small.len() < needed {
            if !self.small.is_empty() {
                self.done.push(self.small.split().freeze());
            }
            // As much as there is already, but not in one piece with it
            self.small = BytesMut::with_capacity(self.reserved.clamp(SMALL_PACKETS, MOST_RESERVED).max(needed));
            self.reserved += self.small.capacity();
        }
        if let Some(chunk) = chunk.filter(|_| is_large) {
            self.done.push(self.small.split().freeze());
            self.chunks.push((self.done.len(), chunk));
        }
        self.small.write_unsigned_var_int(bytes.len() as u32);
        self.size += size_in_batch(bytes);
        self.packets += 1;
        self.bytes += bytes.len();
        match packet {
            Packet::Owned(packet) if is_large => {
                self.done.extend([self.small.split().freeze(), packet]);
            }
            Packet::Borrowed(packet) if is_large && chunk.is_some() => {
                self.done.extend([self.small.split().freeze(), Bytes::copy_from_slice(packet)]);
            }
            packet => self.small.extend_from_slice(packet.bytes()),
        }
    }

    /// Empties the chunks that are useless, and returns how many bytes they had. They still count as packets.
    fn drop_chunks(&mut self, mut is_useless: impl FnMut(&Chunk) -> bool) -> usize {
        let (done, mut dropped) = (&mut self.done, 0);
        self.chunks.retain(|(index, chunk)| {
            if !is_useless(chunk) {
                return true;
            }
            let packet = std::mem::take(&mut done[index + 1]);
            self.size -= std::mem::take(&mut done[*index]).len() + packet.len();
            dropped += packet.len();
            self.dropped += 1;
            false
        });
        self.bytes -= dropped;
        dropped
    }

    /// A batch with only this packet
    fn large(packet: LargePacket) -> Self {
        let mut framed = Self::of(Packet::Owned(packet.data.clone()), None);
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

impl Framed {
    fn of(packet: Packet, chunk: Option<Chunk>) -> Self {
        let mut framed = Self::default();
        framed.push(packet, chunk);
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
    /// How many packets that are, without the chunks that were dropped
    pub packets: usize,
    /// How many were taken out of the queue, and how many bytes they counted there
    pub taken: usize,
    pub taken_bytes: usize,
    /// Whether nothing comes after it
    pub is_last: bool,
    /// Whether what should be in it can't be read anymore. It must not be skipped.
    pub is_lost: bool,
    /// Held as long as there is a large packet
    #[cfg_attr(not(test), expect(dead_code, reason = "nobody has to look at it"))]
    pub large: Option<SemaphorePermit<'static>>,
}

impl From<Framed> for Batch {
    fn from(packets: Framed) -> Self {
        let (taken, taken_bytes) = (packets.packets, packets.bytes);
        let left = taken - packets.dropped;
        let mut parts = packets.into_parts();
        parts.retain(|part| !part.is_empty());
        Self { parts, packets: left, taken, taken_bytes, ..Self::default() }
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
    /// How many went on to the transport already
    gone: AtomicU64,
    bytes: AtomicUsize,
    /// The part of the bytes that is stored
    stored: AtomicUsize,
    /// Knows the rest of them, which isn't compressed yet
    share: Arc<Share>,
    /// In microseconds
    lowest_ping: AtomicU64,
    on_its_way: OnItsWay,
}

impl Outbox {
    pub fn new(max_batch_size: usize, share: Arc<Share>, on_its_way: OnItsWay) -> Self {
        Self {
            share,
            on_its_way,
            lowest_ping: AtomicU64::new(u64::MAX),
            waiting: Mutex::default(),
            arrived: Notify::new(),
            max_batch_size: max_batch_size.min(MAX_BATCH_SIZE),
            packets: AtomicUsize::new(0),
            gone: AtomicU64::new(0),
            bytes: AtomicUsize::new(0),
            stored: AtomicUsize::new(0),
        }
    }

    /// How long the way to the client and back is without anything that waits, which is the lowest `ping` there was. The
    /// ones of now would not do: a ping waits behind everything that is on its way, so the more that is, the more could
    /// be. That is also why it isn't the lowest of a while, as a client can be behind for longer.
    pub fn round_trip(&self, ping: Duration) -> Duration {
        let now = u64::try_from(ping.as_micros()).unwrap_or(u64::MAX);
        // Nothing is known before the first one
        let lowest = if now == 0 {
            self.lowest_ping.load(Ordering::Relaxed)
        } else {
            self.lowest_ping.fetch_min(now, Ordering::Relaxed).min(now)
        };
        if lowest == u64::MAX {
            ping
        } else {
            Duration::from_micros(lowest)
        }
    }

    /// What the transport has for this client
    pub fn on_its_way(&self) -> &OnItsWay {
        &self.on_its_way
    }

    /// How many packets wait to be sent, with those that are sent right now
    pub fn packets(&self) -> usize {
        self.packets.load(Ordering::Relaxed)
    }

    pub fn gone(&self) -> u64 {
        self.gone.load(Ordering::Relaxed)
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
        let uncompressed = self.bytes().saturating_sub(self.stored.load(Ordering::Relaxed));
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

    /// The stored ones. Only these get more and more while more is read from the server: the transport and the last
    /// batch have limits of their own.
    pub fn stored_bytes(&self) -> usize {
        self.stored.load(Ordering::Relaxed)
    }

    /// Compresses and stores what waits, as the client can't get it yet. Only for the task that sends the batches.
    pub async fn store_waiting(&self) {
        let mut index = 0;
        loop {
            let batch = {
                let mut waiting = self.waiting.lock();
                let last = waiting.len().saturating_sub(1);
                let from = index.min(waiting.len());
                let found = waiting.range(from..).zip(from..).position(|(batch, index)| match batch {
                    Waiting::Packets(batch) if index == last => batch.size >= LEAST_STORED_AT_END,
                    Waiting::Packets(batch) | Waiting::Alone(batch) => batch.size >= LEAST_STORED,
                    _ => false,
                });
                let Some(found) = found else { break };
                index += found;
                // Nothing is added to this one until the batch is back
                match std::mem::replace(&mut waiting[index], Waiting::Alone(Framed::default())) {
                    Waiting::Packets(batch) | Waiting::Alone(batch) => batch,
                    _ => break,
                }
            };
            // Without the lock, as the session sends more meanwhile. That only comes behind it.
            let bytes = batch.bytes;
            let stored = Stored::new(batch);
            let compressed = stored.compressed();
            self.stored.fetch_add(compressed, Ordering::Relaxed);
            self.bytes.fetch_add(compressed, Ordering::Relaxed);
            self.bytes.fetch_sub(bytes, Ordering::Relaxed);
            self.waiting.lock()[index] = Waiting::Stored(stored);
            self.tell_all();
            index += 1;
            // There can be megabytes, and the transport has to answer meanwhile
            tokio::task::yield_now().await;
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
        let effect = Effect::of(packet.bytes());
        let mut waiting = self.waiting.lock();
        let has_replaced = effect.as_ref().is_some_and(|effect| {
            let is_empty = packet.bytes().len() <= LARGEST_COPIED;
            self.drop_chunks(&mut waiting, |chunk| chunk.is_useless(effect, is_empty))
        });
        let chunk = match effect {
            Some(Effect::Replaces(position)) => Some(Chunk { position, has_replaced }),
            _ => None,
        };
        if let Some(Waiting::Packets(packets)) = waiting.back_mut() {
            // A batch goes out as a whole, so it is smaller while there isn't much room for it. Once there is none left it
            // would be too late: those that wait already are as large as usual.
            let most = if self.on_its_way.is_nearly_full() {
                SMALL_BATCH.min(self.max_batch_size)
            } else {
                self.max_batch_size
            };
            if packets.size + size_in_batch(packet.bytes()) <= most {
                return packets.push(packet, chunk);
            }
        }
        waiting.push_back(Waiting::Packets(Framed::of(packet, chunk)));
        self.tell(waiting.len());
    }

    /// Returns whether there were any
    fn drop_chunks(&self, waiting: &mut VecDeque<Waiting>, mut is_useless: impl FnMut(&Chunk) -> bool) -> bool {
        let (mut dropped, mut stored) = (0, 0);
        for waiting in waiting {
            match waiting {
                Waiting::Packets(batch) => dropped += batch.drop_chunks(&mut is_useless),
                Waiting::Stored(batch) => batch.pieces.retain(|piece| {
                    let drops = piece.chunk.as_ref().is_some_and(&mut is_useless);
                    batch.dropped += usize::from(drops);
                    stored += if drops { piece.compressed } else { 0 };
                    !drops
                }),
                _ => {}
            }
        }
        if dropped + stored > 0 {
            self.stored.fetch_sub(stored, Ordering::Relaxed);
            self.bytes.fetch_sub(dropped + stored, Ordering::Relaxed);
            self.tell_all();
        }
        dropped + stored > 0
    }

    /// Queues a packet that the client gets in a batch of its own
    pub fn push_alone(&self, packet: Bytes) {
        self.count(packet.len());
        self.push_other(Waiting::Alone(Framed::of(Packet::Owned(packet), None)));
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
        self.gone.fetch_add(batch.taken as u64, Ordering::Relaxed);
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
                Batch { parts, packets: 1, taken: 1, large, ..Batch::default() }
            }
            Some(Waiting::Stored(stored)) => {
                let compressed = stored.compressed();
                self.stored.fetch_sub(compressed, Ordering::Relaxed);
                let batch = stored.read();
                Batch {
                    is_lost: batch.is_none(),
                    parts: batch.unwrap_or_default(),
                    packets: stored.packets - stored.dropped,
                    taken: stored.packets,
                    taken_bytes: compressed,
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

/// Bytes that no compression helps with, but the id is that of a packet that changes no chunks
#[cfg(test)]
pub(crate) fn noise(seed: u64, size: usize) -> Bytes {
    use rand::{Rng, SeedableRng};
    let mut noise = vec![0; size];
    rand::rngs::StdRng::seed_from_u64(seed).fill(&mut noise[..]);
    if let Some(id) = noise.first_mut() {
        *id = 5;
    }
    noise.into()
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::network::PacketCodec;

    use super::super::on_its_way::Pool;
    use super::*;
    use crate::session::waiting_budget::Budget;
    use crate::test_allocator::is_alone;

    fn outbox(max_batch_size: usize) -> Outbox {
        Outbox::new(max_batch_size, share_for_test(), OnItsWay::of_all())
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
    async fn batches_are_small_before_the_room_for_all_clients_is_used_up() {
        const LIMIT: usize = (60 << 20) / 20;
        for (on_its_way, is_small) in [(0, false), (LIMIT / 2, false), (LIMIT - 200 * 1024, true), (LIMIT + 1, true)] {
            let pool = Box::leak(Box::new(Pool::new(Some(60 << 20))));
            let other = OnItsWay::of(pool);
            other.count(on_its_way, 0, Duration::ZERO);
            let outbox = Outbox::new(MAX_BATCH_SIZE, share_for_test(), OnItsWay::of(pool));
            (0..100).for_each(|_| outbox.push(Packet::Owned(vec![7; 1000].into())));
            outbox.close();
            let sizes: Vec<_> =
                batches(&outbox).await.iter().map(|batch| batch.iter().map(Bytes::len).sum::<usize>()).collect();
            assert_eq!(sizes.iter().sum::<usize>(), 100_000);
            assert_eq!(sizes.iter().all(|size| *size <= SMALL_BATCH), is_small, "{on_its_way}: {sizes:?}");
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

    #[test]
    fn small_packets_reserve_hardly_more_than_they_have() {
        for count in [1, 10, 50, 200, 700, 3000] {
            let mut framed = Framed::default();
            (0..count).for_each(|_| framed.push(Packet::Borrowed(&[7; 40]), None));
            let most = (2 * framed.size).min(framed.size + MOST_RESERVED).max(SMALL_PACKETS) + framed.size / 20;
            assert!((framed.size..=most).contains(&framed.reserved), "{} for {}", framed.reserved, framed.size);
        }
    }

    #[tokio::test]
    async fn the_budget_knows_what_waits() {
        const PACKET: usize = 100_000;
        let budget: &Budget = Box::leak(Box::new(Budget::new(Some(64 << 20))));
        let outbox = Outbox::new(usize::MAX, Arc::new(budget.share()), OnItsWay::of_all());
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

        // What is compressed is no work anymore
        outbox.store_waiting().await;
        assert_eq!(uncompressed(), (0, 0));
        assert_eq!(outbox.share().bytes(Place::Stored), outbox.bytes_in_memory());
        // A few packets can still get more into their batch
        outbox.push(Packet::Owned(vec![7; LEAST_STORED].into()));
        outbox.store_waiting().await;
        assert_eq!(uncompressed().0, LEAST_STORED);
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
        // With an id that is no chunk
        let packet =
            |index: usize| Bytes::from([vec![5], vec![index as u8; [1, 200, 9000, 150_000][index % 4]]].concat());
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

    fn chunk(x: i32, dimension_id: i32, data: Bytes) -> Bytes {
        packet_of(&LevelChunkPacket { chunk_x: x, chunk_z: -x, dimension_id, data: data.into(), ..Default::default() })
    }

    fn packet_of<P: VersionedPacket>(packet: &P) -> Bytes {
        let mut data = BytesMut::new();
        data.write_unsigned_var_int(P::packet_id());
        packet.serialize(&mut data, crate::network::protocol::DEFAULT_BEDROCK_PROTOCOL).unwrap();
        data.freeze()
    }

    /// Everything that waits, in batches that a client understands
    async fn all_of(outbox: &Outbox) -> Vec<Bytes> {
        let mut packets = vec![];
        while outbox.packets() > 0 {
            let batch = outbox.next_batch(&mut true).await;
            outbox.sent(&batch);
            assert!(!batch.is_lost);
            let before = packets.len();
            if !batch.parts.is_empty() {
                packets.extend(read(&batch));
            }
            assert_eq!(batch.packets, packets.len() - before);
        }
        assert_eq!((outbox.bytes(), outbox.stored.load(Ordering::Relaxed)), (0, 0));
        packets
    }

    /// What a client has once it got all of it: the last packet for each chunk of its dimension, and all others
    fn seen_after(packets: &[Bytes]) -> (Vec<Bytes>, Vec<Bytes>) {
        let (mut chunks, mut others): (Vec<(ChunkPosition, Bytes)>, _) = (vec![], vec![]);
        for packet in packets {
            match Effect::of(packet) {
                Some(Effect::Replaces(position)) => {
                    chunks.retain(|(other, _)| *other != position);
                    chunks.push((position, packet.clone()));
                }
                effect => {
                    if effect.is_some() {
                        chunks.clear();
                    }
                    others.push(packet.clone());
                }
            }
        }
        chunks.sort_by_key(|(position, _)| (position.x, position.dimension));
        (chunks.into_iter().map(|(_, packet)| packet).collect(), others)
    }

    #[tokio::test]
    async fn chunks_that_are_useless_by_now_are_dropped() {
        use rand::{rngs::StdRng, Rng, SeedableRng};
        let mut random = StdRng::seed_from_u64(1);
        let (mut sent, mut arrived, mut dropped_of_stored) = (0, 0, 0);
        for round in 0..60 {
            // Several batches, as chunks are also dropped out of those that are full
            let outbox = outbox(100_000);
            let mut all = vec![];
            for index in 0..80u64 {
                let position = (random.gen_range(0..12), 0);
                let packet = match random.gen_range(0..20) {
                    0 => packet_of(&ChangeDimensionPacket::new(1, Default::default(), true)),
                    1..=5 => chunk(position.0, position.1, Bytes::from_static(b"empty")),
                    6..=9 => Bytes::from(vec![9, index as u8, round]),
                    10 => [vec![9], noise(index, 3000).to_vec()].concat().into(),
                    _ => chunk(position.0, position.1, noise(index, 20_000)),
                };
                let stored = outbox.stored.load(Ordering::Relaxed);
                outbox.push(Packet::Owned(packet.clone()));
                dropped_of_stored += stored - outbox.stored.load(Ordering::Relaxed);
                all.push(packet);
                if random.gen_ratio(1, 15) {
                    outbox.store_waiting().await;
                }
            }
            let got = all_of(&outbox).await;
            assert_eq!(seen_after(&got), seen_after(&all), "{round}");
            // The rest is in the same order
            let mut rest = all.iter();
            assert!(got.iter().all(|packet| rest.any(|other| other == packet)));
            (sent, arrived) = (sent + all.len(), arrived + got.len());
        }
        assert!(arrived * 10 < sent * 9 && dropped_of_stored > 0, "{arrived} of {sent}, {dropped_of_stored}");
    }

    #[tokio::test]
    async fn a_chunk_that_is_sent_all_the_time_still_arrives() {
        let outbox = outbox(1_000_000);
        for index in 0..100 {
            outbox.push(Packet::Owned(chunk(1, 0, noise(index, 5000))));
        }
        let got = all_of(&outbox).await;
        // The first one that has taken the place of another one stays where it is
        assert!(got.contains(&chunk(1, 0, noise(1, 5000))) && got.last() == Some(&chunk(1, 0, noise(99, 5000))));
    }

    #[tokio::test]
    async fn what_is_dropped_needs_nothing_anymore() {
        // Several batches, as chunks are also dropped out of those that are full
        let outbox = outbox(100_000);
        for x in 0..50 {
            outbox.push(Packet::Owned(chunk(x, 0, noise(x as u64, 10_000))));
        }
        outbox.store_waiting().await;
        assert!(outbox.bytes() > 500_000 && outbox.stored.load(Ordering::Relaxed) > 300_000);
        for x in 0..50 {
            outbox.push(Packet::Owned(chunk(x, 0, Bytes::from_static(b"empty"))));
        }
        assert!(outbox.bytes() < 50 * 40 && outbox.packets() == 100, "{}", outbox.bytes());
        assert_eq!(outbox.stored.load(Ordering::Relaxed), 0);
        assert_eq!(all_of(&outbox).await.len(), 50);
    }

    #[tokio::test]
    async fn only_much_is_stored_and_the_end_comes_last() {
        if !is_alone("network::outbox::tests::only_much_is_stored_and_the_end_comes_last") {
            return;
        }
        let outbox = outbox(1_000_000);
        (0..3).for_each(|_| outbox.push(Packet::Owned(vec![5; 5000].into())));
        outbox.store_waiting().await;
        assert_eq!((outbox.bytes(), outbox.stored.load(Ordering::Relaxed)), (15_000, 0));
        (0..1000).for_each(|_| outbox.push(Packet::Owned(vec![5; 5000].into())));
        outbox.push_large(Box::new(|| None));
        outbox.close();
        outbox.store_waiting().await;
        assert!(outbox.bytes() < 200_000 && outbox.waiting.lock().len() < 60, "{}", outbox.bytes());
        // There is no file here, unlike in other tests
        assert_eq!(outbox.bytes_in_memory(), outbox.bytes());
        assert_eq!(batches(&outbox).await.concat(), vec![vec![5; 5000]; 1003]);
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
                framed.push(if borrowed { Packet::Borrowed(packet) } else { Packet::Owned(packet.clone()) }, None);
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
