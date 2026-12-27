//! One RakNet session: reliability, ordering, splitting, acknowledgements and congestion control.
//!
//! It neither owns a socket nor a clock. Feed it what arrives and the time, and send what
//! [`Session::poll_transmit`] returns.
//!
//! Ported from: org/cloudburstmc/netty/handler/codec/raknet/common/RakSessionCodec.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-raknet/src/main/java/org/cloudburstmc/netty/handler/codec/raknet/common/RakSessionCodec.java

use std::collections::hash_map::{Entry, HashMap};
use std::collections::{BTreeMap, VecDeque};
use std::net::IpAddr;
use std::ops::RangeInclusive;

use bytes::{BufMut, Bytes, BytesMut};

use crate::bit_queue::BitQueue;
use crate::connection::{DisconnectReason, SendError};
use crate::datagram::{encode_ranges, Datagram, Frame, Part, Range, Received};
use crate::protocol::{
    id, ip_header_size, Malformed, ReadExt, Reliability, DATAGRAM_HEADER_SIZE, ENCAPSULATED_HEADER_SIZE,
    MAXIMUM_SPLITS_IN_FLIGHT, MAXIMUM_SPLIT_COUNT, ORDERING_CHANNELS, RELIABLE_WINDOW_SIZE, SESSION_TIMEOUT,
    UDP_HEADER_SIZE,
};
use crate::sliding_window::SlidingWindow;
use crate::split_packet::SplitPacket;
use crate::unfinished;

/// How far reliable and ordering indices may run ahead of what was received so far, as in the Bedrock client.
const MAX_RECEIVE_GAP: i64 = 32_768;
/// Charged per queued ordered message on top of its payload.
const ORDERING_ENTRY_OVERHEAD: usize = 2048;

/// What a sent datagram needs besides its bytes. A list with a frame has room for four.
const DATAGRAM_OVERHEAD: usize = size_of::<Datagram>() + 4 * size_of::<Frame>();
/// How long a message may wait for an earlier one. The peer sends that again until it arrives, so after this time
/// it lost it, or never had it. In Java it waits as long as the session lasts.
const LONGEST_ORDERING_WAIT: i64 = 30_000;
/// What the missing indices may need without being counted. Any loss makes some, and it is over in a moment.
const FREE_MISSING_SIZE: usize = 256;
/// What may wait to be sent to a peer, and what may wait to be read. Java allows 64 MiB, which many slow peers
/// at once could fill the memory with.
pub(crate) const MAX_QUEUED_BYTES: usize = 16 * 1024 * 1024;
const MAX_SPLIT_QUEUED_BYTES: usize = 8 * 1024 * 1024;
const MAX_ORDERING_QUEUED_BYTES: usize = 8 * 1024 * 1024;
/// Split messages there is room for while nothing is split.
const IDLE_SPLITS: usize = 4;
/// A join needs far more room for datagrams than the game after it.
const IDLE_TRANSMITS: usize = 32;
/// How many earlier indices of a datagram are known: the first one, the last one, and others from all the time in
/// between. If the way suddenly takes long, the first acknowledgement that arrives is for one of the first. If the line
/// was gone before that, it is for one from somewhere in the middle.
const MAX_EARLIER_INDICES: usize = 8;
/// What one of them needs, in both lists
const EARLIER_INDEX_SIZE: usize = 32;
const PING_INTERVAL: i64 = 2000;
/// Only for the statistics: how many datagrams a peer can skip with one that count as missing.
const MOST_MISSING: u64 = 1024;
/// How often to look at the limit of all sessions together if this one has something that counts for it.
const UNFINISHED_INTERVAL: i64 = 100;

/// How soon a message is sent among those waiting.
///
/// Ported from: org/cloudburstmc/netty/channel/raknet/RakPriority.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    /// At once, past congestion control. Only for the session's own small messages.
    Immediate,
    High,
    Normal,
    Low,
}

pub struct Session {
    /// Bytes of a UDP payload.
    mtu: usize,
    closed: Option<DisconnectReason>,
    last_received: i64,
    transmits: VecDeque<Bytes>,
    messages: VecDeque<Bytes>,
    window: SlidingWindow,

