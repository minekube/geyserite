//! The connection to the Bedrock client
//!
//! Ported from: org/geysermc/geyser/session/UpstreamSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/UpstreamSession.java
//!
//! Packets are queued for a task that sends them, so sending never waits and keeps their order.

use std::collections::VecDeque;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::network::{Connection, DisconnectReason};
use bytes::Bytes;
use tokio::time::Instant;

use super::game_outcome_reporter::PlayerOutcome;
use super::outbox::{Outbox, Packet};
use super::protocol::is_supported;
use crate::session::waiting_budget::Share;

/// How long a client has to leave after it was told to. Like in Cloudburst's `BedrockPeer`.
const LEAVE_TIMEOUT: Duration = Duration::from_secs(10);

/// How much may wait for the game to start. Normally these are only the recipes that Geyser itself always sends, with
/// far less than 1 MiB. Those of the server come after the start.
const MAX_BEFORE_GAME: usize = 4 * 1024 * 1024;

/// The transport only gets more once it has no more than this to send. With much more it would keep it in memory.
const MAX_IN_TRANSPORT: usize = 128 * 1024;

/// What may be left uncompressed while a client is behind: a batch that still gets more, and a packet that was too
/// large for it
const MOST_NOT_STORED: usize = 256 * 1024;

/// With many players a share would get smaller than a chunk
const LEAST_SHARE: usize = 64 * 1024;

/// How much may wait for a client before its connection is given up, as in the transports. In Java it is 64 MiB.
const MAX_WAITING: usize = 16 * 1024 * 1024;

const ROOM_CHECK_INTERVAL: Duration = Duration::from_millis(10);

/// Why the client can't get more
enum NoRoom {
    TooSlow,
    Gone,
}

/// Waits until the transport can take more, and stores what comes meanwhile. Who has to leave gets what they can before
/// `leaves_at`.
async fn wait_for_room(
    outbox: &Outbox,
    connection: &Connection,
    closed: &AtomicBool,
    leaves_at: &mut Option<Instant>,
) -> Result<(), NoRoom> {
    while connection.unsent_bytes() > MAX_IN_TRANSPORT {
        outbox.store_waiting();
        if outbox.bytes() + connection.unsent_bytes() > MAX_WAITING {
            return Err(NoRoom::TooSlow);
        }
        if closed.load(Ordering::Acquire) {
            let leaves_at = leaves_at.get_or_insert_with(|| Instant::now() + LEAVE_TIMEOUT);
            if Instant::now() >= *leaves_at {
                return Err(NoRoom::Gone);
            }
        }
        if connection.is_closed() {
            return Err(NoRoom::Gone);
        }
        tokio::time::sleep(ROOM_CHECK_INTERVAL).await;
    }
    Ok(())
}

/// Sends the packets until the queue ends
async fn send_packets(
    outbox: Arc<Outbox>,
    connection: Arc<Connection>,
    closed: Arc<AtomicBool>,
    is_too_slow: Arc<AtomicBool>,
) {
    let mut in_a_row = false;
    let mut open = true;
    let mut leaves_at = None;
    while open {
        // Before a large packet is written, or everybody else with one would wait for this client
        if let Err(reason) = wait_for_room(&outbox, &connection, &closed, &mut leaves_at).await {
            is_too_slow.store(matches!(reason, NoRoom::TooSlow), Ordering::Release);
            leaves_at = Some(Instant::now());
            break;
        }
        let mut batch = outbox.next_batch(&mut in_a_row).await;
        if batch.is_lost {
            tracing::error!("What waited for a Bedrock client can't be read from the disk anymore");
            break;
        }
        open = !batch.is_last;
        // A large packet may have failed
        if !batch.parts.is_empty() {
            if let Err(error) = connection.send_framed_batch(std::mem::take(&mut batch.parts)).await {
                tracing::debug!("Failed to send {} packets to the Bedrock client: {error:?}", batch.taken);
                open = false;
            }
        }
        outbox.sent(&batch);
    }
    closed.store(true, Ordering::Release);
    outbox.clear();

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
    outbox: Arc<Outbox>,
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
    /// Whether that is because too much waited for the client
    is_too_slow: Arc<AtomicBool>,
    /// What to tell the external signaling service about this player, if it sent them
    outcome: Option<PlayerOutcome>,
}

