//! A session delivers every reliable message once and in order, whatever the network does.

use super::*;

const MTU: usize = 1172;
const ORDERED: Reliability = Reliability::ReliableOrd;

/// The network between two sessions, with a clock of its own.
struct Link {
    a: RakSession,
    b: RakSession,
    now: u64,
    random: u32,
    /// Of ten datagrams, how many get lost, arrive twice or arrive too late
    lost: u32,
    doubled: u32,
    late: u32,
    /// Datagrams on their way: when they arrive, whether `b` gets them, content
    moving: Vec<(u64, bool, Vec<u8>)>,
    largest: usize,
    sent: usize,
}

impl Link {
    fn new() -> Self {
        Self {
            a: RakSession::new(MTU),
            b: RakSession::new(MTU),
            now: 0,
            random: 7,
            lost: 0,
            doubled: 0,
            late: 0,
            moving: Vec::new(),
            largest: 0,
            sent: 0,
        }
    }

    fn one_of_ten(&mut self, count: u32) -> bool {
        self.random = self.random.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (self.random >> 16) % 10 < count
    }

    /// Lets 10 ms pass and returns the messages that `b` read.
    fn step(&mut self) -> Vec<Bytes> {
        self.now += 10;
        self.a.flush(self.now).unwrap();
        self.b.flush(self.now).unwrap();
        for (to_b, datagrams) in [(true, self.a.take_datagrams()), (false, self.b.take_datagrams())] {
            for datagram in datagrams {
                self.largest = self.largest.max(datagram.len());
                self.sent += 1;
                if self.one_of_ten(self.lost) {
                    continue;
                }
                if self.one_of_ten(self.doubled) {
                    self.moving.push((self.now + 25, to_b, datagram.clone()));
                }
                let delay = if self.one_of_ten(self.late) { 45 } else { 15 };
                self.moving.push((self.now + delay, to_b, datagram));
            }
        }
        let (arrived, moving) = std::mem::take(&mut self.moving).into_iter().partition(|(at, ..)| *at <= self.now);
        self.moving = moving;
        for (_, to_b, datagram) in arrived {
            let receiver = if to_b { &mut self.b } else { &mut self.a };
            receiver.receive(datagram.into(), self.now).unwrap();
        }
        self.b.take_messages()
    }

    /// Runs until `b` has read this many messages.
    fn receive(&mut self, count: usize) -> Vec<Bytes> {
        let mut messages = Vec::new();
        for _ in 0..60_000 {
            messages.extend(self.step());
            if messages.len() >= count {
                return messages;
            }
        }
        panic!("only {} of {count} messages arrived within ten minutes", messages.len());
    }
}

/// Mostly small messages, and some that need to be split.
fn messages(count: u32) -> Vec<Bytes> {
    let message = |number: u32| {
        let length = if number % 25 == 0 { 20_000 } else { 4 + number as usize * 7 % 900 };
        let mut message = vec![number as u8; length];
        message[..4].copy_from_slice(&number.to_be_bytes());
        message.into()
    };
    (0..count).map(message).collect()
}

fn send_all(session: &mut RakSession, messages: &[Bytes]) {
    for message in messages {
        session.send(message.clone(), ORDERED, 0).unwrap();
    }
}

#[test]
fn delivers_everything_over_a_bad_link() {
    for (lost, doubled, late) in [(0, 0, 0), (3, 0, 0), (0, 3, 0), (0, 0, 4), (2, 2, 2), (5, 1, 1)] {
        let mut link = Link { lost, doubled, late, ..Link::new() };
        let messages = messages(500);
        send_all(&mut link.a, &messages);
        assert_eq!(link.receive(messages.len()), messages, "lost {lost}, doubled {doubled}, late {late}");
        // Nothing arrives a second time
        assert!((0..300).all(|_| link.step().is_empty()));
    }
}

#[test]
fn immediate_messages_keep_their_order_as_well() {
    let mut link = Link { lost: 3, ..Link::new() };
    let messages = messages(200);
    for message in &messages {
        link.a.send_immediate(message.clone(), ORDERED, 0, 0).unwrap();
    }
    assert_eq!(link.receive(messages.len()), messages);
}

