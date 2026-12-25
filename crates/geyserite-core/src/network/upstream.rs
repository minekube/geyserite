//! The connection to the Bedrock client
//!
//! Ported from: org/geysermc/geyser/session/UpstreamSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/UpstreamSession.java
//!
//! Packets are queued for a task that sends them, so sending never waits and keeps their order.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::network::Connection;
use bytes::Bytes;
use tokio::sync::{mpsc, Semaphore, SemaphorePermit};

use super::game_outcome_reporter::PlayerOutcome;
use super::protocol::is_supported;

/// How many packets are sent together at most
const MAX_BATCH_SIZE: usize = 32;

/// How long a client has to leave after it was told to. Like in Cloudburst's `BedrockPeer`.
const LEAVE_TIMEOUT: Duration = Duration::from_secs(10);

/// A large packet waits until the client has all but this much of what was sent before it
const MAX_UNSENT_BEFORE_LARGE: usize = 256 * 1024;

/// How many large packets exist at a time in the whole process. Each only exists until it is
/// compressed, which never waits for a client.
static LARGE_PACKETS: Semaphore = Semaphore::const_new(2);

/// Writes a packet. Nothing if that fails.
type WriteLarge = Box<dyn FnOnce() -> Option<Bytes> + Send>;

enum Outgoing {
    Packet(Bytes),
    /// A packet that must not share its batch
    Alone(Bytes),
    /// A packet that needs a lot of memory, so it isn't written yet
    Large(WriteLarge),
    Close,
}

/// Packets that go out together
#[derive(Default)]
struct Batch {
    packets: Vec<Bytes>,
    /// How many were taken out of the queue
    taken: usize,
    /// Held as long as there is a large packet
    large: Option<SemaphorePermit<'static>>,
}

/// Takes the next packets that go out as one batch, which is everything that is there already.
/// Returns what comes after them, if it was read already. Without any packet the queue ended.
///
/// A large packet starts a new batch, so that nothing else has to wait for it.
async fn next_batch(
    first: Option<Outgoing>,
    outgoing: &mut mpsc::UnboundedReceiver<Outgoing>,
    ready_for_large: impl AsyncFnOnce(),
) -> (Batch, Option<Outgoing>) {
    let mut batch = Batch::default();
    let mut next = match first {
        None => outgoing.recv().await,
        first => first,
    };
    match next {
        Some(Outgoing::Alone(packet)) => {
            batch.packets.push(packet);
            batch.taken = 1;
            return (batch, None);
        }
        Some(Outgoing::Large(write)) => {
            ready_for_large().await;
            batch.large = LARGE_PACKETS.acquire().await.ok();
            batch.packets.extend(write());
            batch.taken = 1;
            next = outgoing.try_recv().ok();
        }
        _ => {}
    }
    while let Some(Outgoing::Packet(packet)) = next {
        batch.packets.push(packet);
        batch.taken += 1;
        next = if batch.taken < MAX_BATCH_SIZE { outgoing.try_recv().ok() } else { None };
    }
    (batch, next)
}