    next_datagram: u32,
    next_split_id: u16,
    next_reliable: u32,
    next_ordered: u32,
    /// Sorted by weight, then by when they were queued.
    outgoing: BTreeMap<(i64, u64), Frame>,
    queued_frames: u64,
    queued_bytes: usize,
    next_weights: [i64; 4],
    last_minimum_weight: i64,
    /// Datagrams with reliable frames until they are acknowledged.
    sent: BTreeMap<u32, Datagram>,
    /// The index in `sent` for each earlier index of a datagram that was sent again.
    earlier_indices: BTreeMap<u32, u32>,
    /// Sent reliable frames from `reliable_window_start` on, true until acknowledged.
    reliable_window: VecDeque<bool>,
    reliable_window_start: u32,
    /// Parts not acknowledged yet of each split message in flight.
    splits_in_flight: HashMap<u16, u32>,

    incoming_acks: Vec<Range>,
    incoming_nacks: Vec<Range>,
    outgoing_acks: VecDeque<Range>,
    outgoing_nacks: VecDeque<Range>,

    expected_datagram: u32,
    expected_reliable: u32,
    /// Reliable indices from `expected_reliable` on, true if still missing.
    missing_reliable: BitQueue,
    expected_ordered: [u32; ORDERING_CHANNELS],
    /// By ordering index, then by when they arrived. A peer can use an index twice, both are held then.
    ordering_queues: [BTreeMap<(u32, u64), Waiting>; ORDERING_CHANNELS],
    /// Nothing in these queues has been waiting since before that.
    ordering_waits_since: i64,
    /// Messages that were ever put into the ordering queues.
    ordering_queued: u64,
    ordering_queued_bytes: usize,
    /// By their ID. Java only looks at its lowest 8 bits, and loses parts of messages that share them.
    splits: HashMap<u16, SplitPacket>,
    split_queued_bytes: usize,
    /// What this session has of the limit for all of them
    unfinished: unfinished::Share,

    last_tick: i64,
    last_ping_sent: Option<i64>,
    ping: i64,
    /// Datagrams that were sent again, and those of the peer that didn't arrive
    resent: u64,
    missing: u64,
}

/// An ordered message that came before an earlier one
struct Waiting {
    since: i64,
    message: Bytes,
}

impl Session {
    /// `mtu` is what both sides agreed on, with the IP and UDP headers. `now` is in milliseconds.
    pub fn new(mtu: u16, remote: IpAddr, now: i64) -> Self {
        let mtu = payload_mtu(mtu, remote);
        Self {
            mtu,
            closed: None,
            last_received: now,
            transmits: VecDeque::new(),
            messages: VecDeque::new(),
            window: SlidingWindow::new(mtu),
            next_datagram: 0,
            next_split_id: 0,
            next_reliable: 0,
            next_ordered: 0,
            outgoing: BTreeMap::new(),
            queued_frames: 0,
            queued_bytes: 0,
            next_weights: initial_weights(),
            last_minimum_weight: 0,
            sent: BTreeMap::new(),
            earlier_indices: BTreeMap::new(),
            reliable_window: VecDeque::new(),
            reliable_window_start: 0,
            splits_in_flight: HashMap::new(),
            incoming_acks: Vec::new(),
            incoming_nacks: Vec::new(),
            outgoing_acks: VecDeque::new(),
            outgoing_nacks: VecDeque::new(),
            expected_datagram: 0,
            expected_reliable: 0,
            missing_reliable: BitQueue::default(),
            expected_ordered: [0; ORDERING_CHANNELS],
            ordering_queues: Default::default(),
            ordering_waits_since: now,
            ordering_queued: 0,
            ordering_queued_bytes: 0,
            splits: HashMap::new(),
            split_queued_bytes: 0,
            unfinished: unfinished::ALL.share(),
            last_tick: now,
            last_ping_sent: None,
            ping: 0,
            resent: 0,
            missing: 0,
        }
    }

    /// The next datagram to send.
    pub fn poll_transmit(&mut self) -> Option<Bytes> {
        let datagram = self.transmits.pop_front();
        if datagram.is_none() && self.transmits.capacity() > IDLE_TRANSMITS * 2 {
            self.transmits.shrink_to(IDLE_TRANSMITS);
        }
        datagram
    }

    /// The next message that arrived, in order. The session's own messages are handled already.
    pub fn poll_message(&mut self) -> Option<Bytes> {
        self.messages.pop_front()
    }

