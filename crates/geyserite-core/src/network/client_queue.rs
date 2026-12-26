//! What waits for a client that is slower than its server
//!
//! No Java counterpart: there all of it waits in the transport, encrypted and in memory. Here the transport only gets
//! as much as it can send soon. The rest is compressed and stored, and moves to a file if the memory is short.

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use bytes::{BufMut, Bytes};
use flate2::bufread::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use small_queue::Receiver;

use super::upstream::Outgoing;
use crate::util::byte_store::{self, StoredBytes};

/// So many bytes of packets are stored together. Fewer stay as they are.
const STORED_TOGETHER: usize = 64 * 1024;
/// What each of them needs besides its bytes, or tiny ones would never be stored
const PACKET_OVERHEAD: usize = 64;

/// What waits to be sent, which the channel can't tell
#[derive(Default)]
pub(super) struct Queued {
    pub packets: AtomicUsize,
    pub bytes: AtomicUsize,
    /// The part of the bytes that is stored
    stored: AtomicUsize,
}

impl Queued {
    /// Without what is in the file, or moves there as soon as the memory is short
    pub fn bytes_in_memory(&self) -> usize {
        let stored = if byte_store::uses_file() { self.stored.load(Ordering::Relaxed) } else { 0 };
        self.bytes.load(Ordering::Relaxed).saturating_sub(stored)
    }

    pub fn clear(&self) {
        for count in [&self.packets, &self.bytes, &self.stored] {
            count.store(0, Ordering::Relaxed);
        }
    }
}

/// Packets that were next to each other, compressed
pub(super) struct Packed {
    data: StoredBytes,
    compressed: usize,
    size: usize,
}

impl Packed {
    fn new(packets: impl Iterator<Item = Bytes>) -> Self {
        let mut size = 0;
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::fast());
        for packet in packets {
            let mut length = Vec::with_capacity(4);
            length.put_u32(packet.len() as u32);
            // A Vec takes everything
            let _ = encoder.write_all(&length).and_then(|()| encoder.write_all(&packet));
            size += packet.len() + length.len();
        }
        let data = encoder.finish().unwrap_or_default();
        Self { data: StoredBytes::new(&data), compressed: data.len(), size }
    }

    /// `None` if a broken disk has lost them
    fn unpack(&self) -> Option<Vec<Bytes>> {
        let mut data = Vec::with_capacity(self.size);
        DeflateDecoder::new(&*self.data.read()?).read_to_end(&mut data).ok()?;
        let mut data = Bytes::from(data);
        let mut packets = Vec::new();
        while !data.is_empty() {
            let length = u32::from_be_bytes(data.split_to(4).as_ref().try_into().ok()?);
            // Each needs the memory of all of them as long as it exists, which isn't long
            packets.push(data.split_to(length as usize));
        }
        Some(packets)
    }
}

/// The packets in the order they were sent. The ones that waited too long are stored.
pub(super) struct ClientQueue {
    outgoing: Receiver<Outgoing>,
    waiting: VecDeque<Outgoing>,
    /// How many at the end of what waits are packets that could be stored together, and their bytes
    loose: usize,
    loose_bytes: usize,
    queued: Arc<Queued>,
    is_broken: bool,
}

impl ClientQueue {
    pub fn new(outgoing: Receiver<Outgoing>, queued: Arc<Queued>) -> Self {
        Self { outgoing, waiting: VecDeque::new(), loose: 0, loose_bytes: 0, queued, is_broken: false }
    }

    /// The next one. `None` if the queue ended, or if something was lost.
    pub async fn recv(&mut self) -> Option<Outgoing> {
        match self.next_waiting() {
            None if !self.is_broken => self.outgoing.recv().await,
            next => next,
        }
    }

    /// The next one if there is one already
    pub fn try_recv(&mut self) -> Option<Outgoing> {
        match self.next_waiting() {
            None if !self.is_broken => self.outgoing.try_recv().ok(),
            next => next,
        }
    }

    /// Whether the client is behind, so that something had to wait
    pub fn has_waiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// Whether something was lost, which must not be skipped
    pub fn is_broken(&self) -> bool {
        self.is_broken
    }

    /// Stores what came since the last time, as the client can't get it yet
    pub fn store_waiting(&mut self) {
        while let Ok(next) = self.outgoing.try_recv() {
            if let Outgoing::Packet(packet) = &next {
                self.loose += 1;
                self.loose_bytes += packet.len();
            } else {
                (self.loose, self.loose_bytes) = (0, 0);
            }
            self.waiting.push_back(next);
            if self.loose_bytes + self.loose * PACKET_OVERHEAD >= STORED_TOGETHER {
                self.pack();
            }
        }
    }

