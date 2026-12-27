use super::*;
use crate::protocol::{MAXIMUM_MTU, MAXIMUM_RECEIVED_SPLIT_COUNT};
use crate::ticks::{Ticks, TICK};
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

const REMOTE: IpAddr = IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);

fn session() -> Session {
    Session::new(MAXIMUM_MTU, REMOTE, 0)
}

/// Two sessions with a network between them that takes 5 ms each way.
struct Pair {
    now: i64,
    server: Session,
    client: Session,
    received: Vec<Bytes>,
}

impl Pair {
    fn new() -> Self {
        Self { now: 0, server: session(), client: session(), received: Vec::new() }
    }

    /// Runs for a while. `passes` sees each datagram, and whether the server sent it.
    fn run(&mut self, milliseconds: i64, mut passes: impl FnMut(bool, &Bytes) -> bool) {
        let end = self.now + milliseconds;
        while self.now < end {
            self.now += 5;
            if self.now % 10 == 0 {
                self.server.tick(self.now);
                self.client.tick(self.now);
            }
            let from_server: Vec<Bytes> = std::iter::from_fn(|| self.server.poll_transmit()).collect();
            let from_client: Vec<Bytes> = std::iter::from_fn(|| self.client.poll_transmit()).collect();
            for datagram in from_server.into_iter().filter(|datagram| passes(true, datagram)) {
                self.client.receive(self.now, datagram).unwrap();
            }
            for datagram in from_client.into_iter().filter(|datagram| passes(false, datagram)) {
                self.server.receive(self.now, datagram).unwrap();
            }
            self.received.extend(std::iter::from_fn(|| self.client.poll_message()));
        }
    }

    fn send(&mut self, message: Vec<u8>) {
        self.server.send(self.now, message.into(), Reliability::ReliableOrdered, Priority::Normal).unwrap();
    }
}

fn is_ack(datagram: &Bytes) -> bool {
    datagram[0] & 0x40 != 0
}

fn frame(reliable_index: u32, payload: Vec<u8>) -> Frame {
    Frame {
        reliability: Reliability::Reliable,
        reliable_index,
        ordering_index: 0,
        ordering_channel: 0,
        part: None,
        payload: payload.into(),
    }
}

fn ordered(reliable_index: u32, ordering_index: u32, payload: Vec<u8>) -> Frame {
    Frame { reliability: Reliability::ReliableOrdered, ordering_index, ..frame(reliable_index, payload) }
}

fn datagram(index: u32, frames: Vec<Frame>) -> Bytes {
    let mut datagram = Datagram { index, ..Default::default() };
    for frame in frames {
        datagram.try_add(frame, 65_535).unwrap();
    }
    datagram.encode()
}

fn sent_frames(datagram: &Bytes) -> Vec<Frame> {
    match Received::decode(datagram.clone()).unwrap() {
        Received::Datagram { frames, .. } => frames,
        _ => Vec::new(),
    }
}

#[test]
fn delivers_everything_once_and_in_order_whatever_gets_lost() {
    let mut pair = Pair::new();
    let messages: Vec<Vec<u8>> = (0..60u8)
        .map(|index| {
            (0..usize::from(index) * 1500 + 1).map(|at| if at == 0 { index | 0x20 } else { at as u8 }).collect()
        })
        .collect();
    for message in &messages {
        pair.send(message.clone());
    }
    let mut count = 0u32;
    pair.run(60_000, |_, _| {
        count += 1;
        // One of five is lost, at no regular distance to one another
        count.wrapping_mul(2_654_435_761) >> 16 & 0xff > 51
    });
    assert_eq!(pair.received.len(), messages.len());
    for (received, message) in pair.received.iter().zip(&messages) {
        assert!(received[..] == message[..]);
    }
    assert!(pair.server.sent.is_empty() && pair.server.reliable_window.is_empty());
    assert!(pair.server.splits_in_flight.is_empty());
    assert_eq!((pair.server.closed(), pair.client.closed()), (None, None));
}

#[test]
fn duplicates_are_delivered_once() {
    let mut pair = Pair::new();
    pair.send(vec![0x42; 5000]);
    let mut repeated = Vec::new();
    pair.run(200, |from_server, datagram| {
        if from_server {
            repeated.push(datagram.clone());
        }
        true
    });
    for datagram in repeated {
        pair.client.receive(pair.now, datagram).unwrap();
    }
    pair.run(200, |_, _| true);
    assert_eq!(pair.received.len(), 1);
}

#[test]
fn reliable_messages_stay_within_the_window() {
    let mut pair = Pair::new();
    // Acknowledged full datagrams let the congestion window grow well past the burst
    for _ in 0..500 {
        pair.send(vec![0xfe; 1200]);
    }
    pair.run(2000, |_, _| true);
    assert_eq!(pair.received.len(), 500);

    let burst = RELIABLE_WINDOW_SIZE * 2;
    for _ in 0..burst {
        pair.send(vec![0xfd]);
    }
    let end = pair.server.next_reliable + RELIABLE_WINDOW_SIZE as u32;
    pair.run(200, |from_server, datagram| from_server || !is_ack(datagram));
    assert_eq!(pair.server.next_reliable, end);
    assert_eq!(pair.received.len(), 500 + RELIABLE_WINDOW_SIZE);
    pair.run(10_000, |_, _| true);
    assert_eq!(pair.received.len(), 500 + burst);
}

