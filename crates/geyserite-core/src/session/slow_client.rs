//! Makes the Java server wait for a slow client, as it does for a slow Java client
//!
//! Batches of chunks are answered once the client has most of them, however long that takes. The answer says how many
//! chunks the client takes in a tick. A server may send without waiting for that, so nothing more is read from it either
//! while far too much waits. The answers never hold back anything else, such as those to keep alive packets.
//!
//! No Java counterpart: in Java everything the server sends then waits in memory.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::network::DownstreamSession;

use super::waiting_budget::Place;
use super::GeyserSession;
use crate::util::byte_store::frees_memory;

/// How much may wait for the client before the server gets no answer
const MAX_UNSENT: usize = 256 * 1024;

/// How much may wait for the client before nothing is read from the server, until half of it is gone
const MAX_UNSENT_TO_READ: usize = 4 * 1024 * 1024;

/// The same if it waits in a file. Whatever else the server sends has to wait behind it for as long as nothing is read,
/// also the packets that it wants an answer to. A new world has up to 8 MiB, and with 16 the client has to leave.
const MAX_UNSENT_IN_FILE: usize = 12 * 1024 * 1024;

/// What may wait in memory for each client, however much waits for the others
const ALWAYS_ALLOWED: usize = 64 * 1024;

/// How far behind the server we may be because of that. What waits there can be a keep alive packet, and servers
/// send away who doesn't answer it in time. That of Mojang waits for 15 seconds. Paper sends one every second, and
/// waits for 30 seconds.
///
/// What came meanwhile has to be read and translated afterwards, before a keep alive packet behind it is answered. With
/// many players that takes several seconds as well.
pub(super) const LONGEST_PAUSE: Duration = Duration::from_secs(5);

const ROOM_CHECK_INTERVAL: Duration = Duration::from_millis(10);

/// The vanilla client calculates how many chunks it can handle, but Java always sends this
const CHUNKS_PER_TICK: f32 = 20.0;

/// The fewest that a client gets. The server sends ten batches of one chunk then, and less wouldn't change that.
const FEWEST_CHUNKS_PER_TICK: f32 = 1.0;

/// With no more than this waiting a client can take more than it gets
const HARDLY_ANYTHING: usize = 32 * 1024;

/// What a client takes is known after this time, or once it has everything
const MEASURED_FOR: Duration = Duration::from_millis(500);

const TICK: Duration = Duration::from_millis(50);

/// The first answer lets the server send ten batches at once, so it waits until the client has nearly everything, but no
/// longer than this. With a normal line that is a moment.
const FIRST_ANSWER: Duration = Duration::from_secs(2);

/// A client that takes nothing for so long still gets a batch. Mojang's server waits without an end, but who knows
/// what others do.
const LONGEST_WAIT: Duration = Duration::from_secs(30);

/// The batches of chunks that the server sent, and what it is told about them
///
/// A server sends up to ten batches without an answer, each with the chunks of one tick. So a slow client has to ask for
/// fewer of them, or far more waits for it than the answers can hold back.
#[derive(Default)]
pub(super) struct ChunkBatches {
    unanswered: usize,
    /// When the one before was answered, or the first one came
    since: Option<Instant>,
    /// Those that wait here, with how many chunks they have and which packet for the client is their last one
    waiting: VecDeque<(usize, u64)>,
    /// How many chunks went on to the client, and since when
    taken: usize,
    measured_since: Option<Instant>,
    /// What the client is known to take, if that is less than everybody gets
    chunks_per_tick: Option<f32>,
    /// When the first batch of all came with how many chunks, and whether that was answered
    first: Option<(Instant, usize)>,
    is_known: bool,
}

impl ChunkBatches {
    /// `last` is the number of the packet that was sent to the client last
    fn finished(&mut self, chunks: usize, last: u64, now: Instant) {
        if self.waiting.is_empty() {
            (self.taken, self.measured_since) = (0, Some(now));
        }
        self.first.get_or_insert((now, chunks));
        if self.unanswered == 0 {
            self.since = Some(now);
        }
        self.waiting.push_back((chunks, last));
        self.unanswered += 1;
    }