/// Waits while the client is behind. What it gets later only needs memory then.
async fn wait_until_received(connection: &Connection) {
    while connection.unsent() > MAX_UNSENT_BEFORE_LARGE && !connection.is_closed_async().await {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Sends the packets until the queue ends
async fn send_packets(
    mut outgoing: mpsc::UnboundedReceiver<Outgoing>,
    connection: Arc<Connection>,
    closed: Arc<AtomicBool>,
    queued: Arc<AtomicUsize>,
) {
    let mut open = true;
    let mut next = None;
    while open {
        let batch;
        (batch, next) = next_batch(next, &mut outgoing, async || wait_until_received(&connection).await).await;
        open = !matches!(next, Some(Outgoing::Close)) && batch.taken > 0;
        if !batch.packets.is_empty() {
            if let Err(error) = connection.send_raw_batch(&batch.packets).await {
                tracing::debug!("Failed to send {} packets to the Bedrock client: {error:?}", batch.packets.len());
                open = false;
            }
        }
        queued.fetch_sub(batch.taken, Ordering::Relaxed);
    }
    closed.store(true, Ordering::Release);

    // The client closes the connection when it read why
    let left = async {
        while !connection.is_closed_async().await {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    let _ = tokio::time::timeout(LEAVE_TIMEOUT, left).await;
    connection.close().await;
}

pub struct UpstreamSession {
    connection: Arc<Connection>,
    outgoing: mpsc::UnboundedSender<Outgoing>,
    /// How many packets wait to be sent, the channel can't tell
    queued: Arc<AtomicUsize>,
    address: SocketAddr,
    /// Whether the client loaded the world
    initialized: bool,
    /// Packets the client only understands once it knows the game. `None` as soon as it does.
    post_start_game_packets: Option<VecDeque<Bytes>>,
    protocol_version: i32,
    /// What packets are written with, if it isn't the version of the protocol
    codec_version: Option<i32>,
    closed: Arc<AtomicBool>,
    /// What to tell the external signaling service about this player, if it sent them
    outcome: Option<PlayerOutcome>,
}

impl UpstreamSession {
    pub fn new(connection: Connection, protocol_version: i32) -> Self {
        let address = connection.address();
        let connection = Arc::new(connection);
        let closed = Arc::new(AtomicBool::new(false));
        let (outgoing, packets) = mpsc::unbounded_channel();
        let queued = Arc::new(AtomicUsize::new(0));
        tokio::spawn(send_packets(packets, connection.clone(), closed.clone(), queued.clone()));
        Self {
            connection,
            outgoing,
            queued,
            address,
            initialized: false,
            post_start_game_packets: Some(VecDeque::new()),
            protocol_version,
            codec_version: None,
            closed,
            outcome: None,
        }
    }

    /// Queues a packet with its id. Returns whether the connection is still open.
    pub fn send(&self, packet: Bytes) -> bool {
        self.queue(Outgoing::Packet(packet))
    }

    fn queue(&self, packet: Outgoing) -> bool {
        if self.is_closed() {
            return false;
        }
        self.queued.fetch_add(1, Ordering::Relaxed);
        self.outgoing.send(packet).is_ok()
    }

    /// How many packets wait to be sent
    pub fn queued(&self) -> usize {
        self.queued.load(Ordering::Relaxed)
    }

    /// Queues a packet that the client gets in a batch of its own
    pub fn send_alone(&self, packet: Bytes) -> bool {
        self.queue(Outgoing::Alone(packet))
    }

    /// Queues a packet that needs a lot of memory. It is written when it is its turn, and only if
    /// the client keeps up.
    pub fn send_large(&self, write: impl FnOnce() -> Option<Bytes> + Send + 'static) -> bool {
        self.queue(Outgoing::Large(Box::new(write)))
    }

    /// Queues a packet for when the client knows the game. Gives it back if it does already.
    pub fn queue_post_start_game_packet(&mut self, packet: Bytes) -> Option<Bytes> {
        match &mut self.post_start_game_packets {
            Some(queue) => {
                queue.push_back(packet);
                None
            }
            None => Some(packet),
        }
    }

    pub(super) fn set_outcome(&mut self, outcome: PlayerOutcome) {
        self.outcome = Some(outcome);
    }

    /// The client is in the game
    pub fn joined_game(&self) {
        if let Some(outcome) = &self.outcome {
            outcome.joined();
        }
    }

    /// The client is about to be told that it has to leave
    pub fn sent_away(&self) {
        if let Some(outcome) = &self.outcome {
            outcome.sent_away(is_supported(self.protocol_version));
        }
    }

    /// The next packet that waited for the game. Nothing waits anymore after the last one.
    pub fn next_post_start_game_packet(&mut self) -> Option<Bytes> {
        let next = self.post_start_game_packets.as_mut()?.pop_front();
        if next.is_none() {
            self.post_start_game_packets = None;
        }
        next
    }

    /// Closes the connection after everything queued was sent and the client had time to leave.
    /// Returns whether it was open.
    pub fn close(&self) -> bool {
        let was_open = !self.closed.swap(true, Ordering::AcqRel);
        if was_open {
            let _ = self.outgoing.send(Outgoing::Close);
        }
        was_open
    }

    /// Closes the connection right away, without telling the client why
    pub fn forcibly_close(&self) {
        self.closed.store(true, Ordering::Release);
        let connection = self.connection.clone();
        tokio::spawn(async move { connection.close().await });
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire) || self.connection.is_closed()
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Replaces the address by the one a proxy tells
    pub fn set_address(&mut self, address: SocketAddr) {
        self.address = address;
    }

    pub fn protocol_version(&self) -> i32 {
        self.protocol_version
    }

    pub fn set_protocol_version(&mut self, version: i32) {
        self.protocol_version = version;
    }

    /// 26.40 to 26.43 have the same protocol number as 26.44, but read a score that is removed
    /// like 26.45 does, which is the only difference between those two.
    ///
    /// Ported from: `CodecProcessor.updateCodec`
    pub fn update_codec(&mut self, game_version: &str) {
        if self.protocol_version == 2168 && matches!(game_version, "1.26.40" | "1.26.41" | "1.26.42" | "1.26.43") {
            self.codec_version = Some(2169);
        }
    }

    /// The version to write packets with
    pub fn codec_version(&self) -> i32 {
        self.codec_version.unwrap_or(self.protocol_version)
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn set_initialized(&mut self, initialized: bool) {
        self.initialized = initialized;
    }

    /// The connection itself, for reading and for what has to happen between two packets
    pub fn connection(&self) -> Arc<Connection> {
        Arc::clone(&self.connection)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn some_packets_get_a_batch_of_their_own() {
        let (sender, mut outgoing) = mpsc::unbounded_channel();
        let packet = Bytes::from_static;
        for outgoing in [
            Outgoing::Packet(packet(b"1")),
            Outgoing::Packet(packet(b"2")),
            Outgoing::Alone(packet(b"3")),
            Outgoing::Alone(packet(b"4")),
            Outgoing::Packet(packet(b"5")),
            Outgoing::Close,
        ] {
            sender.send(outgoing).ok().unwrap();
        }
        assert_eq!(
            batches(None, &mut outgoing).await,
            [vec![packet(b"1"), packet(b"2")], vec![packet(b"3")], vec![packet(b"4")], vec![packet(b"5")]]
        );
    }

    /// The packets of every batch until the queue is closed
    async fn batches(first: Option<Outgoing>, outgoing: &mut mpsc::UnboundedReceiver<Outgoing>) -> Vec<Vec<Bytes>> {
        let mut batches = Vec::new();
        let mut next = first;
        while !matches!(next, Some(Outgoing::Close)) {
            let batch;
            (batch, next) = next_batch(next, outgoing, async || {}).await;
            batches.push(batch.packets);
        }
        batches
    }

    #[tokio::test]
    async fn large_packets_are_written_in_their_turn() {
        let (sender, mut outgoing) = mpsc::unbounded_channel();
        let packet = Bytes::from_static;
        let written = Arc::new(AtomicUsize::new(0));
        let large = |data: Option<&'static [u8]>| {
            let written = written.clone();
            Outgoing::Large(Box::new(move || {
                written.fetch_add(1, Ordering::Relaxed);
                data.map(Bytes::from_static)
            }))
        };
        for outgoing in [
            Outgoing::Packet(packet(b"1")),
            large(Some(b"2")),
            Outgoing::Packet(packet(b"3")),
            large(Some(b"4")),
            // Could not be written
            large(None),
            Outgoing::Alone(packet(b"5")),
            Outgoing::Close,
        ] {
            sender.send(outgoing).ok().unwrap();
        }
        let (first, next) = next_batch(None, &mut outgoing, async || {}).await;
        assert_eq!(first.packets, [packet(b"1")]);
        assert_eq!(written.load(Ordering::Relaxed), 0);
        let (second, next) = next_batch(next, &mut outgoing, async || {}).await;
        assert_eq!((&second.packets, second.taken), (&vec![packet(b"2"), packet(b"3")], 2));
        assert!(second.large.is_some());
        assert_eq!(written.load(Ordering::Relaxed), 1);
        assert_eq!(batches(next, &mut outgoing).await, [vec![packet(b"4")], vec![], vec![packet(b"5")], vec![]]);
        assert_eq!(written.load(Ordering::Relaxed), 3);
    }

    /// Everything reaches the client in the order it was sent, also what failed in between
    #[tokio::test]
    async fn a_client_gets_large_packets_in_order() {
        use bedrock_protocol_rs::network::{Listener, ListenerConfig, RakNetConfig};

        let config = RakNetConfig {
            transport: ListenerConfig { max_mtu: 1400, ..Default::default() },
            broadcast_port: 0,
            status: Box::new(|_| unreachable!("the client knows the server")),
            accepts: Box::new(|_, _| true),
        };
        let mut listener = Listener::bind("127.0.0.1:0".parse().unwrap(), config).await.unwrap();
        let (client, server) = tokio::join!(Connection::connect_raknet(listener.address()), listener.accept());
        let (client, upstream) = (client.unwrap(), UpstreamSession::new(server.unwrap(), 0));
        let content = |number: u8| {
            // Doesn't compress, and is more than may be on its way
            let noise = (0..300_000u32).map(|index| (index.wrapping_mul(0x9E37_79B9) >> 24) as u8);
            [number].into_iter().chain(noise).collect::<Bytes>()
        };
        for number in 0..6 {
            let large = content(number * 2);
            assert!(upstream.send_large(move || Some(large)));
            assert!(upstream.send_large(|| None));
            assert!(upstream.send(Bytes::copy_from_slice(&[number * 2 + 1])));
        }
        assert_eq!(upstream.queued(), 18);
        let mut received = Vec::new();
        while received.len() < 12 {
            received.extend(client.recv_raw().await.unwrap());
        }
        for (number, packet) in (0..12).zip(received) {
            assert_eq!(packet, if number % 2 == 0 { content(number) } else { Bytes::copy_from_slice(&[number]) });
        }
        while upstream.connection().unsent() > 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(upstream.queued(), 0);
    }

    #[tokio::test]
    async fn nothing_is_sent_after_it_was_closed() {
        let upstream = UpstreamSession::new(Connection::for_test().await, 0);
        assert!(upstream.send(Bytes::from_static(b"\x05")));
        assert!(upstream.close());
        assert!(upstream.is_closed());
        assert!(!upstream.close());
        assert!(!upstream.send(Bytes::from_static(b"\x05")));
    }

    #[tokio::test]
    async fn versions_with_the_same_number_can_write_scores_differently() {
        use bedrock_protocol_rs::packet::{ScoreInfo, SetScorePacket, VersionedPacket};

        let removed_score = |protocol: i32, game_version: &str| {
            let connection = Connection::for_test();
            let game_version = game_version.to_owned();
            async move {
                let mut upstream = UpstreamSession::new(connection.await, protocol);
                upstream.update_codec(&game_version);
                assert_eq!(upstream.protocol_version(), protocol);
                let mut data = bytes::BytesMut::new();
                let packet = SetScorePacket::remove(vec![ScoreInfo::for_removal(1, "a".into(), 0)]);
                packet.serialize(&mut data, upstream.codec_version()).unwrap();
                data.len()
            }
        };
        let older = removed_score(2168, "1.26.43").await;
        assert_eq!(removed_score(2168, "1.26.44").await, older + 1);
        assert_eq!(removed_score(2169, "1.26.45").await, older);
        assert_eq!(removed_score(2259, "1.26.40").await, removed_score(2259, "1.26.70").await);
    }

    #[tokio::test]
    async fn packets_wait_for_the_game_only_once() {
        let mut upstream = UpstreamSession::new(Connection::for_test().await, 0);
        let (first, second) = (Bytes::from_static(b"\x05"), Bytes::from_static(b"\x06"));
        assert_eq!(upstream.queue_post_start_game_packet(first.clone()), None);
        assert_eq!(upstream.next_post_start_game_packet(), Some(first));
        assert_eq!(upstream.queue_post_start_game_packet(second.clone()), None);
        assert_eq!(upstream.next_post_start_game_packet(), Some(second.clone()));
        assert_eq!(upstream.next_post_start_game_packet(), None);
        assert_eq!(upstream.queue_post_start_game_packet(second.clone()), Some(second));
    }
}
