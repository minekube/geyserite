//! Makes the Java server wait for a slow client, as it does for a slow Java client
//!
//! Batches of chunks are answered once the client has most of them. A server may send without waiting for
//! that, so nothing more is read from it either while far too much waits.
//!
//! No Java counterpart: in Java everything the server sends then waits in memory.

use std::time::{Duration, Instant};

use super::waiting_budget::Place;
use super::GeyserSession;

/// How much may wait for the client before the server gets no answer
const MAX_UNSENT: usize = 256 * 1024;

/// How much may wait for the client before nothing is read from the server, until half of it is gone
const MAX_UNSENT_TO_READ: usize = 4 * 1024 * 1024;

/// What may wait in memory for each client, however much waits for the others
const ALWAYS_ALLOWED: usize = 64 * 1024;

/// How far behind the server we may be because of that. What waits there can be a keep alive packet, and servers
/// send away who doesn't answer it in time. That of Mojang waits for 15 seconds. Paper sends one every second, and
/// waits for 30 seconds.
const LONGEST_PAUSE: Duration = Duration::from_secs(10);

const ROOM_CHECK_INTERVAL: Duration = Duration::from_millis(10);

/// A client that takes nothing still gets a batch this often, as a server may send away who never answers
const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// The vanilla client calculates how many chunks it can handle, but Java sends an arbitrary value
const CHUNKS_PER_TICK: f32 = 20.0;

#[derive(Default)]
pub(super) struct ChunkBatches {
    unanswered: usize,
    /// When the one before was answered, or the first one came
    since: Option<Instant>,
}

impl ChunkBatches {
    fn finished(&mut self, now: Instant) {
        if self.unanswered == 0 {
            self.since = Some(now);
        }
        self.unanswered += 1;
    }

    /// Whether to answer one now
    fn next(&mut self, unsent: impl FnOnce() -> usize, now: Instant) -> bool {
        if self.unanswered == 0 {
            return false;
        }
        let waited = self.since.map_or(LONGEST_WAIT, |since| now.saturating_duration_since(since));
        if waited < LONGEST_WAIT && unsent() >= MAX_UNSENT {
            return false;
        }
        self.unanswered -= 1;
        self.since = Some(now);
        true
    }
}

/// Whether nothing may be read from the server, as more than `most` waits. We are so far behind the server.
pub(super) fn reading_waits(waits_already: bool, unsent: usize, most: usize, behind: Duration) -> bool {
    unsent > if waits_already { most / 2 } else { most } && behind < LONGEST_PAUSE
}

impl GeyserSession {
    /// All chunks of a batch were translated
    pub fn chunk_batch_finished(&self) {
        self.chunk_batches.lock().finished(Instant::now());
        self.answer_chunk_batch();
    }

    /// Called every tick, and when a batch is there
    pub(super) fn answer_chunk_batch(&self) {
        let unsent = || self.upstream().read().unsent_bytes();
        if self.chunk_batches.lock().next(unsent, Instant::now()) {
            self.send_chunk_batch_received(CHUNKS_PER_TICK);
        }
    }

    /// Waits while too much waits for the client, but not forever. `caught_up` is when nothing waited at
    /// the server. Returns whether it had to wait.
    pub(super) async fn wait_for_client(&self, caught_up: Instant) -> bool {
        // With Erosion a task may wait for the next packet of the server
        if self.erosion().is_active() {
            return false;
        }
        let mut waits = false;
        let has_to_wait = |waits, behind| {
            let unsent = self.upstream().read().unsent_bytes();
            if reading_waits(waits, unsent, MAX_UNSENT_TO_READ, behind) {
                return true;
            }
            // With so little nobody waits because of the others, and this is asked for every packet
            if unsent <= ALWAYS_ALLOWED / 2 {
                return false;
            }
            // The share is only about the memory
            let in_memory = self.count_what_waits();
            let most = self.event_loop().share().may_wait(MAX_UNSENT_TO_READ, ALWAYS_ALLOWED);
            reading_waits(waits, in_memory, most, behind)
        };
        while !self.is_closed() && has_to_wait(waits, caught_up.elapsed()) {
            waits = true;
            tokio::time::sleep(ROOM_CHECK_INTERVAL).await;
        }
        waits
    }

