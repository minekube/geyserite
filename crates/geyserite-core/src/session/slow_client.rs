//! Makes the Java server wait for a slow client, as it does for a slow Java client. In Java everything the
//! server sends then waits in memory.
//!
//! Batches of chunks are answered once the client has most of them. A server may send without waiting for
//! that, so nothing more is read from it either while far too much waits.

use std::time::{Duration, Instant};

use super::GeyserSession;

/// How much may wait for the client before the server gets no answer
const MAX_UNSENT: usize = 256 * 1024;

/// How much may wait for the client before nothing is read from the server, until half of it is gone
const MAX_UNSENT_TO_READ: usize = 4 * 1024 * 1024;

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

/// Whether nothing may be read from the server, which is so many seconds ahead
fn reading_waits(waits_already: bool, unsent: usize, behind: Duration) -> bool {
    let most = if waits_already { MAX_UNSENT_TO_READ / 2 } else { MAX_UNSENT_TO_READ };
    unsent > most && behind < LONGEST_PAUSE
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

    /// Waits while too much waits for the client, but not forever. `caught_up` is when everything the server
    /// had sent was read.
    pub(super) async fn wait_for_client(&self, caught_up: Instant) {
        // With Erosion a task may wait for the next packet of the server
        if self.erosion().is_active() {
            return;
        }
        let mut waits = false;
        while !self.is_closed() && reading_waits(waits, self.upstream().read().unsent_bytes(), caught_up.elapsed()) {
            waits = true;
            tokio::time::sleep(ROOM_CHECK_INTERVAL).await;
        }
    }

    /// The next server knows nothing of the batches of this one
    pub fn forget_chunk_batches(&self) {
        *self.chunk_batches.lock() = ChunkBatches::default();
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::network::Listener;
    use bytes::Bytes;
    use rak_rs::Client;

    use super::super::listener_for_test;
    use super::*;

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
                assert!(session.upstream().read().send(Bytes::from(vec![5; CHUNK])));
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

    #[tokio::test]
    async fn a_client_gets_all_chunks_and_every_batch_is_answered() {
        let (_listener, client, session) = joined().await;
        let mut server = Server::with_chunks(600);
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
        assert!(most_unsent < 200 * CHUNK + MAX_UNSENT, "{most_unsent}");
    }

    /// A server that sends chunks for some seconds, and a keep alive packet every second. Returns how long the
    /// last answer took. `behind` tells for how long the server is ahead, from the time since everything was
    /// read and since a keep alive packet was.
    fn latest_answer(chunks: usize, client: usize, behind: fn(Duration, Duration) -> Duration) -> Duration {
        const STEP: Duration = Duration::from_millis(10);
        const SERVER: usize = 1024 * 1024 / 100;
        // When each piece was sent, and whether it is a keep alive packet instead
        let mut on_the_way = std::collections::VecDeque::new();
        let (mut now, mut unsent, mut left) = (Duration::ZERO, 0, chunks);
        let (mut caught_up, mut last_keep_alive, mut latest) = (now, now, now);
        let mut waits = false;
        for step in 0..12_000 {
            now += STEP;
            if step % 100 == 0 {
                on_the_way.push_back((now, true));
            }
            if left > 0 {
                on_the_way.push_back((now, false));
                left = left.saturating_sub(SERVER);
            }
            loop {
                waits = reading_waits(waits, unsent, behind(now - caught_up, now - last_keep_alive));
                if waits {
                    break;
                }
                match on_the_way.pop_front() {
                    None => {
                        caught_up = now;
                        break;
                    }
                    Some((sent, true)) => {
                        last_keep_alive = now;
                        latest = latest.max(now - sent);
                    }
                    Some((_, false)) => unsent += SERVER,
                }
            }
            unsent = unsent.saturating_sub(client / 100);
        }
        latest
    }

    #[test]
    fn keep_alive_packets_are_answered_in_time() {
        const KIB: usize = 1024;
        for (chunks, client) in [(10 * KIB * KIB, 100 * KIB), (6 * KIB * KIB, 50 * KIB), (30 * KIB * KIB, 500 * KIB)] {
            let latest = latest_answer(chunks, client, |caught_up, _| caught_up);
            assert!(latest > Duration::from_secs(5) && latest <= LONGEST_PAUSE + ROOM_CHECK_INTERVAL, "{latest:?}");
        }
        // Counting from the last of these packets, each answer would be later than the one before
        let latest = latest_answer(10 * KIB * KIB, 100 * KIB, |_, keep_alive| keep_alive);
        assert!(latest > Duration::from_secs(30), "{latest:?}");
    }

    fn send_too_much(session: &GeyserSession) {
        for _ in 0..=MAX_UNSENT_TO_READ / 100_000 {
            assert!(session.upstream().read().send(Bytes::from(vec![5; 100_000])));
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
            () = session.wait_for_client(Instant::now()) => {}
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
        let mut server = Server::with_chunks(5000);
        for _ in 0..100 {
            server.tick(&session);
            session.answer_chunk_batch();
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let unsent = session.upstream().read().unsent_bytes();
        // The first answer lets the server send ten batches
        assert_eq!((server.sent, server.unanswered), (9 + 10 * 20, 10));
        assert!((MAX_UNSENT..210 * CHUNK).contains(&unsent), "{unsent}");
        // Another server starts anew
        session.forget_chunk_batches();
        session.answer_chunk_batch();
        assert!(session.sent_java_packets.lock().is_empty());
    }
}