impl UpstreamSession {
    /// The share is the part of the player of what may wait for all players
    pub(crate) fn new(connection: Connection, protocol_version: i32, share: Arc<Share>) -> Self {
        let address = connection.address();
        let connection = Arc::new(connection);
        let closed = Arc::new(AtomicBool::new(false));
        let outbox = Arc::new(Outbox::new(connection.max_batch_size(), share));
        let is_too_slow = Arc::new(AtomicBool::new(false));
        tokio::spawn(send_packets(outbox.clone(), connection.clone(), closed.clone(), is_too_slow.clone()));
        Self {
            connection,
            outbox,
            address,
            initialized: false,
            post_start_game_packets: Some(VecDeque::new()),
            before_game: 0,
            protocol_version,
            codec_version: None,
            closed,
            is_too_slow,
            outcome: None,
        }
    }

    /// Queues a packet with its id. Returns whether the connection is still open.
    pub fn send(&self, packet: Bytes) -> bool {
        self.queue(|outbox| outbox.push(Packet::Owned(packet)))
    }

    /// Like [`Self::send`], for a packet that is only borrowed
    pub(crate) fn send_borrowed(&self, packet: &[u8]) -> bool {
        self.queue(|outbox| outbox.push(Packet::Borrowed(packet)))
    }

    fn queue(&self, push: impl FnOnce(&Outbox)) -> bool {
        let is_open = !self.is_closed();
        if is_open {
            push(&self.outbox);
        }
        is_open
    }

    /// How many packets wait to be sent
    pub fn queued(&self) -> usize {
        self.outbox.packets()
    }

    /// How many bytes wait to be sent, here and in the transport
    pub fn unsent_bytes(&self) -> usize {
        self.outbox.bytes() + self.connection.unsent_bytes()
    }

    /// Whether so much has to be compressed for all players that nobody may translate ahead
    pub fn is_full(&self) -> bool {
        self.outbox.share().is_full()
    }

    /// Waits until everything is compressed that was sent, but not for a slow client or for anything unusual
    pub fn wait_until_compressed(&self) -> impl Future<Output = ()> + Send + 'static {
        const CHECK_INTERVAL: Duration = Duration::from_millis(1);
        const LONGEST: Duration = Duration::from_secs(1);

