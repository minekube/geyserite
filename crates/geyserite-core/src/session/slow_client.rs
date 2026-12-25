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

/// How long after a keep alive packet nothing may be read. The next one may be waiting behind the chunks, and
/// servers send away who doesn't answer in time: the one of Mojang sends one every 15 seconds and wants the
/// answer before the next.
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

    /// Waits while too much waits for the client, but not forever
    pub(super) async fn wait_for_client(&self, last_keep_alive: Instant) {
        // With Erosion a task may wait for the next packet of the server
        if self.upstream().read().unsent_bytes() <= MAX_UNSENT_TO_READ || self.erosion().is_active() {
            return;
        }
        while !self.is_closed()
            && last_keep_alive.elapsed() < LONGEST_PAUSE
            && self.upstream().read().unsent_bytes() > MAX_UNSENT_TO_READ / 2
        {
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

    fn send_too_much(session: &GeyserSession) {
        for _ in 0..=MAX_UNSENT_TO_READ / 100_000 {
            assert!(session.upstream().read().send(Bytes::from(vec![5; 100_000])));
        }
    }

    /// Whether the server has to wait
    async fn waits(session: &GeyserSession, last_keep_alive: Instant) -> bool {
        tokio::time::timeout(Duration::from_millis(100), session.wait_for_client(last_keep_alive)).await.is_err()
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
    async fn the_server_does_not_wait_for_somebody_who_left_or_with_a_keep_alive() {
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