    /// Why it ended. Send what is left to transmit and drop it.
    pub fn closed(&self) -> Option<DisconnectReason> {
        self.closed
    }

    /// Round trip time in milliseconds, 0 while unknown.
    pub fn ping(&self) -> i64 {
        self.ping
    }

    /// Datagrams that were sent again so far.
    pub fn resent(&self) -> u64 {
        self.resent
    }

    /// Datagrams of the peer that never arrived, or not yet.
    pub fn missing(&self) -> u64 {
        self.missing
    }

    /// Queues a message, or sends it right away with [`Priority::Immediate`].
    pub fn send(
        &mut self,
        now: i64,
        message: Bytes,
        reliability: Reliability,
        priority: Priority,
    ) -> Result<(), SendError> {
        if self.closed.is_some() {
            return Err(SendError::Closed);
        }
        let frames = self.frames(message, reliability)?;
        if priority == Priority::Immediate {
            for frame in frames {
                let mut datagram = Datagram::default();
                self.add_sent(&mut datagram, frame);
                self.send_datagram(now, datagram, true);
            }
            return Ok(());
        }
        let weight = self.next_weight(priority);
        for frame in frames {
            hold(&mut self.queued_bytes, frame.payload.len());
            self.outgoing.insert((weight, self.queued_frames), frame);
            self.queued_frames += 1;
        }
        Ok(())
    }

    /// What the datagrams need that are kept until the peer has them.
    pub fn unacknowledged_bytes(&self) -> usize {
        self.window.unacknowledged_bytes()
            + self.sent.len() * DATAGRAM_OVERHEAD
            + self.earlier_indices.len() * EARLIER_INDEX_SIZE
    }

    /// Bytes that wait to be sent for the first time.
    pub fn queued_bytes(&self) -> usize {
        self.queued_bytes
    }

    /// Takes one datagram of the peer. An error means it is broken and the session has ended.
    pub fn receive(&mut self, now: i64, datagram: Bytes) -> Result<(), Malformed> {
        if self.closed.is_some() {
            return Ok(());
        }
        let result = match Received::decode(datagram) {
            Ok(Received::Datagram { index, frames }) => self.receive_datagram(now, index, frames),
            Ok(Received::Acknowledge { nack, ranges }) => {
                if ranges.iter().any(|range| range.start > range.end) {
                    self.disconnect(now, DisconnectReason::BadPacket);
                } else if nack {
                    self.incoming_nacks.extend(ranges);
                } else {
                    self.incoming_acks.extend(ranges);
                }
                Ok(())
            }
            Ok(Received::Other) => Ok(()),
            Err(error) => Err(error),
        };
        if result.is_err() {
            self.closed.get_or_insert(DisconnectReason::BadPacket);
        }
        result
    }

    /// Checks the limits and sends what is due. To be called every 10 ms, but only has something to do within 10 ms
    /// of a message or datagram, and from [`Self::due`] on.
    pub fn tick(&mut self, now: i64) {
        if self.closed.is_some() {
            return;
        }
        self.last_tick = now;
        if self.queued_bytes > MAX_QUEUED_BYTES {
            return self.disconnect(now, DisconnectReason::QueueTooLong);
        }
        // First drop what the peer gave up on, so that it does not count against it
        for (_, split) in self.splits.extract_if(|_, split| split.expired(now)) {
            release(&mut self.split_queued_bytes, split.size());
        }
        if self.split_queued_bytes > MAX_SPLIT_QUEUED_BYTES {
            return self.disconnect(now, DisconnectReason::SplitQueueTooLong);
        }
        if self.ordering_queued_bytes > MAX_ORDERING_QUEUED_BYTES {
            return self.disconnect(now, DisconnectReason::OrderingQueueTooLong);
        }
        if self.waits_too_long(now) {
            return self.disconnect(now, DisconnectReason::OrderingQueueTooLong);
        }
        if self.unfinished.update(self.unfinished_size()) {
            return self.disconnect(now, DisconnectReason::SplitQueueTooLong);
        }
        if now - self.last_received >= SESSION_TIMEOUT.as_millis() as i64 {
            return self.disconnect(now, DisconnectReason::TimedOut);
        }
        if self.last_ping_sent.is_none_or(|sent| sent + PING_INTERVAL < now) {
            self.last_ping_sent = Some(now);
            let mut ping = BytesMut::with_capacity(9);
            ping.put_u8(id::CONNECTED_PING);
            ping.put_i64(now);
            self.send_own(now, ping, Reliability::Unreliable);
        }
        self.flush(now);
    }

