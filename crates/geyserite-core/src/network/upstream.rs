//! The connection to the Bedrock client
//!
//! Ported from: org/geysermc/geyser/session/UpstreamSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/UpstreamSession.java
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/netty/codec/batch/BedrockBatchEncoder.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-connection/src/main/java/org/cloudburstmc/protocol/bedrock/netty/codec/batch/BedrockBatchEncoder.java
//!
//! Packets are queued for a task that sends them, so sending never waits and keeps their order.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::network::{size_in_batch, Connection};
use bytes::Bytes;
use small_queue::{Receiver, Sender};
use tokio::sync::{Semaphore, SemaphorePermit};
use tokio::time::Instant;

use super::client_queue::{ClientQueue, Packed, Queued};
use super::game_outcome_reporter::PlayerOutcome;
use super::protocol::is_supported;

/// How long the first packet of a batch waits for others. Like in Cloudburst's `BedrockPeer`.
const FLUSH_DELAY: Duration = Duration::from_millis(1);

/// How long a client has to leave after it was told to. Like in Cloudburst's `BedrockPeer`.
const LEAVE_TIMEOUT: Duration = Duration::from_secs(10);

/// How much may wait for the game to start. Normally these are only the recipes that Geyser itself always sends, with
/// far less than 1 MiB. Those of the server come after the start.
const MAX_BEFORE_GAME: usize = 4 * 1024 * 1024;

/// The transport only gets more once it has no more than this to send. With much more it would keep it in memory.
const MAX_IN_TRANSPORT: usize = 128 * 1024;

/// How much may wait for a client before its connection is given up, as in the transports. In Java it is 64 MiB.
const MAX_WAITING: usize = 16 * 1024 * 1024;

const ROOM_CHECK_INTERVAL: Duration = Duration::from_millis(10);

/// How many large packets exist at a time in the whole process. Each only exists until it is
/// compressed, which never waits for a client.
static LARGE_PACKETS: Semaphore = Semaphore::const_new(2);

/// Writes a packet. Nothing if that fails.
type WriteLarge = Box<dyn FnOnce() -> Option<Bytes> + Send>;

pub(super) enum Outgoing {
    Packet(Bytes),
    /// A packet that must not share its batch
    Alone(Bytes),
    /// Packets that waited too long
    Packed(Packed),
    /// A packet that needs a lot of memory, so it isn't written yet
    Large(WriteLarge),
    Close,
}

/// Packets that go out together
#[derive(Default)]
struct Batch {
    packets: Vec<Bytes>,
    /// How many were taken out of the queue, and how many bytes they counted there
    taken: usize,
    taken_bytes: usize,
    /// Held as long as there is a large packet
    large: Option<SemaphorePermit<'static>>,
}

impl Batch {
    fn push(&mut self, packet: Bytes) {
        self.taken += 1;
        self.taken_bytes += packet.len();
        self.packets.push(packet);
    }
}

/// Takes the next packets that go out as one batch, which is everything that is there after a moment, up to
/// `max_size` bytes. Returns them with what comes after them, if it was read already. Without any the queue
/// ended.
///
/// A large packet starts a new batch, so that nothing before it has to wait for it.
async fn next_batch(
    first: Option<Outgoing>,
    outgoing: &mut ClientQueue,
    max_size: usize,
) -> (Batch, Option<Outgoing>) {
    let mut batch = Batch::default();
    let mut size = 0;
    let mut next = match first {
        None => {
            let first = outgoing.recv().await;
            if matches!(first, Some(Outgoing::Packet(_))) {
                tokio::time::sleep(FLUSH_DELAY).await;
            }
            first
        }
        // It already waited together with the batch before
        first => first,
    };
    match next {
        Some(Outgoing::Alone(packet)) => {
            batch.push(packet);
            return (batch, None);
        }
        Some(Outgoing::Large(write)) => {
            batch.large = LARGE_PACKETS.acquire().await.ok();
            batch.packets.extend(write());
            batch.taken = 1;
            size = batch.packets.iter().map(size_in_batch).sum();
            next = outgoing.try_recv();
        }
        _ => {}
    }
    while let Some(Outgoing::Packet(packet)) = next {
        size += size_in_batch(&packet);
        if !batch.packets.is_empty() && size > max_size {
            return (batch, Some(Outgoing::Packet(packet)));
        }
        batch.push(packet);
        next = outgoing.try_recv();
    }
    (batch, next)
}