#[test]
fn split_messages_in_flight_stay_within_the_limit() {
    let mut pair = Pair::new();
    for _ in 0..1000 {
        pair.send(vec![0xfe; 1200]);
    }
    pair.run(2000, |_, _| true);
    assert_eq!(pair.received.len(), 1000);

    let burst = MAXIMUM_SPLITS_IN_FLIGHT * 2;
    for _ in 0..burst {
        pair.send(vec![0xfd; 1341]);
    }
    let mut ids = std::collections::HashSet::new();
    pair.run(200, |from_server, datagram| {
        ids.extend(sent_frames(datagram).iter().filter_map(|frame| frame.part).map(|part| part.id));
        from_server || !is_ack(datagram)
    });
    assert_eq!(ids.len(), MAXIMUM_SPLITS_IN_FLIGHT);
    pair.run(10_000, |_, _| true);
    assert_eq!(pair.received.len(), 1000 + burst);
}

#[test]
fn an_oversized_message_leaves_no_gap() {
    let mut pair = Pair::new();
    let largest = max_message_size(MAXIMUM_MTU, REMOTE);
    assert_eq!(largest, 2048 * (1400 - 8 - 20 - 28 - 4));
    let oversized = Bytes::from(vec![1; largest + 1]);
    assert_eq!(
        pair.server.send(0, oversized, Reliability::ReliableOrdered, Priority::Normal),
        Err(SendError::TooLarge { size: largest + 1, max: largest })
    );
    pair.send(vec![2; largest]);
    pair.run(5000, |_, datagram| {
        assert!(datagram.len() <= 1400 - 28);
        true
    });
    assert_eq!(pair.received.len(), 1);
    assert_eq!(pair.received[0].len(), largest);
}

#[test]
fn refuses_messages_a_peer_would_mistake() {
    for message in [&[][..], &[0xc0, 1]] {
        let sent = session().send(0, Bytes::copy_from_slice(message), Reliability::Reliable, Priority::Normal);
        assert_eq!(sent, Err(SendError::Invalid));
    }
}

#[test]
fn urgent_messages_overtake() {
    let mut session = session();
    for (byte, priority) in [(1, Priority::Low), (2, Priority::Normal), (3, Priority::High)] {
        for _ in 0..3 {
            session.send(0, vec![0x40 | byte; 100].into(), Reliability::Reliable, priority).unwrap();
        }
    }
    session.tick(0);
    let sent: Vec<Frame> = std::iter::from_fn(|| session.poll_transmit()).flat_map(|sent| sent_frames(&sent)).collect();
    let messages: Vec<&Frame> = sent.iter().filter(|frame| frame.reliability == Reliability::Reliable).collect();
    let position = |byte: u8| messages.iter().position(|frame| frame.payload[0] == 0x40 | byte).unwrap();
    assert!(position(3) < position(1), "{messages:?}");
    // Indices follow the order they are sent in, not the order they were queued in
    assert!(messages.iter().enumerate().all(|(index, frame)| frame.reliable_index == index as u32));
}

#[test]
fn resends_what_was_reported_missing_under_a_new_index() {
    let mut session = session();
    session.send(0, vec![0x42].into(), Reliability::Reliable, Priority::Immediate).unwrap();
    let first = session.poll_transmit().unwrap();
    let nack = encode_ranges(true, &mut [Range { start: 0, end: 0 }].into(), 100);
    session.receive(5, nack.clone()).unwrap();
    session.receive(5, nack).unwrap(); // The second one has nothing left to refer to
    session.tick(10);
    let sent: Vec<Bytes> = std::iter::from_fn(|| session.poll_transmit()).collect();
    let resent: Vec<&Bytes> = sent.iter().filter(|sent| sent_frames(sent) == sent_frames(&first)).collect();
    assert_eq!(resent.len(), 1);
    assert_ne!(resent[0], &first);
}

/// Sends one message and never hears of it until a time. Returns the indices it went out with.
fn sent_until(session: &mut Session, end: i64) -> Vec<u32> {
    session.send(0, vec![0xfe; 100].into(), Reliability::Reliable, Priority::Normal).unwrap();
    let mut indices = Vec::new();
    for now in (0..=end).step_by(10) {
        session.last_received = now;
        session.tick(now);
        for datagram in std::iter::from_fn(|| session.poll_transmit()) {
            if let Received::Datagram { index, frames } = Received::decode(datagram).unwrap() {
                indices.extend(frames.iter().any(|frame| frame.reliability.is_reliable()).then_some(index));
            }
        }
    }
    indices
}