        let (outbox, connection) = (self.outbox.clone(), self.connection());
        let (closed, end) = (self.closed.clone(), Instant::now() + LONGEST);
        async move {
            while outbox.has_uncompressed()
                && connection.unsent_bytes() <= MAX_IN_TRANSPORT
                && !closed.load(Ordering::Acquire)
                && Instant::now() < end
            {
                tokio::time::sleep(CHECK_INTERVAL).await;
            }
        }
    }

    /// Waits while more has to be compressed for all players than the processor can keep up with, and this one
    /// has more of it than their share. Nobody waits for others who are slow, and nobody longer than this: what
    /// waits at the server can be a packet that it wants an answer to. Returns whether it had to wait.
    pub fn wait_for_share(&self, longest: Duration) -> impl Future<Output = bool> + Send + 'static {
        /// A chunk is compressed in a few milliseconds
        const CHECK_INTERVAL: Duration = Duration::from_millis(2);

        let (outbox, connection) = (self.outbox.clone(), self.connection());
        let (closed, end) = (self.closed.clone(), Instant::now() + longest);
        async move {
            // While the transport is full, what waits is compressed and stored without the client. Only the
            // last batch stays as it is until there is room.
            let least = || if connection.unsent_bytes() > MAX_IN_TRANSPORT { MOST_NOT_STORED } else { LEAST_SHARE };
            let mut waited = false;
            while outbox.share().has_too_much(least()) && !closed.load(Ordering::Acquire) && Instant::now() < end {
                waited = true;
                tokio::time::sleep(CHECK_INTERVAL).await;
            }
            waited
        }
    }

    /// Those of them that need memory
    pub fn unsent_bytes_in_memory(&self) -> usize {
        self.outbox.bytes_in_memory() + self.connection.unsent_bytes()
    }

    /// Why the connection ended, unless this side closed it
    pub fn disconnect_reason(&self) -> Option<DisconnectReason> {
        let is_too_slow = self.is_too_slow.load(Ordering::Acquire);
        is_too_slow.then_some(DisconnectReason::QueueTooLong).or_else(|| self.connection.disconnect_reason())
    }

    /// Queues a packet that the client gets in a batch of its own
    pub fn send_alone(&self, packet: Bytes) -> bool {
        self.queue(|outbox| outbox.push_alone(packet))
    }

    /// Queues a packet that needs a lot of memory. It is written when it is its turn.
    pub fn send_large(&self, write: impl FnOnce() -> Option<Bytes> + Send + 'static) -> bool {
        self.queue(|outbox| outbox.push_large(Box::new(write)))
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
            self.outbox.close();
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

/// What was sent still goes out
impl Drop for UpstreamSession {
    fn drop(&mut self) {
        self.outbox.close();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use bedrock_protocol_rs::network::{Listener, PacketCodec};

    use super::super::outbox::{noise as noise_of, share_for_test};
    use super::*;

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
        let upstream = UpstreamSession::new(Connection::for_test().await, 0, share_for_test());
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
        assert_eq!(written.load(Ordering::Relaxed), 0);
        assert!(upstream.unsent_bytes() > 1_000_000);
        // There is no file in tests
        assert_eq!(upstream.unsent_bytes_in_memory(), upstream.unsent_bytes());
        assert!(!upstream.is_closed());
    }

    #[tokio::test]
    async fn only_so_much_waits_for_a_client() {
        let upstream = stuck_client().await;
        let packet = noise_of(1, 1_000_000);
        for _ in 0..20 {
            assert!(upstream.send(packet.clone()));
        }
        let given_up = async {
            while !upstream.connection.is_closed() {
                tokio::time::sleep(ROOM_CHECK_INTERVAL).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(60), given_up).await.expect("it takes everything");
        assert!(upstream.is_closed());
        assert_eq!((upstream.queued(), upstream.disconnect_reason()), (0, Some(DisconnectReason::QueueTooLong)));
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
        let packet = |index: u32| noise_of(index.into(), [20, 9000, 70_000][index as usize % 3]);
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
        assert_eq!(upstream.outbox.bytes(), 0);
    }

    /// A client over RakNet, and what sends to it. The connection ends with the listener.
    async fn connected(mtu: u16) -> (Listener, rak_rs::Connection, UpstreamSession) {
        let mut listener = crate::session::listener_for_test().await;
        let client = rak_rs::Client { mtu_sizes: vec![mtu], ..Default::default() };
        let (client, connection) = tokio::join!(client.connect(listener.address()), listener.accept());
        (listener, client.unwrap(), UpstreamSession::new(connection.unwrap(), 0, share_for_test()))
    }

    /// The packets of the next batch, which is neither compressed nor encrypted
    async fn receive(client: &rak_rs::Connection) -> Vec<Bytes> {
        let batch = tokio::time::timeout(Duration::from_secs(20), client.recv()).await.unwrap().expect("disconnected");
        assert_eq!(batch[0], 0xfe);
        PacketCodec::uncompressed().decode_batch(batch.slice(1..)).unwrap()
    }

    #[tokio::test]
    async fn a_burst_becomes_several_batches() {
        let (_listener, client, upstream) = connected(576).await;
        let packets: Vec<_> = (0..32).map(|index| Bytes::from(vec![index; 40_000])).collect();
        for packet in &packets {
            assert!(upstream.send(packet.clone()));
        }
        let mut received = Vec::new();
        while received.len() < 32 {
            let batch = receive(&client).await;
            assert!(batch.len() <= 3, "{}", batch.len());
            received.extend(batch);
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
    async fn nothing_is_sent_after_it_was_closed() {
        let upstream = UpstreamSession::new(Connection::for_test().await, 0, share_for_test());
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
                let mut upstream = UpstreamSession::new(connection.await, protocol, share_for_test());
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
        let mut upstream = UpstreamSession::new(Connection::for_test().await, 0, share_for_test());
        let (first, second) = (Bytes::from_static(b"\x05"), Bytes::from_static(b"\x06"));
        assert_eq!(upstream.queue_post_start_game_packet(first.clone()), None);
        assert_eq!(upstream.next_post_start_game_packet(), Some(first));
        assert_eq!(upstream.queue_post_start_game_packet(second.clone()), None);
        assert_eq!(upstream.next_post_start_game_packet(), Some(second.clone()));
        assert_eq!(upstream.next_post_start_game_packet(), None);
        assert_eq!(upstream.queue_post_start_game_packet(second.clone()), Some(second));
    }
}