    fn pack(&mut self) {
        let loose = self.waiting.drain(self.waiting.len() - self.loose..);
        let packed = Packed::new(loose.filter_map(|packet| match packet {
            Outgoing::Packet(packet) => Some(packet),
            _ => None,
        }));
        self.queued.stored.fetch_add(packed.compressed, Ordering::Relaxed);
        self.queued.bytes.fetch_add(packed.compressed, Ordering::Relaxed);
        self.queued.bytes.fetch_sub(self.loose_bytes, Ordering::Relaxed);
        self.waiting.push_back(Outgoing::Packed(packed));
        (self.loose, self.loose_bytes) = (0, 0);
    }

    fn next_waiting(&mut self) -> Option<Outgoing> {
        let next = self.waiting.pop_front();
        if self.waiting.is_empty() {
            // It would keep room for the most that ever waited
            self.waiting = VecDeque::new();
        }
        match next? {
            Outgoing::Packed(packed) => {
                let packets = packed.unpack();
                self.is_broken = packets.is_none();
                let packets = packets?;
                self.queued.stored.fetch_sub(packed.compressed, Ordering::Relaxed);
                self.queued.bytes.fetch_add(packets.iter().map(Bytes::len).sum(), Ordering::Relaxed);
                self.queued.bytes.fetch_sub(packed.compressed, Ordering::Relaxed);
                packets.into_iter().rev().for_each(|packet| self.waiting.push_front(Outgoing::Packet(packet)));
                self.waiting.pop_front()
            }
            next => {
                if let (Outgoing::Packet(packet), true) = (&next, self.waiting.len() < self.loose) {
                    self.loose -= 1;
                    self.loose_bytes -= packet.len();
                }
                Some(next)
            }
        }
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
    use super::*;

    fn queue() -> (small_queue::Sender<Outgoing>, ClientQueue) {
        let (sender, outgoing) = small_queue::unbounded();
        (sender, ClientQueue::new(outgoing, Arc::default()))
    }

    fn send(sender: &small_queue::Sender<Outgoing>, queue: &ClientQueue, packet: Bytes) {
        queue.queued.bytes.fetch_add(packet.len(), Ordering::Relaxed);
        sender.send(Outgoing::Packet(packet)).ok().unwrap();
    }

    fn bytes(queue: &ClientQueue) -> usize {
        queue.queued.bytes.load(Ordering::Relaxed)
    }

    #[tokio::test]
    async fn everything_comes_back_in_order() {
        let (sender, mut queue) = queue();
        // Of all sizes, also none and more than are stored together
        let packet = |index: usize| Bytes::from(vec![index as u8; [0, 1, 200, 9000, 150_000][index % 5]]);
        let (mut sent, mut received, mut total) = (0, 0, 0);
        while received < 3000 {
            for _ in 0..[7, 90, 1][received % 3].min(3000 - sent) {
                total += packet(sent).len();
                send(&sender, &queue, packet(sent));
                if sent % 100 == 0 {
                    sender.send(Outgoing::Alone(Bytes::new())).ok().unwrap();
                }
                sent += 1;
            }
            queue.store_waiting();
            for _ in 0..5 {
                match queue.try_recv() {
                    Some(Outgoing::Packet(next)) => {
                        assert!(next == packet(received), "{received}");
                        queue.queued.bytes.fetch_sub(next.len(), Ordering::Relaxed);
                        received += 1;
                    }
                    Some(Outgoing::Alone(_)) => assert_eq!(received % 100, 1),
                    Some(_) => unreachable!(),
                    None => assert_eq!(received, sent),
                }
            }
        }
        assert!(total > 50_000_000);
        assert_eq!((bytes(&queue), queue.queued.stored.load(Ordering::Relaxed)), (0, 0));
        assert_eq!((queue.loose, queue.loose_bytes, queue.waiting.capacity()), (0, 0, 0));
    }

    #[tokio::test]
    async fn little_stays_as_it_is_and_much_is_compressed() {
        let (sender, mut queue) = queue();
        (0..10).for_each(|_| send(&sender, &queue, vec![5; 5000].into()));
        queue.store_waiting();
        assert_eq!((queue.waiting.len(), bytes(&queue)), (10, 50_000));
        (0..1000).for_each(|_| send(&sender, &queue, vec![5; 5000].into()));
        queue.store_waiting();
        assert!(queue.waiting.len() < 100 && bytes(&queue) < 200_000, "{} {}", queue.waiting.len(), bytes(&queue));
    }

    #[tokio::test]
    async fn the_end_comes_after_everything_else() {
        let (sender, mut queue) = queue();
        (0..20).for_each(|_| send(&sender, &queue, vec![5; 5000].into()));
        sender.send(Outgoing::Close).ok().unwrap();
        drop(sender);
        queue.store_waiting();
        for _ in 0..20 {
            assert!(matches!(queue.recv().await, Some(Outgoing::Packet(_))));
        }
        assert!(matches!(queue.recv().await, Some(Outgoing::Close)));
        assert!(queue.recv().await.is_none());
    }
}