    /// Finds out how many chunks the client takes. `gone` is the number of the last packet that waits no more.
    fn measure(&mut self, gone: u64, now: Instant) {
        while let Some((chunks, _)) = self.waiting.pop_front_if(|(_, last)| *last <= gone) {
            self.taken += chunks;
        }
        let Some(since) = self.measured_since else { return };
        let took = now.saturating_duration_since(since).max(TICK);
        if self.taken == 0 || (took < MEASURED_FOR && !self.waiting.is_empty()) {
            return;
        }
        // Twice as many, or a client that gets faster would never get more. The answers hold back what is too much.
        let most = 2.0 * self.taken as f32 / took.div_duration_f32(TICK);
        // A small batch that went on at once says nothing
        if took > 2 * TICK || most >= CHUNKS_PER_TICK {
            self.chunks_per_tick = (most < CHUNKS_PER_TICK).then_some(most.max(FEWEST_CHUNKS_PER_TICK));
        }
        (self.taken, self.measured_since) = (0, (!self.waiting.is_empty()).then_some(now));
    }

    /// The answer for a batch that is due now, which is how many chunks the client wants in each tick
    fn next(&mut self, unsent: usize, gone: u64, now: Instant) -> Option<f32> {
        self.measure(gone, now);
        let waits_too_long = self.since.is_some_and(|since| now.saturating_duration_since(since) >= LONGEST_WAIT);
        if self.unanswered == 0 || (unsent >= MAX_UNSENT && !waits_too_long) {
            return None;
        }
        if let (false, Some((since, chunks))) = (self.is_known, self.first) {
            let took = now.saturating_duration_since(since);
            let has_everything = unsent <= HARDLY_ANYTHING && self.waiting.is_empty();
            if !has_everything && took < FIRST_ANSWER {
                return None;
            }
            self.is_known = true;
            // The transport takes a little at once, however slow the client is
            let most = 2.0 * chunks as f32 / took.max(TICK).div_duration_f32(TICK);
            if !has_everything {
                self.chunks_per_tick = Some(FEWEST_CHUNKS_PER_TICK);
            } else if took > 2 * TICK {
                self.chunks_per_tick = (most < CHUNKS_PER_TICK).then_some(most.max(FEWEST_CHUNKS_PER_TICK));
            }
        } else if unsent <= HARDLY_ANYTHING {
            self.chunks_per_tick =
                self.chunks_per_tick.map(|chunks| chunks * 2.0).filter(|chunks| *chunks < CHUNKS_PER_TICK);
        }
        self.unanswered -= 1;
        self.since = Some(now);
        Some(self.chunks_per_tick.unwrap_or(CHUNKS_PER_TICK))
    }

    /// Whether a batch can be answered when it comes. Not for a client that needs longer, as the batch itself still waits
    /// then, and it would seem as if there was no room.
    fn answers_at_once(&self) -> bool {
        self.chunks_per_tick.is_none() || !self.is_known
    }

    /// The client is still the same
    fn forget(&mut self) {
        let (chunks_per_tick, is_known) = (self.chunks_per_tick, self.is_known);
        *self = Self { chunks_per_tick, is_known, ..Self::default() };
    }
}

/// Whether nothing may be read from the server, as more than `most` waits. We are so far behind the server.
pub(super) fn reading_waits(waits_already: bool, unsent: usize, most: usize, behind: Duration) -> bool {
    unsent > if waits_already { most / 2 } else { most } && behind < LONGEST_PAUSE
}

