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
use super::on_its_way::OnItsWay;
use super::outbox::{LargePacket, Outbox, Packet, LEAST_STORED_AT_END};
use super::protocol::is_supported;
use crate::session::waiting_budget::Share;

/// How long a client has to leave after it was told to. Like in Cloudburst's `BedrockPeer`.
const LEAVE_TIMEOUT: Duration = Duration::from_secs(10);

/// How much may wait for the game to start. Normally these are only the recipes that Geyser itself always sends, with
/// far less than 1 MiB. Those of the server come after the start.
const MAX_BEFORE_GAME: usize = 4 * 1024 * 1024;

/// The transport only gets more once it has no more than this to send. With much more it would keep it in memory.
const MAX_IN_TRANSPORT: usize = 128 * 1024;

/// If too much waits for all clients, this is the least that one can always have in the transport, with what is on its
/// way. A client who is 100 ms away still gets 300 KB a second, and usually twice of it.
const LEAST_IN_TRANSPORT: usize = 32 * 1024;

/// How much may be on its way to a client in addition, for the way there and back. RakNet itself has no limit that
/// matters: once a client was fast, it sends megabytes at once, also if the client got slow meanwhile.
fn may_be_on_its_way(round_trip: Duration) -> usize {
    /// Bytes per second. The whole world of a new player has about 3 MB.
    const FASTEST: f64 = 2_500_000.0;
    const LEAST: usize = 64 * 1024;
    const MOST: usize = 512 * 1024;
    ((round_trip.as_secs_f64() * FASTEST) as usize).clamp(LEAST, MOST)
}

/// Whether a client has to take something before the transport gets more for it
fn transport_is_full(outbox: &Outbox, connection: &Connection) -> bool {
    let unsent = connection.unsent_bytes();
    let with_sent = count_on_its_way(outbox, connection);
    unsent > MAX_IN_TRANSPORT || {
        let usually = MAX_IN_TRANSPORT + may_be_on_its_way(outbox.round_trip(connection.ping()));
        with_sent > outbox.on_its_way().may_have(outbox.share().may_wait(usually, LEAST_IN_TRANSPORT))
    }
}

/// Tells the limit for all clients what the transport has for this one, and returns it
fn count_on_its_way(outbox: &Outbox, connection: &Connection) -> usize {
    if connection.is_closed() || connection.disconnect_reason().is_some() {
        // Nobody confirms the rest anymore, and it is gone with the connection
        outbox.on_its_way().count(0, 0, Duration::ZERO);
        return 0;
    }
    // Before the others, or something that was sent meanwhile would seem to be confirmed
    let handed_over = connection.handed_over_bytes();
    let bytes = connection.unsent_bytes() + connection.unacknowledged_bytes();
    // Not the lowest ping: as long as the way takes longer, as much more is on its way at the same speed
    outbox.on_its_way().count(bytes, handed_over, connection.ping());
    bytes
}