    /// What waits for something that is still missing
    fn unfinished_size(&self) -> usize {
        let missing = self.missing_reliable.size();
        let missing = if missing > FREE_MISSING_SIZE { missing } else { 0 };
        self.split_queued_bytes.saturating_add(self.ordering_queued_bytes).saturating_add(missing)
    }

    /// Whether an ordered message has been waiting for an earlier one for too long. Only looks at all of them if that
    /// is possible, which isn't more often than that.
    fn waits_too_long(&mut self, now: i64) -> bool {
        if self.ordering_queued_bytes == 0 || now - self.ordering_waits_since < LONGEST_ORDERING_WAIT {
            return false;
        }
        let since = self.ordering_queues.iter().flat_map(BTreeMap::values).map(|waiting| waiting.since).min();
        self.ordering_waits_since = since.unwrap_or(now);
        now - self.ordering_waits_since >= LONGEST_ORDERING_WAIT
    }

    /// When to tick next, right after a tick, if nothing is sent or received until then.
    pub fn due(&self) -> i64 {
        // Unreliable messages only take up the bandwidth of one tick, so more can go in the next one. Everything else
        // that is queued waits for acknowledgements, and the limits of this session only change with what comes and
        // goes. The one for all sessions also changes with what others get, so whoever has a part of it looks again.
        if self.outgoing.values().next().is_some_and(|frame| self.can_send(frame, self.window.transmission_bandwidth()))
        {
            return 0;
        }
        let mut ping = self.last_ping_sent.map_or(0, |sent| sent + PING_INTERVAL + 1);
        if self.unfinished_size() > 0 {
            ping = ping.min(self.last_tick + UNFINISHED_INTERVAL);
        }
        let timeout = self.last_received + SESSION_TIMEOUT.as_millis() as i64;
        let resends = self.sent.values().map(|datagram| datagram.next_send);
        let splits = self.splits.values().map(SplitPacket::expires);
        resends.chain(splits).fold(ping.min(timeout), i64::min)
    }

    /// Tells the peer and ends the session.
    pub fn disconnect(&mut self, now: i64, reason: DisconnectReason) {
        if self.closed.is_some() {
            return;
        }
        let mut notification = BytesMut::with_capacity(1);
        notification.put_u8(id::DISCONNECTION_NOTIFICATION);
        self.send_own(now, notification, Reliability::Reliable);
        self.closed = Some(reason);
    }

    /// Ends the session with a message outside of it.
    pub(crate) fn refuse(&mut self, message: Bytes, reason: DisconnectReason) {
        self.transmits.push_back(message);
        self.closed.get_or_insert(reason);
    }

    /// Sends one of the small messages the protocol itself needs.
    pub(crate) fn send_own(&mut self, now: i64, message: BytesMut, reliability: Reliability) {
        self.send(now, message.freeze(), reliability, Priority::Immediate)
            .expect("an open session sends a small message");
    }

    fn receive_datagram(&mut self, now: i64, index: u32, frames: Vec<Frame>) -> Result<(), Malformed> {
        self.last_received = now;
        let index = nearest(index, self.expected_datagram);
        if index >= self.expected_datagram {
            if index > self.expected_datagram {
                self.outgoing_nacks.push_back(Range { start: self.expected_datagram, end: index - 1 });
                // A peer can skip as many as it likes
                self.missing += u64::from(index - self.expected_datagram).min(MOST_MISSING);
            }
            self.expected_datagram = index + 1;
        } else {
            // It was only late
            self.missing = self.missing.saturating_sub(1);
        }
        self.outgoing_acks.push_back(Range { start: index, end: index });

        for frame in frames {
            if frame.reliability.is_reliable() {
                match self.is_new_reliable(frame.reliable_index) {
                    Some(true) => {}
                    Some(false) => continue,
                    None => {
                        self.disconnect(now, DisconnectReason::BadPacket);
                        return Ok(());
                    }
                }
            }
            let payload = match frame.part {
                Some(part) => match self.reassemble(now, part, &frame.payload)? {
                    Some(message) => message,
                    None => continue,
                },
                None => frame.payload,
            };
            if frame.reliability.is_ordered() {
                self.receive_ordered(now, frame.ordering_channel, frame.ordering_index, payload)?;
            } else {
                self.deliver(now, payload)?;
            }
            if self.closed.is_some() {
                return Ok(());
            }
        }
        Ok(())
    }