fn acknowledge(session: &mut Session, now: i64, index: u32) {
    let mut ranges = VecDeque::from([Range { start: index, end: index }]);
    session.receive(now, encode_ranges(false, &mut ranges, 1000)).unwrap();
    session.tick(now);
}

#[test]
fn an_acknowledgement_counts_for_every_index_a_datagram_had() {
    for acknowledged in [[0, 1], [1, 0], [2, 1], [1, 1]] {
        let mut session = session();
        let indices = sent_until(&mut session, 4500);
        assert_eq!(indices.len(), 3);
        assert_eq!(session.earlier_indices.len(), 2);
        // After it was sent for the third time
        acknowledge(&mut session, 4500, indices[acknowledged[0]]);
        assert!(session.sent.is_empty() && session.earlier_indices.is_empty() && session.reliable_window.is_empty());
        assert_eq!(session.window.retransmission_bandwidth(), 0);
        // The way there and back began when that index was sent, 2 seconds after the one before
        let round_trip = 4500 - 2000 * acknowledged[0] as i64;
        assert_eq!(session.window.round_trip(), Some(round_trip as f64));
        // The others arrive as well, and count for nothing
        acknowledge(&mut session, 4510, indices[acknowledged[1]]);
        assert_eq!(session.window.retransmission_bandwidth(), 0);
        assert_eq!(session.window.round_trip(), Some(round_trip as f64));
    }
}

#[test]
fn the_known_indices_of_a_datagram_are_from_all_the_time_it_was_sent() {
    let is_known: Vec<bool> = (0..13)
        .map(|index| {
            let mut session = session();
            let indices = sent_until(&mut session, 25_000);
            assert_eq!((indices.len(), session.earlier_indices.len()), (13, MAX_EARLIER_INDICES));
            acknowledge(&mut session, 25_000, indices[index]);
            assert_eq!(session.sent.is_empty(), session.earlier_indices.is_empty(), "{index}");
            session.sent.is_empty()
        })
        .collect();
    assert!(is_known[0] && is_known[11] && is_known[12], "{is_known:?}");
    assert_eq!(is_known.iter().filter(|known| **known).count(), MAX_EARLIER_INDICES + 1);
    assert!(is_known.windows(2).all(|two| two[0] || two[1]), "nothing is known of a longer time: {is_known:?}");
}

#[test]
fn ignores_acknowledgements_of_what_was_never_sent() {
    let mut session = session();
    session.send(0, vec![0x42].into(), Reliability::Reliable, Priority::Immediate).unwrap();
    session.receive(5, encode_ranges(false, &mut [Range { start: 0, end: 0xff_ffff }].into(), 100)).unwrap();
    session.tick(10);
    assert_eq!((session.sent.len(), session.closed()), (1, None));
    // Backwards
    session.receive(15, encode_ranges(false, &mut [Range { start: 1, end: 0 }].into(), 100)).unwrap();
    assert_eq!(session.closed(), Some(DisconnectReason::BadPacket));
}

#[test]
fn a_reliable_or_ordering_index_too_far_ahead_ends_it() {
    for (index, expected) in [(32_767, None), (32_768, Some(DisconnectReason::BadPacket))] {
        let mut reliable = session();
        reliable.receive(0, datagram(0, vec![frame(index, vec![0x42])])).unwrap();
        assert_eq!(reliable.closed(), expected);
        let mut ordering = session();
        ordering.receive(0, datagram(0, vec![ordered(0, index, vec![0x42])])).unwrap();
        assert_eq!(ordering.closed(), expected);
    }
}

#[test]
fn waits_for_a_gap_however_long_it_stays() {
    let mut session = session();
    session.receive(0, datagram(0, vec![ordered(0, 0, vec![0x40]), ordered(2, 2, vec![0x42])])).unwrap();
    session.tick(5000);
    assert_eq!(session.poll_message().unwrap()[0], 0x40);
    assert_eq!(session.poll_message(), None);
    session.receive(5000, datagram(1, vec![ordered(1, 1, vec![0x41])])).unwrap();
    assert_eq!(session.poll_message().unwrap()[0], 0x41);
    assert_eq!(session.poll_message().unwrap()[0], 0x42);
    assert_eq!(session.ordering_queued_bytes, 0);
}

#[test]
fn but_not_for_longer_than_a_peer_sends_it_again() {
    let mut held = session();
    // It gets on now and then, but one message never does
    let receive = |session: &mut Session, now, index: u32, order| {
        session.last_received = now;
        session.receive(now, datagram(index, vec![ordered(index, order, vec![0x42])])).unwrap();
    };
    receive(&mut held, 0, 0, 1);
    receive(&mut held, 5000, 1, 9);
    for now in (5000..30_000).step_by(1000) {
        held.last_received = now;
        held.tick(now);
    }
    receive(&mut held, 29_000, 2, 0);
    held.tick(30_000);
    assert_eq!(held.closed(), None, "the first one is delivered");
    held.last_received = 34_999;
    held.tick(34_999);
    assert_eq!(held.closed(), None);
    held.tick(35_000);
    assert_eq!(held.closed(), Some(DisconnectReason::OrderingQueueTooLong));
}