impl GeyserSession {
    /// All chunks of a batch were translated
    pub fn chunk_batch_finished(&self, chunks: usize) {
        let last = self.upstream().read().last_packet();
        let answers_now = {
            let mut batches = self.chunk_batches.lock();
            batches.finished(chunks, last, Instant::now());
            batches.answers_at_once()
        };
        if answers_now {
            self.answer_chunk_batch();
        }
    }

    /// Called every tick, and when a batch is there. The server sends everything but chunks while it waits for this.
    pub(super) fn answer_chunk_batch(&self) {
        let mut batches = self.chunk_batches.lock();
        if batches.unanswered == 0 && batches.waiting.is_empty() {
            return;
        }
        let (unsent, gone) = {
            let upstream = self.upstream().read();
            (upstream.unsent_bytes(), upstream.last_packet_gone())
        };
        let answer = batches.next(unsent, gone, Instant::now());
        drop(batches);
        if let Some(chunks_per_tick) = answer {
            self.send_chunk_batch_received(chunks_per_tick);
        }
    }

    /// Waits while too much waits for the client, but not forever. `caught_up` is when nothing waited at
    /// the server.
    pub(super) async fn wait_for_client(&self, caught_up: Instant) {
        // With Erosion a task may wait for the next packet of the server
        if self.erosion().is_active() {
            return;
        }
        let mut waits = false;
        let has_to_wait = |waits, behind| {
            let (unsent, stored) = {
                let upstream = self.upstream().read();
                (upstream.unsent_bytes(), upstream.stored_bytes())
            };
            // Whether there is a file is only asked if it matters, as that locks something of all players
            if reading_waits(waits, unsent, MAX_UNSENT_TO_READ, behind)
                && (!frees_memory() || reading_waits(waits, unsent, MAX_UNSENT_IN_FILE, behind))
            {
                return true;
            }
            // With so little nobody waits because of the others, and this is asked for every packet
            if stored <= ALWAYS_ALLOWED / 2 {
                return false;
            }
            // The share is only about the memory, and about what gets less if nothing is read. What the transport has
            // stays as much as it may be all the time, so the server would always have to wait for that.
            self.count_what_waits();
            let most = self.event_loop().share().may_wait(MAX_UNSENT_TO_READ, ALWAYS_ALLOWED);
            reading_waits(waits, stored, most, behind) && !frees_memory()
        };
        while !self.is_closed() && has_to_wait(waits, caught_up.elapsed()) {
            waits = true;
            tokio::time::sleep(ROOM_CHECK_INTERVAL).await;
        }
    }

    /// Tells the budget what waits for the client and the server, besides what the outbox tells itself. Returns how
    /// much of that is for the client. Called every tick, as neither of them has to do anything for it to change.
    pub(crate) fn count_what_waits(&self) -> usize {
        let share = self.event_loop().share();
        let (unsent, unread, unacknowledged) = {
            let upstream = self.upstream().read();
            upstream.count_on_its_way();
            let connection = upstream.connection();
            (upstream.unsent_bytes_in_memory(), connection.unread_bytes(), connection.unacknowledged_bytes())
        };
        let for_client = unsent.saturating_sub(share.bytes(Place::Uncompressed));
        // What is on its way needs memory as well, but no server waits for that. Its client may just be far away.
        share.set(Place::Transport, for_client.saturating_sub(share.bytes(Place::Stored)) + unacknowledged);
        let for_server = self.downstream().read().as_ref().map_or(0, DownstreamSession::queued_bytes);
        share.set(Place::ToServer, for_server + unread);
        for_client
    }