    /// Marks a reliable frame as received. `None` if it is too far ahead to be real.
    fn is_new_reliable(&mut self, index: u32) -> Option<bool> {
        let missed = i64::from(nearest(index, self.expected_reliable)) - i64::from(self.expected_reliable);
        if missed >= MAX_RECEIVE_GAP {
            return None;
        }
        let Ok(missed) = usize::try_from(missed) else {
            return Some(false);
        };
        if missed == 0 {
            self.expected_reliable += 1;
            self.missing_reliable.pop_front();
        } else if self.missing_reliable.get(missed) == Some(false) {
            return Some(false);
        } else {
            self.missing_reliable.fill_to(missed + 1);
            self.missing_reliable.set(missed, false);
        }
        while self.missing_reliable.get(0) == Some(false) {
            self.missing_reliable.pop_front();
            self.expected_reliable += 1;
        }
        Some(true)
    }

    fn reassemble(&mut self, now: i64, part: Part, payload: &Bytes) -> Result<Option<Bytes>, Malformed> {
        let in_progress = self.splits.len();
        let (before, split) = match self.splits.entry(part.id) {
            // An unrelated message has the ID. Rather lose this part than one in progress.
            Entry::Occupied(split) if !split.get().matches(part) => return Ok(None),
            Entry::Occupied(split) => (split.get().size(), split.into_mut()),
            Entry::Vacant(_) if in_progress >= MAXIMUM_SPLITS_IN_FLIGHT => {
                // The part is acknowledged already, so without it the message would never arrive
                self.disconnect(now, DisconnectReason::SplitQueueTooLong);
                return Ok(None);
            }
            Entry::Vacant(entry) => (0, entry.insert(SplitPacket::new(part, now)?)),
        };
        let message = split.add(part, payload)?;
        hold(&mut self.split_queued_bytes, split.size() - before);
        if message.is_some() {
            release(&mut self.split_queued_bytes, split.size());
            self.splits.remove(&part.id);
            if self.splits.is_empty() && self.splits.capacity() > IDLE_SPLITS * 2 {
                self.splits.shrink_to(IDLE_SPLITS);
            }
        }
        Ok(message)
    }

    fn receive_ordered(&mut self, now: i64, channel: u8, index: u32, message: Bytes) -> Result<(), Malformed> {
        let channel = usize::from(channel);
        let Some(&expected) = self.expected_ordered.get(channel) else {
            return Err(Malformed("unknown ordering channel"));
        };
        let index = nearest(index, expected);
        let distance = i64::from(index) - i64::from(expected);
        if distance >= MAX_RECEIVE_GAP {
            self.disconnect(now, DisconnectReason::BadPacket);
            return Ok(());
        }
        if distance > 0 {
            hold(&mut self.ordering_queued_bytes, message.len() + ORDERING_ENTRY_OVERHEAD);
            if self.ordering_queues.iter().all(BTreeMap::is_empty) {
                self.ordering_waits_since = now;
            }
            self.ordering_queues[channel].insert((index, self.ordering_queued), Waiting { since: now, message });
            self.ordering_queued += 1;
            return Ok(());
        }
        if distance < 0 {
            return Ok(()); // Already had it
        }
        self.expected_ordered[channel] += 1;
        self.deliver(now, message)?;
        while let Some(entry) = self.ordering_queues[channel].first_entry() {
            // Also at a second message of an index that was delivered. It stays, so the limit ends such a session.
            if entry.key().0 != self.expected_ordered[channel] {
                break;
            }
            let message = entry.remove().message;
            release(&mut self.ordering_queued_bytes, message.len() + ORDERING_ENTRY_OVERHEAD);
            self.expected_ordered[channel] += 1;
            self.deliver(now, message)?;
        }
        Ok(())
    }