#[test]
fn what_is_counted_is_what_it_costs() {
    let mut held = session();
    // Of each message one part with a single byte, and an index as far ahead as possible
    for id in 0..200u16 {
        let part = Part { count: 2, id, index: 0 };
        let index = u32::from(id);
        held.receive(0, datagram(index, vec![Frame { part: Some(part), ..frame(index, vec![0x42]) }])).unwrap();
    }
    assert!(held.unfinished_size() > 200 * 600, "{}", held.unfinished_size());
    let before = held.unfinished_size();
    held.receive(0, datagram(200, vec![frame(32_900, vec![0x42])])).unwrap();
    assert!((4000..=4096).contains(&(held.unfinished_size() - before)));

    // A few lost datagrams are nothing
    let mut lossy = session();
    lossy.receive(0, datagram(500, vec![frame(500, vec![0x42])])).unwrap();
    assert_eq!(lossy.unfinished_size(), 0);
}

#[test]
fn counts_what_is_kept_until_the_peer_has_it() {
    let mut pair = Pair::new();
    pair.send(vec![0x42; 100_000]);
    pair.run(400, |_, _| true);
    assert_eq!((pair.received.len(), pair.server.unacknowledged_bytes()), (1, 0));

    pair.send(vec![0x43; 10_000]);
    pair.run(50, |from_server, _| from_server);
    let datagrams = pair.server.sent.len();
    assert!(datagrams >= 10_000 / MAXIMUM_MTU as usize, "{datagrams}");
    let kept = pair.server.unacknowledged_bytes();
    assert!(kept > 10_000 + datagrams * DATAGRAM_OVERHEAD, "{kept}");
    pair.run(3000, |_, _| true);
    assert_eq!((pair.received.len(), pair.server.unacknowledged_bytes()), (2, 0));
}

#[test]
fn holds_only_so_much_out_of_order() {
    let mut session = session();
    for index in 1..=4096 {
        session.receive(0, datagram(index, vec![ordered(index, index, vec![0x42])])).unwrap();
    }
    session.tick(10);
    assert_eq!(session.closed(), Some(DisconnectReason::OrderingQueueTooLong));
}

#[test]
fn counts_every_message_of_a_repeated_ordering_index() {
    let mut session = session();
    let mut next = 0;
    let mut receive = |session: &mut Session, index: u32, payload: Vec<u8>| {
        session.receive(0, datagram(next, vec![ordered(next, index, payload)])).unwrap();
        next += 1;
    };
    for payload in [vec![0x42], vec![0x43; 1200]] {
        for index in 1..=3000 {
            receive(&mut session, index, payload.clone());
        }
    }
    assert_eq!(session.ordering_queued_bytes, 3000 * (1 + 1200 + 2 * ORDERING_ENTRY_OVERHEAD));

    // The first of an index is delivered. The other one stays, and what is behind it waits for good.
    receive(&mut session, 0, vec![0x41]);
    let delivered: Vec<Bytes> = std::iter::from_fn(|| session.poll_message()).collect();
    assert_eq!(delivered, [vec![0x41], vec![0x42]]);
    let left = 2999 * (1 + 1200 + 2 * ORDERING_ENTRY_OVERHEAD) + 1200 + ORDERING_ENTRY_OVERHEAD;
    assert_eq!(session.ordering_queued_bytes, left);
    session.tick(10);
    assert_eq!(session.closed(), Some(DisconnectReason::OrderingQueueTooLong));
}

#[test]
fn a_count_below_zero_ends_the_session() {
    let mut session = session();
    session.receive(0, datagram(0, vec![ordered(0, 1, vec![0x42])])).unwrap();
    session.ordering_queued_bytes = 0;
    session.receive(0, datagram(1, vec![ordered(1, 0, vec![0x41])])).unwrap();
    session.tick(10);
    assert_eq!(session.closed(), Some(DisconnectReason::OrderingQueueTooLong));
}

#[test]
fn holds_only_so_many_parts_and_drops_old_ones() {
    fn fill(session: &mut Session, now: i64) {
        // Each message lacks its last part
        for id in 0..MAXIMUM_SPLITS_IN_FLIGHT as u16 {
            for index in 0..30 {
                let position = u32::from(id) * 30 + index;
                let part = Part { count: 8192, id, index };
                let frame = Frame { part: Some(part), ..frame(position, vec![0x42; 1200]) };
                session.receive(now, datagram(position, vec![frame])).unwrap();
            }
        }
    }
    let mut held = session();
    fill(&mut held, 0);
    assert!(held.split_queued_bytes > MAXIMUM_SPLITS_IN_FLIGHT * 30 * 1200);
    held.tick(10);
    assert_eq!(held.closed(), Some(DisconnectReason::SplitQueueTooLong));

    let mut given_up = session();
    fill(&mut given_up, 0);
    given_up.last_received = 30_000;
    given_up.tick(30_000);
    assert_eq!((given_up.split_queued_bytes, given_up.closed()), (0, None));
}