/// Waits until the transport can take more, and stores what comes meanwhile. Returns whether the client can still get
/// something. Who has to leave gets what they can before `leaves_at`.
async fn wait_for_room(
    outgoing: &mut ClientQueue,
    connection: &Connection,
    closed: &AtomicBool,
    queued: &Queued,
    leaves_at: &mut Option<Instant>,
) -> bool {
    while connection.unsent_bytes() > MAX_IN_TRANSPORT {
        outgoing.store_waiting();
        if queued.bytes.load(Ordering::Relaxed) + connection.unsent_bytes() > MAX_WAITING {
            tracing::debug!("A Bedrock client is too slow for everything that waits for it");
            return false;
        }
        if closed.load(Ordering::Acquire) {
            let leaves_at = leaves_at.get_or_insert_with(|| Instant::now() + LEAVE_TIMEOUT);
            if Instant::now() >= *leaves_at {
                return false;
            }
        }
        if connection.is_closed() {
            return false;
        }
        tokio::time::sleep(ROOM_CHECK_INTERVAL).await;
    }
    true
}

/// Sends the packets until the queue ends
async fn send_packets(
    outgoing: Receiver<Outgoing>,
    connection: Arc<Connection>,
    closed: Arc<AtomicBool>,
    queued: Arc<Queued>,
) {
    let max_size = connection.max_batch_size();
    let mut outgoing = ClientQueue::new(outgoing, queued.clone());
    let mut open = true;
    let mut next = None;
    let mut leaves_at = None;
    while open {
        // Before a large packet is written, or everybody else with one would wait for this client
        if !wait_for_room(&mut outgoing, &connection, &closed, &queued, &mut leaves_at).await {
            leaves_at = Some(Instant::now());
            break;
        }
        let batch;
        // Normally as large as in Java, but one could take much more of what waited than the transport should have
        let max_size = if outgoing.has_waiting() { max_size.min(MAX_IN_TRANSPORT) } else { max_size };
        (batch, next) = next_batch(next, &mut outgoing, max_size).await;
        open = !matches!(next, Some(Outgoing::Close)) && batch.taken > 0;
        if outgoing.is_broken() {
            tracing::error!("What waited for a Bedrock client can't be read from the disk anymore");
            open = false;
        }
        // A large packet may have failed
        if !batch.packets.is_empty() {
            if let Err(error) = connection.send_raw_batch(&batch.packets).await {
                tracing::debug!("Failed to send {} packets to the Bedrock client: {error:?}", batch.packets.len());
                open = false;
            }
        }
        queued.packets.fetch_sub(batch.taken, Ordering::Relaxed);
        queued.bytes.fetch_sub(batch.taken_bytes, Ordering::Relaxed);
    }
    closed.store(true, Ordering::Release);
    drop(outgoing);
    queued.clear();

    // The client closes the connection when it read why
    let left = async {
        while !connection.is_closed_async().await {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    let leaves_at = leaves_at.unwrap_or_else(|| Instant::now() + LEAVE_TIMEOUT);
    let _ = tokio::time::timeout_at(leaves_at, left).await;
    connection.close().await;
}

pub struct UpstreamSession {
    connection: Arc<Connection>,
    outgoing: Sender<Outgoing>,
    queued: Arc<Queued>,
    address: SocketAddr,
    /// Whether the client loaded the world
    initialized: bool,
    /// Packets the client only understands once it knows the game. `None` as soon as it does.
    post_start_game_packets: Option<VecDeque<Bytes>>,
    /// The bytes that were queued there
    before_game: usize,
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
        let (outgoing, packets) = small_queue::unbounded();
        let queued = Arc::<Queued>::default();
        tokio::spawn(send_packets(packets, connection.clone(), closed.clone(), queued.clone()));
        Self {
            connection,
            outgoing,
            queued,
            address,
            initialized: false,
            post_start_game_packets: Some(VecDeque::new()),
            before_game: 0,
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
        if let Outgoing::Packet(packet) | Outgoing::Alone(packet) = &packet {
            self.queued.bytes.fetch_add(packet.len(), Ordering::Relaxed);
        }
        self.queued.packets.fetch_add(1, Ordering::Relaxed);
        self.outgoing.send(packet).is_ok()
    }

    /// How many packets wait to be sent
    pub fn queued(&self) -> usize {
        self.queued.packets.load(Ordering::Relaxed)
    }

    /// How many bytes wait to be sent, here and in the transport
    pub fn unsent_bytes(&self) -> usize {
        self.queued.bytes.load(Ordering::Relaxed) + self.connection.unsent_bytes()
    }

    /// Those of them that need memory
    pub fn unsent_bytes_in_memory(&self) -> usize {
        self.queued.bytes_in_memory() + self.connection.unsent_bytes()
    }

    /// Queues a packet that the client gets in a batch of its own
    pub fn send_alone(&self, packet: Bytes) -> bool {
        self.queue(Outgoing::Alone(packet))
    }

    /// Queues a packet that needs a lot of memory. It is written when it is its turn.
    pub fn send_large(&self, write: impl FnOnce() -> Option<Bytes> + Send + 'static) -> bool {
        self.queue(Outgoing::Large(Box::new(write)))
    }

    /// Whether more waits for the game to start than any server needs
    pub fn has_too_much_before_game(&self) -> bool {
        self.before_game > MAX_BEFORE_GAME
    }

    /// Queues a packet for when the client knows the game. Gives it back if it does already.
    pub fn queue_post_start_game_packet(&mut self, packet: Bytes) -> Option<Bytes> {
        match &mut self.post_start_game_packets {
            Some(queue) => {
                // Tiny packets would cost nothing without the constant
                self.before_game += packet.len() + 64;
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
            self.before_game = 0;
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
    use bedrock_protocol_rs::network::{Listener, PacketCodec};

    use super::super::client_queue::noise as noise_of;
    use super::*;

    fn queue() -> (Sender<Outgoing>, ClientQueue) {
        let (sender, outgoing) = small_queue::unbounded();
        (sender, ClientQueue::new(outgoing, Arc::default()))
    }

    #[tokio::test]
    async fn some_packets_get_a_batch_of_their_own() {
        let (sender, mut outgoing) = queue();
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
    async fn batches(first: Option<Outgoing>, outgoing: &mut ClientQueue) -> Vec<Vec<Bytes>> {
        let mut batches = Vec::new();
        let mut next = first;
        while !matches!(next, Some(Outgoing::Close)) {
            let batch;
            (batch, next) = next_batch(next, outgoing, 1000).await;
            batches.push(batch.packets);
        }
        batches
    }

    #[tokio::test]
    async fn large_packets_are_written_in_their_turn() {
        let (sender, mut outgoing) = queue();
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
        let (first, next) = next_batch(None, &mut outgoing, 1000).await;
        assert_eq!(first.packets, [packet(b"1")]);
        assert_eq!(written.load(Ordering::Relaxed), 0);
        let (second, next) = next_batch(next, &mut outgoing, 1000).await;
        assert_eq!(second.packets, [packet(b"2"), packet(b"3")]);
        assert_eq!((second.taken, second.taken_bytes), (2, 1));
        assert!(second.large.is_some());
        assert_eq!(written.load(Ordering::Relaxed), 1);
        assert_eq!(batches(next, &mut outgoing).await, [vec![packet(b"4")], vec![], vec![packet(b"5")], vec![]]);
        assert_eq!(written.load(Ordering::Relaxed), 3);
    }

    /// More than the transport should have
    fn noise(number: u8) -> Bytes {
        noise_of(number.into(), 300_001)
    }

    /// Everything reaches the client in the order it was sent, also what failed in between
    #[tokio::test]
    async fn a_client_gets_large_packets_in_order() {
        let (_listener, client, upstream) = connected(1400).await;
        for number in 0..6 {
            assert!(upstream.send_large(move || Some(noise(number * 2))));
            assert!(upstream.send_large(|| None));
            assert!(upstream.send(Bytes::copy_from_slice(&[number * 2 + 1])));
        }
        assert_eq!(upstream.queued(), 18);
        let mut received = Vec::new();
        while received.len() < 12 {
            received.extend(receive(&client).await);
        }
        for (number, packet) in (0..12).zip(received) {
            assert_eq!(packet, if number % 2 == 0 { noise(number) } else { Bytes::copy_from_slice(&[number]) });
        }
        sent(&upstream).await;
        assert_eq!(upstream.unsent_bytes(), 0);
    }

    /// Waits until nothing is in the queue
    async fn sent(upstream: &UpstreamSession) {
        let sent = async {
            while upstream.queued() > 0 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(5), sent).await.expect("it still waits");
    }

    /// Nobody answers, so the transport has more than it should
    async fn stuck_client() -> UpstreamSession {
        let upstream = UpstreamSession::new(Connection::for_test().await, 0);
        assert!(upstream.send(noise(0)));
        sent(&upstream).await;
        upstream
    }

    #[tokio::test]
    async fn the_transport_gets_no_more_than_it_can_send() {
        let upstream = stuck_client().await;
        let in_transport = upstream.connection.unsent_bytes();
        let written = Arc::new(AtomicUsize::new(0));
        for number in 0..10 {
            let written = written.clone();
            assert!(upstream.send(noise(number)));
            assert!(upstream.send_large(move || {
                written.fetch_add(1, Ordering::Relaxed);
                None
            }));
        }
        tokio::time::sleep(ROOM_CHECK_INTERVAL * 10).await;
        assert_eq!(upstream.queued(), 20);
        // Some of it may be on its way now
        assert!(upstream.connection.unsent_bytes() <= in_transport);
        // Nobody else has to wait with their large packets for this client
        assert_eq!((written.load(Ordering::Relaxed), LARGE_PACKETS.available_permits() > 0), (0, true));
        assert!(upstream.unsent_bytes() > 1_000_000);
        // There is no file in tests
        assert_eq!(upstream.unsent_bytes_in_memory(), upstream.unsent_bytes());
        assert!(!upstream.is_closed());
    }

    #[tokio::test]
    async fn only_so_much_waits_for_a_client() {
        let upstream = stuck_client().await;
        for number in 0..100 {
            upstream.send(noise(number));
        }
        let given_up = async {
            while !upstream.connection.is_closed() {
                tokio::time::sleep(ROOM_CHECK_INTERVAL).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(10), given_up).await.expect("it takes everything");
        assert!(upstream.is_closed());
        assert_eq!(upstream.queued(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn who_has_to_leave_only_has_some_time_for_the_rest() {
        let upstream = stuck_client().await;
        assert!(upstream.send(noise(1)));
        let start = Instant::now();
        assert!(upstream.close());
        while upstream.queued() > 0 {
            tokio::time::sleep(ROOM_CHECK_INTERVAL).await;
        }
        assert!((LEAVE_TIMEOUT..LEAVE_TIMEOUT * 2).contains(&start.elapsed()), "{:?}", start.elapsed());
    }

    #[tokio::test]
    async fn everything_that_waited_arrives_in_order() {
        let (_listener, client, upstream) = connected(1400).await;
        let packet = |index: u32| noise(index as u8).slice(..[20, 9000, 70_000][index as usize % 3]);
        for index in 0..300 {
            assert!(upstream.send(packet(index)));
            if index == 6 {
                // More than one batch, so that the rest has to wait
                sent(&upstream).await;
            }
        }
        let mut most = 0;
        let mut received = 0;
        while received < 300 {
            for next in receive(&client).await {
                assert!(next == packet(received), "{received}");
                received += 1;
            }
            most = most.max(upstream.connection.unsent_bytes());
        }
        assert!(most < 500_000, "{most}");
        sent(&upstream).await;
        assert_eq!(upstream.queued.bytes.load(Ordering::Relaxed), 0);
    }

    /// A client over RakNet, and what sends to it. The connection ends with the listener.
    async fn connected(mtu: u16) -> (Listener, rak_rs::Connection, UpstreamSession) {
        let mut listener = crate::session::listener_for_test().await;
        let client = rak_rs::Client { mtu_sizes: vec![mtu], ..Default::default() };
        let (client, connection) = tokio::join!(client.connect(listener.address()), listener.accept());
        (listener, client.unwrap(), UpstreamSession::new(connection.unwrap(), 0))
    }

    /// The packets of the next batch, which is neither compressed nor encrypted
    async fn receive(client: &rak_rs::Connection) -> Vec<Bytes> {
        let batch = tokio::time::timeout(Duration::from_secs(20), client.recv()).await.unwrap().expect("disconnected");
        assert_eq!(batch[0], 0xfe);
        PacketCodec::uncompressed().decode_batch(batch.slice(1..)).unwrap()
    }

    #[tokio::test]
    async fn a_batch_never_gets_too_large_for_the_client() {
        let (_listener, client, upstream) = connected(576).await;
        let packets: Vec<_> = (0..32).map(|index| Bytes::from(vec![index; 40_000])).collect();
        for packet in &packets {
            assert!(upstream.send(packet.clone()));
        }
        // As many as fit into 2048 parts of a message, less a 64th
        let mut received = receive(&client).await;
        assert_eq!(received.len(), 26);
        while received.len() < 32 {
            received.extend(receive(&client).await);
        }
        assert!(received == packets);
        assert!(!upstream.is_closed());
    }

    #[tokio::test]
    async fn many_small_packets_are_one_batch() {
        let (_listener, client, upstream) = connected(1400).await;
        let packets: Vec<_> = (0..1000u16).map(|index| Bytes::from(index.to_be_bytes().to_vec())).collect();
        for packet in &packets {
            assert!(upstream.send(packet.clone()));
        }
        assert_eq!(receive(&client).await, packets);
    }

    #[tokio::test]
    async fn a_batch_has_only_so_many_bytes_but_any_packet_goes_out() {
        let (sender, mut outgoing) = queue();
        // With their lengths, 1 + 99 + 2 + 198 are exactly 300 bytes
        for size in [99, 198, 1, 5000, 1] {
            sender.send(Outgoing::Packet(vec![0; size].into())).ok().unwrap();
        }
        let mut sizes = Vec::new();
        let mut next = None;
        for _ in 0..4 {
            let batch;
            (batch, next) = next_batch(next, &mut outgoing, 300).await;
            sizes.push(batch.packets.iter().map(Bytes::len).collect::<Vec<_>>());
        }
        assert_eq!(sizes, [vec![99, 198], vec![1], vec![5000], vec![1]]);
    }

    #[tokio::test]
    async fn packets_sent_shortly_after_each_other_share_a_batch() {
        let (sender, mut outgoing) = queue();
        let send = |packet| sender.send(Outgoing::Packet(Bytes::from_static(packet))).ok().unwrap();
        send(b"1");
        let (batch, _) = tokio::join!(next_batch(None, &mut outgoing, 1000), async { send(b"2") });
        assert_eq!(batch.0.packets, [&b"1"[..], b"2"]);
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