    fn deliver(&mut self, now: i64, mut message: Bytes) -> Result<(), Malformed> {
        if self.closed.is_some() {
            return Ok(());
        }
        match message.first() {
            None => return Err(Malformed("empty message")),
            Some(&id::CONNECTED_PING) => {
                message.u8()?;
                let mut pong = BytesMut::with_capacity(17);
                pong.put_u8(id::CONNECTED_PONG);
                pong.put_u64(message.u64()?);
                pong.put_i64(now);
                self.send_own(now, pong, Reliability::Unreliable);
            }
            Some(&id::CONNECTED_PONG) => {
                message.u8()?;
                let sent = message.u64()? as i64;
                if self.last_ping_sent == Some(sent) {
                    self.ping = now - sent;
                }
            }
            Some(&id::DISCONNECTION_NOTIFICATION) => self.closed = Some(DisconnectReason::ClosedByRemotePeer),
            Some(_) => self.messages.push_back(message),
        }
        Ok(())
    }

    fn flush(&mut self, now: i64) {
        for range in std::mem::take(&mut self.incoming_acks) {
            while let Some(datagram) = self.take_acknowledged(range) {
                self.window.on_ack(now, &datagram, self.next_datagram);
                self.acknowledge(&datagram);
            }
        }
        // Resent after all ranges were read. Other ranges could cover the new indices too, and one
        // datagram would make this side send everything in flight hundreds of times.
        let mut lost = Vec::new();
        for range in std::mem::take(&mut self.incoming_nacks) {
            while let Some(datagram) = self.take_sent(range) {
                self.window.on_nack();
                lost.push(datagram);
            }
        }
        for datagram in lost {
            self.send_again(now, datagram);
        }
        while !self.outgoing_acks.is_empty() {
            let acks = encode_ranges(false, &mut self.outgoing_acks, self.mtu - DATAGRAM_HEADER_SIZE);
            self.transmits.push_back(acks);
        }
        while !self.outgoing_nacks.is_empty() {
            let nacks = encode_ranges(true, &mut self.outgoing_nacks, self.mtu - DATAGRAM_HEADER_SIZE);
            self.transmits.push_back(nacks);
        }
        self.send_stale_datagrams(now);
        self.send_queued(now);
    }

    /// The indices of a range, unless it names some that were never sent.
    fn sent_indices(&self, range: Range) -> Option<RangeInclusive<u32>> {
        let [start, end] = [range.start, range.end].map(|index| nearest(index, self.next_datagram));
        (start <= end && end < self.next_datagram).then_some(start..=end)
    }

    /// The next unacknowledged datagram in the range.
    fn take_sent(&mut self, range: Range) -> Option<Datagram> {
        let index = *self.sent.range(self.sent_indices(range)?).next()?.0;
        self.sent.remove(&index)
    }

    /// The next datagram the peer has, with the index and time of the one that arrived.
    ///
    /// **Differs from Java on purpose.** `sendDatagram` of Java's session forgets an index once the datagram was sent
    /// again, so only an acknowledgement for the last one counts. When the way takes longer than Java waits, every
    /// acknowledgement is for an index before that. Then nothing counts as arrived, the round trip is never measured
    /// again, so Java never waits for longer, and nothing new is sent for good. Here each of the indices that are still
    /// known counts, with the time it was sent at. What goes over the line stays as in Java.
    fn take_acknowledged(&mut self, range: Range) -> Option<Datagram> {
        let mut datagram = self.take_sent(range).or_else(|| {
            let (&earlier, index) = self.earlier_indices.range(self.sent_indices(range)?).next()?;
            let mut datagram = self.sent.remove(index)?;
            (datagram.index, datagram.send_time) = *datagram.earlier.iter().find(|(index, _)| *index == earlier)?;
            Some(datagram)
        })?;
        for (index, _) in datagram.earlier.drain(..) {
            self.earlier_indices.remove(&index);
        }
        Some(datagram)
    }

    fn acknowledge(&mut self, datagram: &Datagram) {
        for frame in datagram.frames.iter().filter(|frame| frame.reliability.is_reliable()) {
            let position = frame.reliable_index.wrapping_sub(self.reliable_window_start) as usize;
            if let Some(unacknowledged) = self.reliable_window.get_mut(position) {
                *unacknowledged = false;
            }
            if let Some(part) = frame.part {
                if let Some(left) = self.splits_in_flight.get_mut(&part.id) {
                    *left -= 1;
                    if *left == 0 {
                        self.splits_in_flight.remove(&part.id);
                    }
                }
            }
        }
        while self.reliable_window.front() == Some(&false) {
            self.reliable_window.pop_front();
            self.reliable_window_start += 1;
        }
    }