#[test]
fn whoever_has_parts_looks_at_the_common_limit_often() {
    let mut session = session();
    session.tick(0);
    assert!(session.due() > 1000, "{}", session.due());
    let part = |index| Part { count: 2, id: 1, index };
    session.receive(5, datagram(0, vec![Frame { part: Some(part(0)), ..frame(0, vec![0x42; 10]) }])).unwrap();
    session.tick(10);
    assert_eq!(session.due(), 10 + UNFINISHED_INTERVAL);
    session.tick(110);
    assert_eq!(session.due(), 110 + UNFINISHED_INTERVAL);
    // Not once it is complete
    session.receive(115, datagram(1, vec![Frame { part: Some(part(1)), ..frame(1, vec![0x42; 10]) }])).unwrap();
    session.tick(120);
    assert!(session.due() > 1000, "{}", session.due());

    // The same for a message that waits for the one before it
    let ordered = Frame { reliability: Reliability::ReliableOrdered, ordering_index: 1, ..frame(2, vec![0x42; 10]) };
    session.receive(125, datagram(2, vec![ordered])).unwrap();
    session.tick(130);
    assert_eq!(session.due(), 130 + UNFINISHED_INTERVAL);
}

#[test]
fn a_part_of_another_message_does_not_end_the_one_in_progress() {
    let mut session = session();
    let part = |count, id, index| Part { count, id, index };
    let frames = |index: u32, part: Part| vec![Frame { part: Some(part), ..frame(index, vec![0x42; 10]) }];
    session.receive(0, datagram(0, frames(0, part(2, 1, 0)))).unwrap();
    session.receive(0, datagram(1, frames(1, part(3, 1, 0)))).unwrap();
    // Java takes this one for the first message, too
    session.receive(0, datagram(2, frames(2, part(2, 257, 0)))).unwrap();
    session.receive(0, datagram(3, frames(3, part(2, 1, 1)))).unwrap();
    session.receive(0, datagram(4, frames(4, part(2, 257, 1)))).unwrap();
    let received: Vec<Bytes> = std::iter::from_fn(|| session.poll_message()).collect();
    assert_eq!(received, [vec![0x42; 20], vec![0x42; 20]]);
    assert_eq!(session.split_queued_bytes, 0);
}

#[test]
fn too_many_split_messages_in_progress_end_it() {
    let mut session = session();
    for id in 0..=256 {
        assert_eq!(session.closed(), None);
        let part = Part { count: 2, id, index: 0 };
        let index = u32::from(id);
        let frame = Frame { part: Some(part), ..frame(index, vec![0x42; 10]) };
        session.receive(0, datagram(index, vec![frame])).unwrap();
    }
    assert_eq!(session.closed(), Some(DisconnectReason::SplitQueueTooLong));
}

#[test]
fn broken_datagrams_end_it() {
    let too_many = Part { count: MAXIMUM_RECEIVED_SPLIT_COUNT as u32 + 1, id: 0, index: 0 };
    for broken in [
        Bytes::from_static(&[0x84, 0, 0, 0, 0x40, 0]),
        datagram(0, vec![Frame { part: Some(too_many), ..frame(0, vec![1]) }]),
        datagram(0, vec![Frame { ordering_channel: 16, ..ordered(0, 0, vec![1]) }]),
        datagram(0, vec![frame(0, vec![])]),
    ] {
        let mut session = session();
        assert!(session.receive(0, broken).is_err());
        assert_eq!(session.closed(), Some(DisconnectReason::BadPacket));
    }
}

#[test]
fn pings_and_times_out() {
    let mut pair = Pair::new();
    pair.run(6000, |_, _| true);
    assert!((5..=20).contains(&pair.server.ping()), "{}", pair.server.ping());
    // Last heard from each other with the ping after 4 seconds
    pair.run(8000, |_, _| false);
    assert_eq!(pair.server.closed(), None);
    pair.run(100, |_, _| false);
    assert_eq!(pair.server.closed(), Some(DisconnectReason::TimedOut));
}

#[test]
fn a_goodbye_reaches_the_other_side() {
    let mut pair = Pair::new();
    pair.server.disconnect(0, DisconnectReason::Disconnected);
    pair.server.disconnect(0, DisconnectReason::TimedOut);
    pair.run(10, |_, _| true);
    assert_eq!(pair.server.closed(), Some(DisconnectReason::Disconnected));
    assert_eq!(pair.client.closed(), Some(DisconnectReason::ClosedByRemotePeer));
}