#[test]
fn a_datagram_never_exceeds_the_mtu() {
    let mut link = Link::new();
    // Every size around the ones that just fit
    let messages: Vec<Bytes> = (MTU - 80..MTU + 80).chain([MTU * 3]).map(|size| vec![1; size].into()).collect();
    send_all(&mut link.a, &messages);
    assert_eq!(link.receive(messages.len()), messages);
    assert!(link.largest <= MTU, "{} bytes", link.largest);
}

#[test]
fn small_messages_share_datagrams() {
    let mut link = Link::new();
    // A longer connection may have more in flight
    send_all(&mut link.a, &messages(200));
    link.receive(200);

    let before = link.sent;
    let messages: Vec<Bytes> = (0..100).map(|_| Bytes::from_static(&[2; 40])).collect();
    send_all(&mut link.a, &messages);
    assert_eq!(link.receive(100), messages);
    assert!(link.sent - before < 20, "{} datagrams", link.sent - before);
}

/// Without this window, a Bedrock client drops messages for good that it acknowledged.
#[test]
fn does_not_run_further_ahead_than_the_peer_remembers() {
    let mut session = RakSession::new(MTU);
    let first: Bytes = Bytes::from_static(b"first");
    session.send(first, ORDERED, 0).unwrap();
    session.flush(0).unwrap();
    let mut index = 1;
    session.take_datagrams();
    for _ in 0..10_000 {
        session.send(Bytes::from_static(b"later"), ORDERED, 0).unwrap();
    }
    // Everything but the first datagram gets acknowledged
    for now in 1..5_000 {
        session.flush(now).unwrap();
        for datagram in session.take_datagrams() {
            assert_eq!(datagram[1..4], u32::to_le_bytes(index)[..3], "each has a new index");
            let mut ack = vec![0xc0, 0, 1, 1];
            ack.extend_from_slice(&datagram[1..4]);
            // It carries the first message again
            let is_first = datagram.windows(5).any(|bytes| bytes == b"first");
            if !is_first {
                session.receive(ack.into(), now).unwrap();
            }
            index += 1;
        }
    }
    assert!(session.queued_bytes() >= (10_000 - 4096) * 5, "{} bytes are left", session.queued_bytes());
    assert!(session.queued_bytes() < 10_000 * 5, "it sent some");
}

#[test]
fn acknowledges_a_range_with_both_of_its_ends() {
    let mut receiver = RakSession::new(MTU);
    for index in [0, 1, 2, 5] {
        // An unreliable message of one byte
        receiver.receive(vec![0x84, index, 0, 0, 0, 0, 8, 1].into(), 0).unwrap();
    }
    receiver.flush(0).unwrap();
    let acks = vec![0xc0, 0, 2, 0, 0, 0, 0, 2, 0, 0, 1, 5, 0, 0];
    let nacks = vec![0xa0, 0, 1, 0, 3, 0, 0, 4, 0, 0];
    assert_eq!(receiver.take_datagrams(), [acks, nacks]);
}

#[test]
fn survives_the_overflow_of_the_24_bit_indices() {
    let mut link = Link { lost: 1, ..Link::new() };
    let start = 0xff_ff80;
    link.a.next_datagram = start;
    link.a.next_reliable = start;
    link.a.first_unacknowledged = start;
    link.a.next_order[0] = start;
    link.b.expected_datagram = start;
    link.b.expected_reliable = start;
    link.b.expected_order[0] = start;
    let messages = messages(1000);
    send_all(&mut link.a, &messages);
    assert_eq!(link.receive(messages.len()), messages);
}

#[test]
fn refuses_a_message_that_no_client_would_take() {
    let mut session = RakSession::new(MTU);
    let message = vec![0; MTU * 2048].into();
    assert_eq!(session.send(message, ORDERED, 0), Err(MessageTooLarge));
}

#[test]
fn nonsense_does_not_stop_a_session() {
    let mut link = Link::new();
    let mut random = 99u32;
    for length in 0..2_000 {
        let garbage: Vec<u8> = (0..length % 60)
            .map(|_| {
                random = random.wrapping_mul(1_103_515_245).wrapping_add(12345);
                (random >> 16) as u8
            })
            .collect();
        // A client may be refused for this, but nothing panics
        let _ = RakSession::new(MTU).receive(garbage.into(), 0);
    }
    link.b.receive(Bytes::new(), 0).unwrap();
    send_all(&mut link.a, &messages(3));
    assert_eq!(link.receive(3), messages(3));
}