/// Who has less doesn't wait for the processor. Everybody else only waits until what they have is compressed.
const LEAST_SHARE: usize = LEAST_STORED_AT_END;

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
    while transport_is_full(outbox, connection) {
        outbox.store_waiting().await;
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
            if let Err(error) = connection.send_framed_batch(std::mem::take(&mut batch.parts), batch.packets).await {
                tracing::debug!("Failed to send {} packets to the Bedrock client: {error:?}", batch.packets);
                open = false;
            }
            count_on_its_way(&outbox, &connection);
        }
        outbox.sent(&batch);
    }
    closed.store(true, Ordering::Release);
    outbox.clear();

    // The client closes the connection when it read why
    let left = async {
        while !connection.is_exhausted() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    let leaves_at = leaves_at.unwrap_or_else(|| Instant::now() + LEAVE_TIMEOUT);
    let _ = tokio::time::timeout_at(leaves_at, left).await;
    connection.close().await;
    count_on_its_way(&outbox, &connection);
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
        Self::among(connection, protocol_version, share, OnItsWay::of_all())
    }

    fn among(connection: Connection, protocol_version: i32, share: Arc<Share>, on_its_way: OnItsWay) -> Self {
        let address = connection.address();
        let connection = Arc::new(connection);
        let closed = Arc::new(AtomicBool::new(false));
        let outbox = Arc::new(Outbox::new(connection.max_batch_size(), share, on_its_way));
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

    /// Tells how much is on its way. Has to be called now and then, as it gets less without anything that is sent.
    pub(crate) fn count_on_its_way(&self) {
        count_on_its_way(&self.outbox, &self.connection);
    }

    /// How many packets wait to be sent
    pub fn queued(&self) -> usize {
        self.outbox.packets()
    }

    /// The number of the packet that was sent last. Large ones count when they are queued, too.
    pub fn last_packet(&self) -> u64 {
        self.outbox.gone() + self.outbox.packets() as u64
    }

    /// The number of the last packet that the transport has
    pub fn last_packet_gone(&self) -> u64 {
        self.outbox.gone()
    }

    /// How many bytes wait to be sent, here and in the transport
    pub fn unsent_bytes(&self) -> usize {
        self.outbox.bytes() + self.connection.unsent_bytes()
    }

    /// Whether the client gets more right away, so that it doesn't wait in memory here
    pub fn has_room(&self) -> bool {
        self.outbox.bytes() == 0 && !transport_is_full(&self.outbox, &self.connection())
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
                && !transport_is_full(&outbox, &connection)
                && !closed.load(Ordering::Acquire)
                && Instant::now() < end
            {
                tokio::time::sleep(CHECK_INTERVAL).await;
            }
        }
    }

    /// Waits while more has to be compressed for all players than the processor can keep up with, and this one
    /// has more of it than their share. Nobody waits for others who are slow, and nobody longer than this: what
    /// waits at the server can be a packet that it wants an answer to.
    pub fn wait_for_share(&self, longest: Duration) -> impl Future<Output = ()> + Send + 'static {
        /// A chunk is compressed in a few milliseconds
        const CHECK_INTERVAL: Duration = Duration::from_millis(2);

        let outbox = self.outbox.clone();
        let (closed, end) = (self.closed.clone(), Instant::now() + longest);
        async move {
            while outbox.share().has_too_much(LEAST_SHARE) && !closed.load(Ordering::Acquire) && Instant::now() < end {
                tokio::time::sleep(CHECK_INTERVAL).await;
            }
        }
    }

    /// Those of them that need memory
    pub fn unsent_bytes_in_memory(&self) -> usize {
        self.outbox.bytes_in_memory() + self.connection.unsent_bytes()
    }

    /// Those of them that wait compressed, in the memory or in a file
    pub fn stored_bytes(&self) -> usize {
        self.outbox.stored_bytes()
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
    pub fn send_large(&self, write: impl FnOnce() -> Option<LargePacket> + Send + 'static) -> bool {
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

    use super::super::on_its_way::Pool;
    use super::super::outbox::{noise as noise_of, share_for_test};
    use super::*;
    use crate::session::waiting_budget::{Budget, Place};
    use crate::test_allocator::is_alone;

    /// More than the transport should have
    fn noise(number: u8) -> Bytes {
        noise_of(number.into(), 300_001)
    }

    /// Everything reaches the client in the order it was sent, also what failed in between
    #[tokio::test]
    async fn a_client_gets_large_packets_in_order() {
        let (_listener, client, upstream) = connected(1400).await;
        for number in 0..6 {
            assert!(upstream.send_large(move || Some(noise(number * 2).into())));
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
        if !is_alone("network::upstream::tests::the_transport_gets_no_more_than_it_can_send") {
            return;
        }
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
        // There is no file here, unlike in other tests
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

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn everything_that_waited_arrives_in_order() {
        // This takes long on a busy machine, and nobody would answer the other side of the connection meanwhile
        let packets: Vec<_> = (0..300).map(|index| noise_of(index, [20, 9000, 70_000][index as usize % 3])).collect();
        let packet = |index: usize| packets[index].clone();
        let (_listener, client, upstream) = connected(1400).await;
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

    #[test]
    fn what_is_on_its_way_has_a_limit() {
        let may_be = |milliseconds| may_be_on_its_way(Duration::from_millis(milliseconds)) / 1024;
        assert_eq!([0, 20, 100, 200, 5000].map(may_be), [64, 64, 244, 488, 512]);
    }

    /// The ping of a client that is behind has the time in it that everything on its way needs
    #[tokio::test]
    async fn the_limit_does_not_raise_itself() {
        // With bytes per second and milliseconds, how long a packet needs after two minutes
        for (speed, away, most) in [(1_000_000, 20, 230), (250_000, 20, 850), (2_000_000, 100, 320)] {
            let upstream = UpstreamSession::new(Connection::for_test().await, 0, share_for_test());
            let mut ping = Duration::from_millis(away);
            for _ in 0..60 {
                let waits = MAX_IN_TRANSPORT + may_be_on_its_way(upstream.outbox.round_trip(ping));
                ping =
                    Duration::from_millis(away) + Duration::try_from_secs_f64(waits as f64 / f64::from(speed)).unwrap();
            }
            assert!(ping < Duration::from_millis(most), "{ping:?} with {speed} bytes per second");
            // Before anything is known, and when a client comes closer
            assert_eq!(upstream.outbox.round_trip(Duration::ZERO), Duration::from_millis(away));
            assert_eq!(upstream.outbox.round_trip(Duration::from_millis(1)), Duration::from_millis(1));
        }
    }

    /// The path that everything takes to a server, and whether what the client sends gets lost
    async fn path_to(server: SocketAddr) -> (SocketAddr, Arc<AtomicBool>) {
        let near = Arc::new(tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap());
        let far = Arc::new(tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap());
        far.connect(server).await.unwrap();
        let (address, is_lost) = (near.local_addr().unwrap(), Arc::new(AtomicBool::new(false)));
        let lost = is_lost.clone();
        tokio::spawn(async move {
            let (mut up, mut down) = ([0; 2048], [0; 2048]);
            let mut client = None;
            loop {
                tokio::select! {
                    Ok((size, from)) = near.recv_from(&mut up) => {
                        client = Some(from);
                        if !lost.load(Ordering::Relaxed) {
                            let _ = far.send(&up[..size]).await;
                        }
                    }
                    Ok(size) = far.recv(&mut down) => {
                        let _ = near.send_to(&down[..size], client.unwrap()).await;
                    }
                }
            }
        });
        (address, is_lost)
    }

    /// Others have so much on their way that this client only gets more once it confirms something
    #[tokio::test]
    async fn a_client_gets_on_while_too_much_is_on_its_way_to_others() {
        let pool: &Pool = Box::leak(Box::new(Pool::new(Some(60 << 20))));
        let others: Vec<_> = (0..99).map(|_| OnItsWay::of(pool)).collect();
        others.iter().for_each(|other| other.count(100_000, 100_000, Duration::ZERO));
        let mut listener = crate::session::listener_for_test().await;
        let (address, is_lost) = path_to(listener.address()).await;
        let client = rak_rs::Client { mtu_sizes: vec![1400], ..Default::default() };
        let (client, connection) = tokio::join!(client.connect(address), listener.accept());
        let client = client.unwrap();
        let upstream = UpstreamSession::among(connection.unwrap(), 0, share_for_test(), OnItsWay::of(pool));

        const PACKET: usize = 20_000;
        is_lost.store(true, Ordering::Relaxed);
        (0..50).for_each(|number| assert!(upstream.send(noise_of(number, PACKET))));
        tokio::time::sleep(Duration::from_secs(1)).await;
        let connection = upstream.connection();
        let on_its_way = connection.unsent_bytes() + connection.unacknowledged_bytes();
        assert!((PACKET..5 * PACKET).contains(&on_its_way), "{on_its_way}");
        assert!(upstream.queued() > 40 && !upstream.is_closed());
        is_lost.store(false, Ordering::Relaxed);
        let mut received = 0;
        while received < 50 {
            for packet in receive(&client).await {
                assert!(packet == noise_of(received, PACKET), "{received}");
                received += 1;
            }
        }
        // It confirmed everything, and it isn't slower afterwards
        assert!(connection.handed_over_bytes() > 50 * PACKET as u64);

        // What it doesn't confirm counts, but only as long as it is there
        let of_others = 99 * 100_000;
        is_lost.store(true, Ordering::Relaxed);
        assert!(upstream.send(noise_of(1, PACKET)));
        tokio::time::sleep(Duration::from_millis(500)).await;
        upstream.count_on_its_way();
        assert!(pool.bytes() >= of_others + PACKET);
        connection.close().await;
        upstream.count_on_its_way();
        assert_eq!(pool.bytes(), of_others);
    }

    /// Too much waits for others, so this client only ever has little on its way to it
    #[tokio::test]
    async fn a_client_gets_on_with_a_full_budget() {
        let budget: &Budget = Box::leak(Box::new(Budget::new(Some(64 << 20))));
        let others: Vec<_> = (0..400).map(|_| budget.share()).collect();
        others.iter().for_each(|other| other.set(Place::Transport, 1 << 20));
        let share = Arc::new(budget.share());
        assert_eq!(share.may_wait(MAX_IN_TRANSPORT, LEAST_IN_TRANSPORT), LEAST_IN_TRANSPORT);

        let mut listener = crate::session::listener_for_test().await;
        let (address, is_lost) = path_to(listener.address()).await;
        let client = rak_rs::Client { mtu_sizes: vec![1400], ..Default::default() };
        let (client, connection) = tokio::join!(client.connect(address), listener.accept());
        let (client, upstream) = (client.unwrap(), UpstreamSession::new(connection.unwrap(), 0, share));

        // Each is larger than what may be on its way
        for number in 0..10 {
            assert!(upstream.send(noise_of(number, 3 * LEAST_IN_TRANSPORT)));
        }
        for number in 0..10 {
            if number == 3 {
                // It answers nothing for a while
                is_lost.store(true, Ordering::Relaxed);
                tokio::time::sleep(Duration::from_secs(2)).await;
                let connection = upstream.connection();
                let on_its_way = connection.unsent_bytes() + connection.unacknowledged_bytes();
                assert!(on_its_way < 6 * LEAST_IN_TRANSPORT, "{on_its_way}");
                assert!(upstream.queued() > 0 && !upstream.is_closed());
                is_lost.store(false, Ordering::Relaxed);
            }
            assert!(receive(&client).await == [noise_of(number, 3 * LEAST_IN_TRANSPORT)], "{number}");
        }
    }

    /// The packets of the next batch, which is neither compressed nor encrypted
    async fn receive(client: &rak_rs::Connection) -> Vec<Bytes> {
        let batch = tokio::time::timeout(Duration::from_secs(60), client.recv()).await.unwrap();
        let batch = batch.unwrap_or_else(|| panic!("disconnected: {:?}", client.disconnect_reason()));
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