#[test]
fn only_datagrams_of_the_peer_keep_a_session_open() {
    let mut pair = Pair::new();
    pair.run(20_000, |_, _| true);
    assert_eq!((pair.server.closed(), pair.client.closed()), (None, None));

    // From here on just acknowledgements arrive, while the server keeps sending and resending
    let silent_since = pair.server.last_received;
    for _ in 0..200 {
        pair.send(vec![0xfe; 3000]);
        pair.run(50, |from_server, datagram| from_server || is_ack(datagram));
        if pair.server.closed().is_some() {
            break;
        }
    }
    assert_eq!(pair.server.closed(), Some(DisconnectReason::TimedOut));
    assert!((10_000..=10_050).contains(&(pair.now - silent_since)), "{}", pair.now - silent_since);
}

#[test]
fn a_datagram_is_resent_once_however_often_it_is_reported_lost() {
    let mut pair = Pair::new();
    for _ in 0..200 {
        pair.send(vec![0xfe; 1200]);
    }
    pair.run(1000, |_, _| true);
    for _ in 0..100 {
        pair.send(vec![0xfd; 1200]);
    }
    // They get lost on their way
    pair.run(10, |from_server, _| !from_server);
    let (in_flight, sent) = (pair.server.sent.len(), pair.server.next_datagram);
    assert!(in_flight > 50);

    let all = |end| Range { start: 0, end };
    let mut ranges: VecDeque<Range> = (0..180).map(|more| all(sent - 1 + more * in_flight as u32)).collect();
    let nack = encode_ranges(true, &mut ranges, 1300);
    assert!(ranges.is_empty());
    pair.server.receive(pair.now, nack).unwrap();
    pair.server.tick(pair.now + 10);
    assert!((pair.server.next_datagram - sent) as usize <= in_flight + 50, "{}", pair.server.next_datagram - sent);
}

#[test]
fn counts_what_got_lost_on_both_ways() {
    let mut pair = Pair::new();
    pair.run(1000, |_, _| true);
    assert_eq!((pair.server.resent(), pair.client.missing()), (0, 0));
    pair.send(vec![0xfe; 1200]);
    // Only the first datagram with the message gets lost. The next ones tell the client about it.
    let mut lost = 0;
    pair.run(4000, |from_server, datagram| {
        let is_lost = from_server && lost == 0 && datagram.len() > 1200;
        lost += u64::from(is_lost);
        !is_lost
    });
    assert_eq!((lost, pair.received.len()), (1, 1));
    assert_eq!((pair.server.resent(), pair.client.missing()), (1, 1));
}

#[test]
fn a_late_datagram_is_not_missing_and_a_huge_gap_is_not_believed() {
    let mut session = session();
    for (index, missing) in [(0, 0), (3, 2), (1, 1), (2, 0), (0x10_0000, MOST_MISSING)] {
        session.receive(0, datagram(index, vec![frame(index, vec![0xfe])])).unwrap();
        assert_eq!(session.missing(), missing, "after {index}");
        if session.closed().is_some() {
            break;
        }
    }
}

#[test]
fn parts_without_content_count_too() {
    let mut session = session();
    let mut index = 0;
    for id in 0..32u16 {
        for part in 0..MAXIMUM_RECEIVED_SPLIT_COUNT as u32 - 1 {
            let part = Part { count: MAXIMUM_RECEIVED_SPLIT_COUNT as u32, id, index: part };
            let frame = Frame { part: Some(part), reliability: Reliability::Unreliable, ..frame(0, Vec::new()) };
            session.receive(0, datagram(index, vec![frame])).unwrap();
            index += 1;
        }
        session.tick(0);
    }
    assert_eq!(session.closed(), Some(DisconnectReason::SplitQueueTooLong));
}

#[test]
fn nothing_a_peer_sends_panics() {
    use rand::{rngs::StdRng, Rng, SeedableRng};

    let mut random = StdRng::seed_from_u64(1);
    for _ in 0..3000 {
        let mut pair = Pair::new();
        pair.send(vec![0xfe; 20_000]);
        pair.run(30, |_, _| true);
        for _ in 0..random.gen_range(1..30) {
            let small = random.gen_range(0..300);
            let mut bytes = match random.gen_range(0..3) {
                0 => (0..random.gen_range(0..200)).map(|_| random.gen()).collect::<Vec<u8>>(),
                1 => {
                    let part = Part {
                        count: random.gen_range(0..5),
                        id: random.gen_range(0..3),
                        index: random.gen_range(0..5),
                    };
                    let content = (0..random.gen_range(0..20)).map(|_| random.gen_range(0..32)).collect();
                    let frame =
                        Frame { part: random.gen::<bool>().then_some(part), ..ordered(small, small / 2, content) };
                    datagram(small, vec![frame.clone(), frame]).to_vec()
                }
                _ => {
                    let (start, end) = (random.gen_range(0..40), random.gen_range(0..40));
                    encode_ranges(random.gen(), &mut VecDeque::from([Range { start, end }]), 100).to_vec()
                }
            };
            if random.gen::<bool>() && !bytes.is_empty() {
                let index = random.gen_range(0..bytes.len());
                bytes[index] = random.gen();
            }
            // Broken ones end the session
            let _ = pair.server.receive(pair.now, bytes.into());
            pair.now += random.gen_range(0..20);
            pair.server.tick(pair.now);
            while pair.server.poll_transmit().is_some() || pair.server.poll_message().is_some() {}
        }
    }
}