    fn send_stale_datagrams(&mut self, now: i64) {
        let mut bandwidth = self.window.retransmission_bandwidth();
        let mut stale = Vec::new();
        for (&index, datagram) in &self.sent {
            if datagram.next_send > now {
                continue;
            }
            bandwidth -= datagram.size() as i64;
            if bandwidth < 0 {
                break;
            }
            stale.push(index);
        }
        if stale.is_empty() {
            return;
        }
        for index in stale {
            let datagram = self.sent.remove(&index).expect("found above");
            self.send_again(now, datagram);
        }
        self.window.on_resend(self.next_datagram);
    }

    /// Whether a frame that waits can go with so much bandwidth left.
    fn can_send(&self, frame: &Frame, bandwidth: i64) -> bool {
        // The peer would drop what is past these limits, so wait for acknowledgements
        let is_past_limits = frame.reliability.is_reliable()
            && (self.reliable_window.len() >= RELIABLE_WINDOW_SIZE
                || frame.part.is_some_and(|part| must_wait(part.id, &self.splits_in_flight)));
        bandwidth >= frame.size() as i64 && !is_past_limits
    }

    fn send_queued(&mut self, now: i64) {
        let mut bandwidth = self.window.transmission_bandwidth();
        let mut datagram = Datagram::default();
        while self.outgoing.values().next().is_some_and(|frame| self.can_send(frame, bandwidth)) {
            let Some((_, frame)) = self.outgoing.pop_first() else { break };
            bandwidth -= frame.size() as i64;
            release(&mut self.queued_bytes, frame.payload.len());
            if datagram.size() + frame.size() > self.mtu - DATAGRAM_HEADER_SIZE {
                self.send_datagram(now, std::mem::take(&mut datagram), true);
            }
            self.add_sent(&mut datagram, frame);
        }
        if !datagram.frames.is_empty() {
            self.send_datagram(now, datagram, true);
        }
    }

    /// Puts a frame into a datagram that has room for it. Reliable indices are only given out here, so they
    /// go out in order whatever the priority.
    fn add_sent(&mut self, datagram: &mut Datagram, mut frame: Frame) {
        if frame.reliability.is_reliable() {
            frame.reliable_index = self.next_reliable;
            self.next_reliable += 1;
            self.reliable_window.push_back(true);
            if let Some(part) = frame.part {
                self.splits_in_flight.entry(part.id).or_insert(part.count);
            }
        }
        datagram.try_add(frame, self.mtu).expect("frames are split to fit into one datagram");
    }

    /// Sends a datagram with a new index, but the peer can still acknowledge the ones it had.
    fn send_again(&mut self, now: i64, mut datagram: Datagram) {
        if datagram.earlier.len() == MAX_EARLIER_INDICES {
            // The one that is missed the least, as the ones around it were sent at nearly the same time
            let time = |index: usize| datagram.earlier[index].1;
            let around = |index: &usize| time(index + 1) - time(index - 1);
            let closest = (1..MAX_EARLIER_INDICES - 1).min_by_key(around).unwrap_or(1);
            self.earlier_indices.remove(&datagram.earlier.remove(closest).0);
        }
        // Most are only sent again once, and this would make room for four
        datagram.earlier.reserve_exact(1);
        datagram.earlier.push((datagram.index, datagram.send_time));
        self.earlier_indices.extend(datagram.earlier.iter().map(|&(index, _)| (index, self.next_datagram)));
        self.send_datagram(now, datagram, false);
    }

    fn send_datagram(&mut self, now: i64, mut datagram: Datagram, first_time: bool) {
        datagram.index = self.next_datagram;
        self.next_datagram += 1;
        self.resent += u64::from(!first_time);
        // Also on resends, as an acknowledgement of the new index can only answer this transmission
        datagram.send_time = now;
        self.transmits.push_back(datagram.encode());
        if datagram.frames.iter().any(|frame| frame.reliability.is_reliable()) {
            datagram.next_send = now + self.window.retransmission_timeout();
            if first_time {
                self.window.on_reliable_send(&datagram);
            }
            self.sent.insert(datagram.index, datagram);
        }
    }