    /// Tells the budget what waits for the client and the server, besides what the outbox tells itself. Returns how
    /// much of that is for the client. Called every tick, as neither of them has to do anything for it to change.
    pub(crate) fn count_what_waits(&self) -> usize {
        let share = self.event_loop().share();
        let (unsent, unread, unacknowledged) = {
            let upstream = self.upstream().read();
            let connection = upstream.connection();
            (upstream.unsent_bytes_in_memory(), connection.unread_bytes(), connection.unacknowledged_bytes())
        };
        let for_client = unsent.saturating_sub(share.bytes(Place::Uncompressed));
        // What is on its way needs memory as well, but no server waits for that. Its client may just be far away.
        share.set(Place::Transport, for_client.saturating_sub(share.bytes(Place::Stored)) + unacknowledged);
        let for_server = self.downstream().read().as_ref().map_or(0, |downstream| downstream.queued_bytes());
        share.set(Place::ToServer, for_server + unread);
        for_client
    }

    /// The next server knows nothing of the batches of this one
    pub fn forget_chunk_batches(&self) {
        *self.chunk_batches.lock() = ChunkBatches::default();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use bedrock_protocol_rs::network::Listener;
    use rak_rs::Client;

    use super::super::listener_for_test;
    use super::*;
    use crate::network::outbox::noise;
    use crate::network::downstream::CaughtUp;

    #[test]
    fn batches_wait_for_the_client_but_not_forever() {
        let start = Instant::now();
        let after = |milliseconds| start + Duration::from_millis(milliseconds);
        let mut batches = ChunkBatches::default();
        assert!(!batches.next(|| 0, start));
        for _ in 0..4 {
            batches.finished(start);
        }
        assert!(batches.next(|| MAX_UNSENT - 1, start));
        assert!(!batches.next(|| MAX_UNSENT, after(4999)));
        // One at a time
        assert!(batches.next(|| MAX_UNSENT, after(5000)));
        assert!(!batches.next(|| MAX_UNSENT, after(9999)));
        assert!(batches.next(|| 0, after(9999)));
        assert!(batches.next(|| 0, after(9999)));
        assert!(!batches.next(|| 0, after(99_999)));
        // The time before it doesn't count
        batches.finished(after(99_999));
        assert!(!batches.next(|| MAX_UNSENT, after(99_999)));
    }

    const CHUNK: usize = 14_500;

    /// Does what the server of Mojang does: a batch each tick, but only so many without an answer
    struct Server {
        chunks: usize,
        sent: usize,
        unanswered: usize,
        most_unanswered: usize,
    }

    impl Server {
        fn with_chunks(chunks: usize) -> Self {
            Self { chunks, sent: 0, unanswered: 0, most_unanswered: 1 }
        }

        fn tick(&mut self, session: &GeyserSession) {
            let answers = std::mem::take(&mut *session.sent_java_packets.lock()).len();
            self.unanswered -= answers;
            if answers > 0 {
                self.most_unanswered = 10;
            }
            if self.sent == self.chunks || self.unanswered == self.most_unanswered {
                return;
            }
            // It starts with fewer, until it knows what we want
            let batch = if self.most_unanswered == 1 { 9 } else { CHUNKS_PER_TICK as usize };
            for _ in 0..batch.min(self.chunks - self.sent) {
                assert!(session.upstream().read().send(noise(self.sent as u64, CHUNK)));
                self.sent += 1;
            }
            self.unanswered += 1;
            session.chunk_batch_finished();
        }
    }

    async fn joined() -> (Listener, rak_rs::Connection, GeyserSession) {
        let mut listener = listener_for_test().await;
        let client = Client::default();
        let (client, connection) = tokio::join!(client.connect(listener.address()), listener.accept());
        let session = GeyserSession::on_connection_for_test(connection.unwrap());
        (listener, client.unwrap(), session)
    }

    /// How many more a server can send because its batches are answered after [`LONGEST_WAIT`] in any case. On a busy
    /// machine a test can take that long.
    fn most_late_chunks(start: Instant) -> usize {
        start.elapsed().as_secs() as usize / LONGEST_WAIT.as_secs() as usize * CHUNKS_PER_TICK as usize
    }

    #[tokio::test]
    async fn a_client_gets_all_chunks_and_every_batch_is_answered() {
        let (_listener, client, session) = joined().await;
        let mut server = Server::with_chunks(600);
        let start = Instant::now();
        let mut arrived = 0;
        let mut most_unsent = 0;
        while arrived < 600 * CHUNK {
            server.tick(&session);
            session.answer_chunk_batch();
            most_unsent = most_unsent.max(session.upstream().read().unsent_bytes());
            while let Ok(message) = tokio::time::timeout(Duration::from_millis(5), client.recv()).await {
                arrived += message.expect("disconnected").len();
            }
        }
        for _ in 0..10 {
            session.answer_chunk_batch();
            server.tick(&session);
        }
        assert_eq!((server.sent, server.unanswered), (600, 0));
        // An answer brings no more than all chunks that may be unanswered. What moves from our queue to that of the
        // transport is in both for a moment. That was 3.3 MB on a busy machine.
        let chunks = 200 + most_late_chunks(start);
        assert!(most_unsent < 2 * (chunks * CHUNK + MAX_UNSENT), "{most_unsent} with {chunks} chunks");
    }

    /// A server that sends chunks for some seconds, and a keep alive packet every second, over a connection that
    /// takes so long there and back. Returns how long the last answer took.
    fn latest_answer(chunks: usize, client: usize, round_trip: Duration) -> Duration {
        const STEP: Duration = Duration::from_millis(5);
        const PIECE: usize = 4 * 1024 * 1024 / 200;
        // What fits into the buffers of the system, which grow with the distance
        let window = (256 * 1024).max(8 * 1024 * round_trip.as_millis() as usize);
        let start = Instant::now();
        // What waits at the server with when it was sent, and whether it is a keep alive packet instead
        let mut waiting = VecDeque::new();
        // What is on the way or arrived, with when it does
        let mut arriving = VecDeque::new();
        // When the server hears that there is room for another piece
        let mut room: VecDeque<_> = (0..window / PIECE).map(|_| start).collect();
        let mut caught_up = CaughtUp::new(start);
        let (mut unsent, mut left, mut waits, mut latest) = (0, chunks, false, Duration::ZERO);
        for step in 0..24_000 {
            let now = start + STEP * step;
            if step % 200 == 0 {
                waiting.push_back((now, true));
            }
            if left > 0 {
                waiting.push_back((now, false));
                left = left.saturating_sub(PIECE);
            }
            while !waiting.is_empty() && room.front().is_some_and(|at| *at <= now) {
                room.pop_front();
                arriving.push_back((now + round_trip / 2, waiting.pop_front().unwrap()));
            }
            let mut listened = STEP;
            loop {
                let waited = waits;
                waits = reading_waits(waits, unsent, MAX_UNSENT_TO_READ, now - caught_up.last());
                if waited || waits {
                    caught_up.start_over();
                }
                if waits || arriving.front().is_none_or(|(at, _)| *at > now) {
                    break;
                }
                let (_, (sent, is_keep_alive)) = arriving.pop_front().unwrap();
                room.push_back(now + round_trip / 2);
                let size = if is_keep_alive { 10 } else { PIECE };
                caught_up.received(size, std::mem::take(&mut listened), now);
                unsent += size;
                if is_keep_alive {
                    latest = latest.max(now - sent);
                }
            }
            if !waits {
                caught_up.received(0, listened, now);
            }
            unsent = unsent.saturating_sub(client / 200);
        }
        assert!(waiting.is_empty() && arriving.is_empty(), "the server never gets rid of it");
        latest
    }

    #[test]
    fn keep_alive_packets_are_answered_in_time() {
        const KIB: usize = 1024;
        for round_trip in [0, 20, 60, 250].map(Duration::from_millis) {
            for (chunks, client) in [(10 * KIB, 100), (6 * KIB, 50), (30 * KIB, 500)] {
                let latest = latest_answer(chunks * KIB, client * KIB, round_trip);
                let what = format!("{latest:?} with {round_trip:?} and {client} KiB/s");
                assert!(latest > Duration::from_secs(5) && latest < LONGEST_PAUSE + Duration::from_secs(5), "{what}");
            }
        }
    }

    #[tokio::test]
    async fn everything_that_waits_for_a_player_counts() {
        const MIB: usize = 1024 * 1024;
        // Nobody answers this connection
        let session = GeyserSession::for_test().await;
        let share = session.event_loop().share().clone();
        assert_eq!(session.count_what_waits(), 0);
        assert!(session.upstream().read().send(noise(1, 2000)));
        // The processor still has to do something with it, which isn't up to the client
        assert!(share.bytes(Place::Uncompressed) >= 2000);
        assert_eq!(session.count_what_waits(), 0);
        while session.upstream().read().queued() > 0 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        let waiting = session.count_what_waits();
        assert!(waiting >= 2000 && share.bytes(Place::Uncompressed) == 0);
        let unacknowledged = share.bytes(Place::Stored) + share.bytes(Place::Transport) - waiting;
        assert_eq!(unacknowledged, session.upstream().read().connection().unacknowledged_bytes());
        // Even with a small share the server only waits as long as its keep alive packets can
        assert!(!reading_waits(false, 2 * MIB, 4 * MIB, Duration::ZERO));
        assert!(reading_waits(false, 2 * MIB, ALWAYS_ALLOWED, Duration::ZERO));
        assert!(!reading_waits(true, 16 * MIB, ALWAYS_ALLOWED, LONGEST_PAUSE));
    }

    fn send_too_much(session: &GeyserSession) {
        for number in 0..=MAX_UNSENT_TO_READ / 100_000 {
            assert!(session.upstream().read().send(noise(number as u64, 100_000)));
        }
    }

    /// Whether the server has to wait
    async fn waits(session: &GeyserSession, caught_up: Instant) -> bool {
        tokio::time::timeout(Duration::from_millis(100), session.wait_for_client(caught_up)).await.is_err()
    }

    #[tokio::test]
    async fn the_server_waits_until_the_client_has_half_of_it() {
        let (_listener, client, session) = joined().await;
        assert!(!waits(&session, Instant::now()).await);
        send_too_much(&session);
        let reading = async { while client.recv().await.is_some() {} };
        tokio::select! {
            () = reading => panic!("disconnected"),
            waited = session.wait_for_client(Instant::now()) => assert!(waited),
        }
        assert!(session.upstream().read().unsent_bytes() <= MAX_UNSENT_TO_READ / 2);
    }

    #[tokio::test]
    async fn the_server_does_not_wait_for_somebody_who_left_or_for_too_long() {
        // Nobody answers this connection
        let session = GeyserSession::for_test().await;
        send_too_much(&session);
        assert!(waits(&session, Instant::now()).await);
        assert!(!waits(&session, Instant::now() - LONGEST_PAUSE).await);
        // Also if the time only comes while it waits
        assert!(!waits(&session, Instant::now() - LONGEST_PAUSE + Duration::from_millis(20)).await);
        session.disconnect("Bye");
        assert!(!waits(&session, Instant::now()).await);
    }

    #[tokio::test]
    async fn who_takes_nothing_is_not_sent_everything() {
        // Nobody answers this connection
        let session = GeyserSession::for_test().await;
        let start = Instant::now();
        let mut server = Server::with_chunks(5000);
        for _ in 0..100 {
            server.tick(&session);
            session.answer_chunk_batch();
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let unsent = session.upstream().read().unsent_bytes();
        // The first answer lets the server send ten batches
        let (sent, late) = (9 + 10 * 20, most_late_chunks(start));
        assert!((sent..=sent + late).contains(&server.sent) && server.unanswered == 10, "{}", server.sent);
        assert!((MAX_UNSENT..(225 + late) * CHUNK).contains(&unsent), "{unsent}");
        // Another server starts anew
        session.forget_chunk_batches();
        session.answer_chunk_batch();
        assert!(session.sent_java_packets.lock().is_empty());
    }
}