/// Random numbers that are the same every time.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, end: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) % end
    }
}

/// Two sessions with a network between them that loses, repeats and delays datagrams, so they overtake each other.
struct RoughNetwork {
    now: i64,
    random: Seeded,
    sessions: [Session; 2],
    /// When a datagram arrives, and at which of the sessions.
    under_way: BTreeMap<(i64, u64), (usize, Bytes)>,
    sent: u64,
    received: [Vec<Bytes>; 2],
    /// Milliseconds that a datagram may take longer than another.
    jitter: u64,
    /// Of a hundred datagrams.
    lost: u64,
    repeated: u64,
    /// When the sessions tick, or every 10 ms without it.
    ticks: Option<[Ticks; 2]>,
    ticked: usize,
    /// A hash of each datagram that was sent, and when.
    transcript: Vec<(i64, usize, u64)>,
}

impl RoughNetwork {
    fn new(seed: u64, jitter: u64, lost: u64, repeated: u64) -> Self {
        let sessions = [session(), session()];
        let (under_way, received) = (BTreeMap::new(), [Vec::new(), Vec::new()]);
        Self {
            now: 0,
            random: Seeded(seed),
            sessions,
            under_way,
            sent: 0,
            received,
            jitter,
            lost,
            repeated,
            ticks: None,
            ticked: 0,
            transcript: Vec::new(),
        }
    }

    fn step(&mut self) {
        self.now += 1;
        for (which, session) in self.sessions.iter_mut().enumerate() {
            if self.ticks.as_ref().map_or(self.now % TICK == 0, |ticks| self.now >= ticks[which].next()) {
                session.tick(self.now);
                self.ticked += 1;
                if let Some(ticks) = &mut self.ticks {
                    ticks[which].ticked(self.now, session.due());
                }
            }
        }
        for from in 0..2 {
            while let Some(datagram) = self.sessions[from].poll_transmit() {
                let hash = BuildHasherDefault::<DefaultHasher>::default().hash_one(&datagram);
                self.transcript.push((self.now, from, hash));
                let copies = 1 + u64::from(self.random.below(100) < self.repeated);
                for _ in 0..copies {
                    if self.random.below(100) >= self.lost {
                        let arrives = self.now + 5 + self.random.below(self.jitter + 1) as i64;
                        self.under_way.insert((arrives, self.sent), (1 - from, datagram.clone()));
                        self.sent += 1;
                    }
                }
            }
        }
        while let Some(entry) = self.under_way.first_entry().filter(|entry| entry.key().0 <= self.now) {
            let (to, datagram) = entry.remove();
            self.sessions[to].receive(self.now, datagram).unwrap();
            if let Some(ticks) = &mut self.ticks {
                ticks[to].wake(self.now);
            }
        }
        for (session, received) in self.sessions.iter_mut().zip(&mut self.received) {
            received.extend(std::iter::from_fn(|| session.poll_message()));
        }
    }

    /// Sends a burst from both sides and waits until everything arrived. Returns how long the first message took.
    fn burst(&mut self, sizes: &[usize], patience: i64) -> Result<i64, String> {
        let began = self.now;
        let messages: Vec<Bytes> = sizes
            .iter()
            .enumerate()
            .map(|(number, size)| {
                let mut message = vec![0xfe; *size];
                message[1..5].copy_from_slice(&(number as u32).to_be_bytes());
                message.into()
            })
            .collect();
        for message in &messages {
            for session in &mut self.sessions {
                session.send(self.now, message.clone(), Reliability::ReliableOrdered, Priority::Normal).unwrap();
            }
        }
        for ticks in self.ticks.iter_mut().flatten() {
            ticks.wake(self.now);
        }
        let mut first = None;
        while self.received.iter().any(|received| received.len() < messages.len()) {
            self.step();
            if first.is_none() && !self.received[1].is_empty() {
                first = Some(self.now - began);
            }
            let ended = self.sessions.each_ref().map(Session::closed);
            if ended != [None; 2] || self.now - began > patience {
                let received = self.received.each_ref().map(Vec::len);
                return Err(format!(
                    "{ended:?} after {} ms, {received:?} of {} arrived",
                    self.now - began,
                    messages.len()
                ));
            }
        }
        for received in &mut self.received {
            assert!(std::mem::take(received) == messages, "not the same messages in the same order");
        }
        Ok(first.unwrap())
    }
}