    fn frames(&mut self, message: Bytes, mut reliability: Reliability) -> Result<Vec<Frame>, SendError> {
        if matches!(message.first(), None | Some(0xc0)) {
            return Err(SendError::Invalid);
        }
        let part_size = part_size(self.mtu);
        let count = message.len().div_ceil(part_size);
        if count > MAXIMUM_SPLIT_COUNT {
            // Refused before taking a split ID or ordering index, so the session carries on
            return Err(SendError::TooLarge { size: message.len(), max: MAXIMUM_SPLIT_COUNT * part_size });
        }
        let mut part = None;
        if count > 1 {
            reliability = reliability.for_split();
            part = Some(Part { count: count as u32, id: self.next_split_id, index: 0 });
            self.next_split_id = self.next_split_id.wrapping_add(1);
        }
        let ordering_index = self.next_ordered;
        if reliability.is_ordered() {
            self.next_ordered += 1;
        }
        Ok((0..count)
            .map(|index| Frame {
                reliability,
                reliable_index: 0,
                ordering_index,
                ordering_channel: 0,
                part: part.map(|part| Part { index: index as u32, ..part }),
                payload: message.slice(index * part_size..message.len().min((index + 1) * part_size)),
            })
            .collect())
    }

    fn next_weight(&mut self, priority: Priority) -> i64 {
        let level = priority as i64;
        let step = 1 << level;
        let mut next = self.next_weights[level as usize];
        if self.outgoing.is_empty() {
            self.next_weights = initial_weights();
            // Java still gives this message the weight from before the pause. It then goes out after all that follow it,
            // and the peer has to hold those until it arrives, or ends the session as they are too many.
            next = self.next_weights[level as usize];
        } else if next >= self.last_minimum_weight {
            next = self.last_minimum_weight + step * level + level;
            self.next_weights[level as usize] = next + step * (level + 1) + level;
        }
        self.last_minimum_weight = next - step * level + level;
        next
    }
}

/// Adds to a count of queued bytes.
fn hold(count: &mut usize, size: usize) {
    *count = count.saturating_add(size);
}

/// Takes from a count of queued bytes. One that would fall below zero is wrong and no longer limits anything, so it
/// becomes the maximum, which ends the session at the next tick.
fn release(count: &mut usize, size: usize) {
    *count = count.checked_sub(size).unwrap_or(usize::MAX);
}

/// Whether the peer could lose parts of this split message if its first one is sent now. Java only counts how many
/// are in flight. As a receiver it finds them by the lowest 8 bits of their ID, so they also have to be close together.
/// Messages of the same priority go out one after the other, so none waits for one that is queued behind it.
fn must_wait(id: u16, in_flight: &HashMap<u16, u32>) -> bool {
    let is_far = |other: &u16| usize::from((id.wrapping_sub(*other) as i16).unsigned_abs()) >= MAXIMUM_SPLITS_IN_FLIGHT;
    !in_flight.contains_key(&id) && (in_flight.len() >= MAXIMUM_SPLITS_IN_FLIGHT || in_flight.keys().any(is_far))
}

/// The index nearest to another one that ends with these 24 bits, as nothing more of it is sent. This is how RakNet
/// itself, and so the Bedrock client, goes on when the indices start over after some days. Java does not go on.
fn nearest(index: u32, to: u32) -> u32 {
    let distance = (index.wrapping_sub(to) << 8) as i32 >> 8;
    // Before the first one there is nothing, so that is far ahead
    to.checked_add_signed(distance).unwrap_or(index)
}

fn initial_weights() -> [i64; 4] {
    std::array::from_fn(|level| ((1 << level) * level + level) as i64)
}

fn payload_mtu(mtu: u16, remote: IpAddr) -> usize {
    usize::from(mtu) - UDP_HEADER_SIZE - ip_header_size(remote)
}

/// Message bytes one part carries.
fn part_size(payload_mtu: usize) -> usize {
    payload_mtu - ENCAPSULATED_HEADER_SIZE - DATAGRAM_HEADER_SIZE
}

/// The largest message a session with this MTU sends.
pub(crate) fn max_message_size(mtu: u16, remote: IpAddr) -> usize {
    MAXIMUM_SPLIT_COUNT * part_size(payload_mtu(mtu, remote))
}

#[cfg(test)]
mod tests;