    /// The next server knows nothing of the batches of this one
    pub fn forget_chunk_batches(&self) {
        self.chunk_batches.lock().forget();
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::network::Listener;
    use rak_rs::Client;

    use super::super::listener_for_test;
    use super::super::waiting_budget::Budget;
    use super::*;
    use crate::network::downstream::CaughtUp;
    use crate::network::outbox::noise;
    use geyserite_protocol_java::packets::serverbound::ServerboundChunkBatchReceivedPacket;
    use geyserite_protocol_java::MinecraftPacket;

    #[test]
    fn an_answer_waits_for_the_client() {
        let start = Instant::now();
        let after = |milliseconds| start + Duration::from_millis(milliseconds);
        let mut batches = ChunkBatches::default();
        assert_eq!(batches.next(0, 0, start), None);
        for last in 1..=4 {
            batches.finished(20, last * 20, start);
        }
        // The first one waits until nearly everything is gone, but not for long
        assert_eq!(batches.next(MAX_UNSENT - 1, 20, start), None);
        assert_eq!(batches.next(MAX_UNSENT - 1, 20, after(1999)), None);
        assert_eq!(batches.next(MAX_UNSENT - 1, 20, after(2000)), Some(1.0));
        assert_eq!(batches.next(MAX_UNSENT, 20, after(3000)), None);
        assert_eq!(batches.next(MAX_UNSENT, 20, after(31_999)), None);
        // One at a time
        assert!(batches.next(MAX_UNSENT, 20, after(32_000)).is_some());
        assert_eq!(batches.next(MAX_UNSENT, 20, after(32_050)), None);
        assert!(batches.next(0, 80, after(32_050)).is_some());
        assert!(batches.next(0, 80, after(32_050)).is_some());
        assert_eq!(batches.next(0, 80, after(32_050)), None);
    }

    #[test]
    fn small_batches_do_not_make_a_fast_client_slow() {
        let mut batches = ChunkBatches::default();
        let mut now = Instant::now();
        for last in 1..100 {
            batches.finished(1, last, now);
            now += TICK;
            assert_eq!(batches.next(0, last, now), Some(CHUNKS_PER_TICK));
        }
    }

    /// Sends chunks to a client that gets so many bytes per second, and has a server that does what it is told. Returns
    /// the most bytes that waited, how long it took, and the last answer.
    fn send_chunks(batches: &mut ChunkBatches, chunks: usize, size: usize, client: usize) -> (usize, Duration, f32) {
        send_chunks_after(batches, 0, chunks, size, client)
    }

    /// So many bytes are sent before the chunks
    fn send_chunks_after(
        batches: &mut ChunkBatches,
        before: usize,
        chunks: usize,
        size: usize,
        client: usize,
    ) -> (usize, Duration, f32) {
        let start = Instant::now();
        let mut server = Quota::default();
        let (mut sent, mut unsent, mut most, mut answer) = (0, before, 0, 0.0);
        let mut next = |batches: &mut ChunkBatches, server: &mut Quota, sent: usize, unsent: usize, now| {
            let gone = sent - unsent.div_ceil(size).min(sent);
            if let Some(chunks) = batches.next(unsent, gone as u64, now) {
                answer = chunks;
                server.answered(chunks);
            }
            answer
        };
        for tick in 0.. {
            let now = start + TICK * tick;
            unsent = unsent.saturating_sub(client / 20);
            let answer = next(batches, &mut server, sent, unsent, now);
            if sent == chunks && unsent == 0 {
                return (most, now - start, answer);
            }
            let batch = server.next(chunks - sent);
            if batch > 0 {
                sent += batch;
                unsent += batch * size;
                batches.finished(batch, sent as u64, now);
                if batches.answers_at_once() {
                    next(batches, &mut server, sent, unsent, now);
                }
            }
            most = most.max(unsent);
        }
        unreachable!()
    }

    #[test]
    fn a_client_gets_as_many_chunks_as_it_takes() {
        const KIB: usize = 1024;
        const SIZE: usize = 19 * KIB;
        // Without that it were ten batches with 20 chunks at first, 3921 KiB
        let mut batches = ChunkBatches::default();
        let (most, took, answer) = send_chunks(&mut batches, 441, SIZE, 100 * KIB);
        assert!(most < 3 * MAX_UNSENT && answer <= 2.0, "{most} bytes, {answer} chunks");
        // It never has to wait for the server: 8379 KiB
        assert!(took < Duration::from_secs(90), "{took:?}");
        // Neither in the next world
        batches.forget();
        let (most, took, _) = send_chunks(&mut batches, 441, SIZE, 100 * KIB);
        assert!(most < 3 * MAX_UNSENT, "{most}");
        assert!(took < Duration::from_secs(90), "{took:?}");
        // It got faster, on the way
        batches.forget();
        let (_, took, answer) = send_chunks(&mut batches, 441, SIZE, 20_000 * KIB);
        assert!(took < Duration::from_secs(4) && answer == CHUNKS_PER_TICK, "{took:?}, {answer}");
        // Also behind much else that a join needs, which makes the first answer late
        let mut batches = ChunkBatches::default();
        let (_, took, answer) = send_chunks_after(&mut batches, 1536 * KIB, 441, SIZE, 2500 * KIB);
        assert!(took < Duration::from_millis(4500) && answer == CHUNKS_PER_TICK, "{took:?}, {answer}");
        // Whoever goes on to the next server before the first answer is still unknown there
        let mut batches = ChunkBatches::default();
        batches.finished(9, 9, Instant::now());
        batches.forget();
        assert_eq!(batches.first, None);
        // Everybody with a normal line gets as many as in Java all the time
        for client in [4000, 100_000] {
            let mut batches = ChunkBatches::default();
            let (_, _, answer) = send_chunks(&mut batches, 441, 5 * KIB, client * KIB);
            assert_eq!((answer, batches.chunks_per_tick), (CHUNKS_PER_TICK, None), "{client}");
        }
    }

    const CHUNK: usize = 14_500;

    /// Does what the server of Mojang does: a batch each tick, but only so many without an answer
    struct Quota {
        chunks: f32,
        wanted: f32,
        unanswered: usize,
        most_unanswered: usize,
    }

    impl Default for Quota {
        fn default() -> Self {
            // It starts with fewer, until it knows what we want
            Self { chunks: 0.0, wanted: 9.0, unanswered: 0, most_unanswered: 1 }
        }
    }

    impl Quota {
        fn answered(&mut self, chunks_per_tick: f32) {
            self.unanswered -= 1;
            self.wanted = chunks_per_tick;
            self.most_unanswered = 10;
            if self.unanswered == 0 {
                self.chunks = 1.0;
            }
        }

        /// How many chunks of those that are left come in this tick
        fn next(&mut self, left: usize) -> usize {
            if self.unanswered >= self.most_unanswered {
                return 0;
            }
            self.chunks = (self.chunks + self.wanted).min(self.wanted.max(1.0));
            let batch = (self.chunks as usize).min(left);
            self.chunks -= batch as f32;
            self.unanswered += usize::from(batch > 0);
            batch
        }
    }

    struct Server {
        chunks: usize,
        sent: usize,
        quota: Quota,
    }

    impl Server {
        fn with_chunks(chunks: usize) -> Self {
            Self { chunks, sent: 0, quota: Quota::default() }
        }

        fn tick(&mut self, session: &GeyserSession) {
            let answers = std::mem::take(&mut *session.sent_java_packets.lock());
            for (_, mut answer) in answers {
                self.quota.answered(
                    ServerboundChunkBatchReceivedPacket::deserialize(&mut answer).unwrap().desired_chunks_per_tick,
                );
            }
            let batch = self.quota.next(self.chunks - self.sent);
            for _ in 0..batch {
                assert!(session.upstream().read().send(noise(self.sent as u64, CHUNK)));
                self.sent += 1;
            }
            if batch > 0 {
                session.chunk_batch_finished(batch);
            }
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
        assert_eq!((server.sent, server.quota.unanswered), (600, 0));
        // An answer brings no more than all chunks that may be unanswered. What moves from our queue to that of the
        // transport is in both for a moment. That was 3.3 MB on a busy machine.
        assert!(most_unsent < 2 * (200 * CHUNK + MAX_UNSENT), "{most_unsent}");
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
        caught_up.begin(start);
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
            if !waits {
                caught_up.stop(now);
            }
            loop {
                waits = reading_waits(waits, unsent, MAX_UNSENT_TO_READ, now - caught_up.last());
                if waits || arriving.front().is_none_or(|(at, _)| *at > now) {
                    break;
                }
                let (_, (sent, is_keep_alive)) = arriving.pop_front().unwrap();
                room.push_back(now + round_trip / 2);
                let size = if is_keep_alive { 10 } else { PIECE };
                caught_up.received(size, now);
                unsent += size;
                if is_keep_alive {
                    latest = latest.max(now - sent);
                }
            }
            if !waits {
                caught_up.begin(now);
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
                assert!(latest > LONGEST_PAUSE / 2 && latest < LONGEST_PAUSE + Duration::from_secs(5), "{what}");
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
        // It counts whether the transport has sent it already or not, but the server only has to wait for the latter
        let counted = share.bytes(Place::Stored) + share.bytes(Place::Transport);
        assert!(counted >= 2000 && waiting <= counted && share.bytes(Place::Uncompressed) == 0);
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
            () = session.wait_for_client(Instant::now()) => {}
        }
        assert!(session.upstream().read().unsent_bytes() <= MAX_UNSENT_TO_READ / 2);
    }

    /// Or the server would wait as long as it may again and again, as the transport has that much all the time
    #[tokio::test]
    async fn the_server_does_not_wait_for_what_is_in_the_transport() {
        let budget: &Budget = Box::leak(Box::new(Budget::new(Some(64 << 20))));
        // The others already have more than there may be
        let others: Vec<_> = (0..100).map(|_| budget.share()).collect();
        others.iter().for_each(|other| other.set(Place::Transport, 200 * 1024));
        // Nobody answers this connection
        let mut session = GeyserSession::for_test().await;
        session.event_loop.set_share_for_test(budget.share());
        assert!(session.upstream().read().send(noise(1, 120_000)));
        assert!(!waits(&session, Instant::now()).await);
        assert!(session.upstream().read().unsent_bytes() > ALWAYS_ALLOWED);
        // It does for what is stored in the memory because of it
        for number in 0..10 {
            assert!(session.upstream().read().send(noise(number, 120_000)));
        }
        while session.upstream().read().stored_bytes() <= 2 * ALWAYS_ALLOWED {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        assert!(waits(&session, Instant::now()).await);
    }

    #[tokio::test]
    async fn the_server_does_not_wait_for_somebody_who_left_or_for_too_long() {
        // Nobody answers this connection
        let session = GeyserSession::for_test().await;
        send_too_much(&session);
        assert!(waits(&session, Instant::now()).await);
        let before = |time: Duration| Instant::now().checked_sub(time).unwrap();
        assert!(!waits(&session, before(LONGEST_PAUSE)).await);
        // Also if the time only comes while it waits
        assert!(!waits(&session, before(LONGEST_PAUSE.saturating_sub(Duration::from_millis(20)))).await);
        session.disconnect("Bye");
        assert!(!waits(&session, Instant::now()).await);
    }

    #[tokio::test]
    async fn who_takes_nothing_gets_a_single_batch() {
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
        // On a busy machine the first answer may be due. That brings single chunks until too much waits, and then ten
        // that nobody answers.
        let (late, open) = if start.elapsed() < FIRST_ANSWER { (0, 0) } else { (19, 10) };
        assert!((9..=9 + late).contains(&server.sent) && server.quota.unanswered <= 1 + open, "{}", server.sent);
        assert!((HARDLY_ANYTHING..(10 + late) * CHUNK).contains(&unsent), "{unsent}");
        // Another server starts anew
        session.forget_chunk_batches();
        session.answer_chunk_batch();
        assert!(session.sent_java_packets.lock().is_empty());
    }
}