#[test]
fn everything_arrives_once_and_in_order_over_a_rough_network() {
    for (seed, lost, repeated) in [(1, 0, 0), (2, 0, 20), (3, 1, 1), (4, 3, 5), (5, 10, 10), (6, 10, 0)] {
        let mut network = RoughNetwork::new(seed, 15, lost, repeated);
        for burst in 0..4 {
            let sizes: Vec<_> = (0..150).map(|_| 5 + network.random.below(20_000) as usize).collect();
            let result = network.burst(&sizes, 120_000);
            assert!(result.is_ok(), "seed {seed}, burst {burst}: {}", result.unwrap_err());
        }
    }
}

/// Whether a session ticks every 10 ms or only when it has something to do, the same is sent at the same time.
#[test]
fn ticks_that_are_left_out_change_nothing() {
    for (seed, jitter, lost, repeated) in [(1, 0, 0, 0), (2, 30, 2, 3), (3, 60, 10, 10), (4, 15, 30, 0)] {
        let run = |ticks: Option<[Ticks; 2]>| {
            let mut network = RoughNetwork::new(seed, jitter, lost, repeated);
            network.ticks = ticks;
            for size in [5, 200, 5000, 40_000] {
                for count in [1, 3, 40] {
                    // In between nothing is sent for up to seven seconds
                    for _ in 0..network.random.below(7000) {
                        network.step();
                    }
                    network.burst(&vec![size; count], 120_000).unwrap();
                }
            }
            // Those that aren't sent again only take up the bandwidth of one tick, and others can wait behind them
            for reliability in [Reliability::Unreliable, Reliability::ReliableOrdered] {
                for session in &mut network.sessions {
                    for _ in 0..60 {
                        session.send(network.now, vec![0xfe; 1000].into(), reliability, Priority::Normal).unwrap();
                    }
                }
            }
            for ticks in network.ticks.iter_mut().flatten() {
                ticks.wake(network.now);
            }
            for _ in 0..5000 {
                network.step();
            }
            // Then nothing gets through anymore, until both give up
            network.lost = 100;
            while network.sessions.iter().any(|session| session.closed().is_none()) {
                network.step();
            }
            (network.transcript, network.now, network.ticked)
        };
        let (every_tick, end, all) = run(None);
        let (needed, same_end, some) = run(Some([Ticks::new(TICK), Ticks::new(TICK)]));
        assert!(every_tick == needed, "seed {seed}: something else was sent, or at another time");
        assert_eq!(end, same_end);
        println!("seed {seed}: {some} ticks instead of {all}, {} datagrams", needed.len());
        assert!(some < all / 2);
    }
}

/// Java sends it last, as it gets the weight that the queue had reached before it ran empty.
#[test]
fn the_first_message_after_a_pause_goes_first() {
    let mut network = RoughNetwork::new(1, 0, 0, 0);
    let first = network.burst(&[250_000; 60], 10_000).unwrap();
    // More than the 8 MB a peer holds until the message before them arrives
    let second = network.burst(&[250_000; 60], 10_000).unwrap();
    assert!(second <= first, "{second} ms instead of {first} ms");
}

/// The indices have 24 bits on the wire. Java doesn't go on after the last one either.
#[test]
fn indices_start_over() {
    let start = (1 << 24) - 300;
    let mut network = RoughNetwork::new(1, 0, 0, 0);
    for session in &mut network.sessions {
        session.next_datagram = start;
        session.expected_datagram = start;
        session.next_reliable = start;
        session.reliable_window_start = start;
        session.expected_reliable = start;
        session.next_ordered = start + 200;
        session.expected_ordered[0] = start + 200;
    }
    for burst in 0..4 {
        let result = network.burst(&[5000; 60], 12_000);
        assert!(result.is_ok(), "burst {burst}: {}", result.unwrap_err());
    }
}

/// 256 messages later one has the same place in the table of the peer. Java loses that one, too.
#[test]
fn a_part_that_comes_late_costs_no_other_message() {
    let mut pair = Pair::new();
    for size in 0..1500 {
        pair.send(vec![0xfe; 2000 + size % 7]);
    }
    for _ in 0..60 {
        let is_late = pair.now < 300;
        pair.run(100, |from_server, datagram| {
            let holds_it = |frame: &Frame| frame.part.is_some_and(|part| part.id == 700 && part.index == 0);
            !(from_server && is_late && !is_ack(datagram) && sent_frames(datagram).iter().any(holds_it))
        });
    }
    assert_eq!(pair.received.len(), 1500);
}

#[test]
fn a_join_leaves_no_room_behind() {
    let mut pair = Pair::new();
    let parts = 40;
    for _ in 0..300 {
        pair.send(vec![0xfe; 1300 * parts]);
    }
    pair.run(20_000, |_, _| true);
    assert_eq!(pair.received.len(), 300);
    assert!(pair.server.transmits.capacity() <= IDLE_TRANSMITS * 2, "{}", pair.server.transmits.capacity());
    assert!(pair.client.splits.is_empty() && pair.client.splits.capacity() <= IDLE_SPLITS * 2);
}
