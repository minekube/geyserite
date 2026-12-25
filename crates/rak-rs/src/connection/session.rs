//! The order and reliability of one RakNet connection: what is in flight, what has to be sent
//! again and what still has to arrive before the next message can be read.
//!
//! It has neither a socket nor a clock, the caller passes the time in milliseconds.
//!
//! Ported from: org/cloudburstmc/netty/handler/codec/raknet/common/RakSessionCodec.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-raknet/src/main/java/org/cloudburstmc/netty/handler/codec/raknet/common/RakSessionCodec.java

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use bytes::{Buf, BufMut, Bytes};

use super::window::SlidingWindow;
use crate::protocol::frame::{Frame, Part};
use crate::protocol::reliability::Reliability;

const CHANNELS: usize = 16;
const DATAGRAM_HEADER_SIZE: usize = 4;
const MAXIMUM_FRAME_HEADER_SIZE: usize = 28;
/// Most parts a sent message may have. A Bedrock client drops a larger one after acknowledging it.
const MAXIMUM_SPLIT_COUNT: usize = 2048;
const MAXIMUM_RECEIVED_SPLIT_COUNT: u32 = 8192;
/// Reliable messages in flight from the lowest unacknowledged one on. A Bedrock client drops what
/// comes later after acknowledging it, so it would be lost and the channel would stall.
const RELIABLE_WINDOW_SIZE: usize = 4096;
/// Split messages in flight. A Bedrock client drops the parts of any further one.
const MAXIMUM_SPLITS_IN_FLIGHT: usize = 256;
const MAXIMUM_RECEIVE_GAP: i32 = 32768;
const SPLIT_TIMEOUT: u64 = 30_000;

const MAXIMUM_QUEUED_BYTES: usize = 64 * 1024 * 1024;
const MAXIMUM_SPLIT_BYTES: usize = 8 * 1024 * 1024;
const MAXIMUM_EARLY_BYTES: usize = 8 * 1024 * 1024;
/// Counted for each message that waits for an earlier one, on top of its content.
const EARLY_MESSAGE_OVERHEAD: usize = 2048;

const FLAG_VALID: u8 = 0x80;
const FLAG_ACK: u8 = 0x40;
const FLAG_NACK: u8 = 0x20;
const FLAG_CONTINUOUS_SEND: u8 = 0x08;
const FLAG_NEEDS_B_AND_AS: u8 = 0x04;

/// Why a session cannot go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    BadPacket,
    QueueTooLong,
    SplitQueueTooLong,
    OrderingQueueTooLong,
}

/// The message needs more parts than a client takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageTooLarge;

/// Consecutive datagrams, both ends included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Range {
    start: u32,
    end: u32,
}

#[derive(Debug, Default)]
struct Datagram {
    frames: Vec<Frame>,
    sent_at: u64,
    resend_at: u64,
}

impl Datagram {
    fn size(&self) -> usize {
        DATAGRAM_HEADER_SIZE + self.frames.iter().map(Frame::size).sum::<usize>()
    }

    fn encode(&self, index: u32) -> Vec<u8> {
        let mut flags = FLAG_VALID | FLAG_NEEDS_B_AND_AS;
        if self.frames.iter().any(|frame| frame.part.is_some()) {
            flags |= FLAG_CONTINUOUS_SEND;
        }
        let mut bytes = Vec::with_capacity(self.size());
        bytes.put_u8(flags);
        bytes.put_uint_le(u64::from(index & 0xff_ffff), 3);
        self.frames.iter().for_each(|frame| frame.write(&mut bytes));
        bytes
    }
}

/// A split message that is still missing parts.
#[derive(Debug)]
struct Reassembly {
    count: u32,
    parts: BTreeMap<u32, Bytes>,
    bytes: usize,
    created: u64,
}

pub struct RakSession {
    /// Bytes a datagram may have, without the headers of IP and UDP
    mtu: usize,

    // Sending
    window: SlidingWindow,
    outgoing: VecDeque<Frame>,
    outgoing_bytes: usize,
    next_datagram: u32,
    next_reliable: u32,
    next_order: [u32; CHANNELS],
    next_split: u16,
    /// Reliable datagrams that were not acknowledged yet, by index
    sent: BTreeMap<u32, Datagram>,
    /// Whether the reliable messages from `first_unacknowledged` on are still in flight
    in_flight: VecDeque<bool>,
    first_unacknowledged: u32,
    /// Parts in flight, by the ID of the split message
    splits_in_flight: HashMap<u16, usize>,

    // Receiving
    expected_datagram: u32,
    expected_reliable: u32,
    /// Reliable indices that came ahead of `expected_reliable`
    early_reliable: BTreeSet<u32>,
    expected_order: [u32; CHANNELS],
    early_messages: [BTreeMap<u32, Bytes>; CHANNELS],
    early_bytes: usize,
    splits: HashMap<u16, Reassembly>,
    split_bytes: usize,
    acks: Vec<Range>,
    nacks: Vec<Range>,

    /// To be sent to the peer
    datagrams: Vec<Vec<u8>>,
    /// Complete and in order
    messages: Vec<Bytes>,
}

impl RakSession {
    pub fn new(mtu: usize) -> Self {
        Self {
            mtu,
            window: SlidingWindow::new(mtu),
            outgoing: VecDeque::new(),
            outgoing_bytes: 0,
            next_datagram: 0,
            next_reliable: 0,
            next_order: [0; CHANNELS],
            next_split: 0,
            sent: BTreeMap::new(),
            in_flight: VecDeque::new(),
            first_unacknowledged: 0,
            splits_in_flight: HashMap::new(),
            expected_datagram: 0,
            expected_reliable: 0,
            early_reliable: BTreeSet::new(),
            expected_order: [0; CHANNELS],
            early_messages: Default::default(),
            early_bytes: 0,
            splits: HashMap::new(),
            split_bytes: 0,
            acks: Vec::new(),
            nacks: Vec::new(),
            datagrams: Vec::new(),
            messages: Vec::new(),
        }
    }

    /// Changes the size of the datagrams, which only works before the first message.
    pub fn set_mtu(&mut self, mtu: usize) {
        if self.next_datagram == 0 && self.outgoing.is_empty() {
            self.mtu = mtu;
            self.window = SlidingWindow::new(mtu);
        }
    }

    pub fn take_datagrams(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.datagrams)
    }

    pub fn take_messages(&mut self) -> Vec<Bytes> {
        std::mem::take(&mut self.messages)
    }

    /// Bytes that wait for their first transmission.
    pub fn queued_bytes(&self) -> usize {
        self.outgoing_bytes
    }

    /// Queues a message for the next [`flush`](Self::flush).
    pub fn send(&mut self, message: Bytes, reliability: Reliability, channel: u8) -> Result<(), MessageTooLarge> {
        for frame in self.split(message, reliability, channel)? {
            self.outgoing_bytes += frame.body.len();
            self.outgoing.push_back(frame);
        }
        Ok(())
    }

    /// Sends a message ahead of the queue and without regard to congestion.
    pub fn send_immediate(
        &mut self,
        message: Bytes,
        reliability: Reliability,
        channel: u8,
        now: u64,
    ) -> Result<(), MessageTooLarge> {
        for mut frame in self.split(message, reliability, channel)? {
            self.track(&mut frame);
            self.transmit_new(vec![frame], now);
        }
        Ok(())
    }

    /// Acknowledges what arrived, repeats what got lost and sends as much of the queue as fits.
    pub fn flush(&mut self, now: u64) -> Result<(), Fault> {
        self.splits.retain(|_, split| {
            let expired = now.saturating_sub(split.created) >= SPLIT_TIMEOUT;
            if expired {
                self.split_bytes -= split.bytes;
            }
            !expired
        });
        if self.outgoing_bytes > MAXIMUM_QUEUED_BYTES {
            return Err(Fault::QueueTooLong);
        }
        if self.split_bytes > MAXIMUM_SPLIT_BYTES {
            return Err(Fault::SplitQueueTooLong);
        }
        if self.early_bytes > MAXIMUM_EARLY_BYTES {
            return Err(Fault::OrderingQueueTooLong);
        }

        let acks = std::mem::take(&mut self.acks);
        self.acknowledge(FLAG_ACK, &acks);
        let nacks = std::mem::take(&mut self.nacks);
        self.acknowledge(FLAG_NACK, &nacks);
        self.send_stale(now);
        self.send_queued(now);
        Ok(())
    }

    /// Reads a datagram of the peer. One that makes no sense is ignored.
    pub fn receive(&mut self, mut datagram: Bytes, now: u64) -> Result<(), Fault> {
        let Some(&flags) = datagram.first() else { return Ok(()) };
        if flags & FLAG_VALID == 0 {
            return Ok(());
        }
        if flags & (FLAG_ACK | FLAG_NACK) != 0 {
            return self.receive_acknowledgement(datagram, flags & FLAG_NACK != 0, now);
        }
        if datagram.len() < DATAGRAM_HEADER_SIZE {
            return Ok(());
        }
        datagram.advance(1);
        let index = datagram.get_uint_le(3) as u32;
        let mut frames = Vec::new();
        while !datagram.is_empty() {
            match Frame::read(&mut datagram) {
                Some(frame) => frames.push(frame),
                None => return Ok(()),
            }
        }

        let missed = distance(index, self.expected_datagram);
        let index = self.expected_datagram.wrapping_add_signed(missed);
        if missed > 0 {
            self.nacks.push(Range { start: self.expected_datagram, end: index - 1 });
        }
        if missed >= 0 {
            self.expected_datagram = index + 1;
        }
        match self.acks.last_mut() {
            Some(last) if last.end + 1 == index => last.end = index,
            _ => self.acks.push(Range { start: index, end: index }),
        }
        frames.into_iter().try_for_each(|frame| self.receive_frame(frame, now))
    }

    fn receive_frame(&mut self, frame: Frame, now: u64) -> Result<(), Fault> {
        if frame.reliability.is_reliable() {
            let ahead = distance(frame.reliable_index, self.expected_reliable);
            if ahead >= MAXIMUM_RECEIVE_GAP {
                return Err(Fault::BadPacket);
            }
            if ahead < 0 || !self.early_reliable.insert(self.expected_reliable + ahead as u32) {
                return Ok(()); // Already here
            }
            while self.early_reliable.remove(&self.expected_reliable) {
                self.expected_reliable += 1;
            }
        }

        let message = match frame.part {
            None => frame.body,
            Some(part) => match self.reassemble(part, frame.body, now)? {
                Some(message) => message,
                None => return Ok(()),
            },
        };
        if !matches!(frame.reliability, Reliability::ReliableOrd | Reliability::ReliableOrdAck) {
            self.messages.push(message);
            return Ok(());
        }

        let channel = usize::from(frame.order_channel);
        let expected = self.expected_order.get_mut(channel).ok_or(Fault::BadPacket)?;
        let early = &mut self.early_messages[channel];
        let ahead = distance(frame.order_index, *expected);
        if ahead >= MAXIMUM_RECEIVE_GAP {
            return Err(Fault::BadPacket);
        }
        if ahead > 0 {
            self.early_bytes += message.len() + EARLY_MESSAGE_OVERHEAD;
            early.insert(*expected + ahead as u32, message);
        } else if ahead == 0 {
            self.messages.push(message);
            *expected += 1;
            while let Some(message) = early.remove(expected) {
                self.early_bytes -= message.len() + EARLY_MESSAGE_OVERHEAD;
                self.messages.push(message);
                *expected += 1;
            }
        }
        Ok(())
    }

    /// Adds a part and returns the message once it is complete.
    fn reassemble(&mut self, part: Part, body: Bytes, now: u64) -> Result<Option<Bytes>, Fault> {
        if !(2..=MAXIMUM_RECEIVED_SPLIT_COUNT).contains(&part.count) || part.index >= part.count {
            return Err(Fault::BadPacket);
        }
        if self.splits.len() >= MAXIMUM_SPLITS_IN_FLIGHT && !self.splits.contains_key(&part.id) {
            return Ok(None);
        }
        let split = self.splits.entry(part.id).or_insert_with(|| Reassembly {
            count: part.count,
            parts: BTreeMap::new(),
            bytes: 0,
            created: now,
        });
        if split.count != part.count || split.parts.contains_key(&part.index) {
            return Ok(None);
        }
        split.bytes += body.len();
        self.split_bytes += body.len();
        split.parts.insert(part.index, body);
        if split.parts.len() < split.count as usize {
            return Ok(None);
        }

        let split = self.splits.remove(&part.id).expect("the message was just completed");
        self.split_bytes -= split.bytes;
        let mut message = Vec::with_capacity(split.bytes);
        split.parts.values().for_each(|part| message.extend_from_slice(part));
        Ok(Some(message.into()))
    }

    fn receive_acknowledgement(&mut self, mut datagram: Bytes, missing: bool, now: u64) -> Result<(), Fault> {
        datagram.advance(1);
        if datagram.len() < 2 {
            return Ok(());
        }
        for _ in 0..datagram.get_u16() {
            if datagram.len() < 4 {
                return Ok(());
            }
            let single = datagram.get_u8() != 0;
            let start = datagram.get_uint_le(3) as u32;
            let end = match single {
                true => start,
                false if datagram.len() < 3 => return Ok(()),
                false => datagram.get_uint_le(3) as u32,
            };
            let start = distance(start, self.next_datagram);
            let end = distance(end, self.next_datagram);
            if start > end {
                return Err(Fault::BadPacket);
            }
            if end >= 0 {
                continue; // Was never sent
            }
            let start = self.next_datagram.saturating_add_signed(start);
            let end = self.next_datagram.saturating_add_signed(end);
            let indices: Vec<u32> = self.sent.range(start..=end).map(|(index, _)| *index).collect();
            for index in indices {
                let datagram = self.sent.remove(&index).expect("the index was just looked up");
                if missing {
                    self.window.on_nack();
                    self.transmit(datagram, now);
                } else {
                    self.on_ack(index, datagram, now);
                }
            }
        }
        Ok(())
    }

    fn on_ack(&mut self, index: u32, datagram: Datagram, now: u64) {
        let round_trip = now.saturating_sub(datagram.sent_at);
        self.window.on_ack(round_trip, datagram.size(), index, self.next_datagram);
        for frame in datagram.frames.iter().filter(|frame| frame.reliability.is_reliable()) {
            let position = frame.reliable_index - self.first_unacknowledged;
            self.in_flight[position as usize] = false;
            let Some(part) = frame.part else { continue };
            if let Some(parts) = self.splits_in_flight.get_mut(&part.id) {
                *parts -= 1;
                if *parts == 0 {
                    self.splits_in_flight.remove(&part.id);
                }
            }
        }
        while self.in_flight.front() == Some(&false) {
            self.in_flight.pop_front();
            self.first_unacknowledged += 1;
        }
    }

    fn acknowledge(&mut self, flag: u8, ranges: &[Range]) {
        // 1 byte flags, 2 bytes count and at most 7 bytes for each range
        for ranges in ranges.chunks((self.mtu - DATAGRAM_HEADER_SIZE - 3) / 7) {
            let mut bytes = Vec::with_capacity(3 + ranges.len() * 7);
            bytes.put_u8(FLAG_VALID | flag);
            bytes.put_u16(ranges.len() as u16);
            for range in ranges {
                let single = range.start == range.end;
                bytes.put_u8(u8::from(single));
                bytes.put_uint_le(u64::from(range.start & 0xff_ffff), 3);
                if !single {
                    bytes.put_uint_le(u64::from(range.end & 0xff_ffff), 3);
                }
            }
            self.datagrams.push(bytes);
        }
    }

    /// Sends the datagrams again that should have been acknowledged by now.
    fn send_stale(&mut self, now: u64) {
        let mut bandwidth = self.window.retransmission_bandwidth();
        let mut stale = Vec::new();
        for (index, datagram) in self.sent.iter().filter(|(_, datagram)| datagram.resend_at <= now) {
            let size = datagram.size();
            if bandwidth < size {
                break;
            }
            bandwidth -= size;
            stale.push(*index);
        }
        if stale.is_empty() {
            return;
        }
        for index in stale {
            let datagram = self.sent.remove(&index).expect("the index was just looked up");
            self.transmit(datagram, now);
        }
        self.window.on_resend(self.next_datagram);
    }

    fn send_queued(&mut self, now: u64) {
        let mut bandwidth = self.window.transmission_bandwidth();
        let mut frames: Vec<Frame> = Vec::new();
        let mut size = DATAGRAM_HEADER_SIZE;
        while let Some(frame) = self.outgoing.front() {
            let frame_size = frame.size();
            if bandwidth < frame_size || !self.peer_has_room_for(frame) {
                break;
            }
            bandwidth -= frame_size;
            let mut frame = self.outgoing.pop_front().expect("there is a first frame");
            self.outgoing_bytes -= frame.body.len();

            if size + frame_size > self.mtu - DATAGRAM_HEADER_SIZE && !frames.is_empty() {
                self.transmit_new(std::mem::take(&mut frames), now);
                size = DATAGRAM_HEADER_SIZE;
            }
            self.track(&mut frame);
            size += frame_size;
            frames.push(frame);
        }
        if !frames.is_empty() {
            self.transmit_new(frames, now);
        }
    }

    /// Whether the peer would take this message. It drops one too many after acknowledging it.
    fn peer_has_room_for(&self, frame: &Frame) -> bool {
        if !frame.reliability.is_reliable() {
            return true;
        }
        self.in_flight.len() < RELIABLE_WINDOW_SIZE
            && frame.part.is_none_or(|part| {
                self.splits_in_flight.len() < MAXIMUM_SPLITS_IN_FLIGHT || self.splits_in_flight.contains_key(&part.id)
            })
    }

    /// Gives a frame its reliable index. This happens on sending, so that they go out in order.
    fn track(&mut self, frame: &mut Frame) {
        if !frame.reliability.is_reliable() {
            return;
        }
        frame.reliable_index = self.next_reliable;
        self.next_reliable += 1;
        self.in_flight.push_back(true);
        if let Some(part) = frame.part {
            self.splits_in_flight.entry(part.id).or_insert(part.count as usize);
        }
    }

    fn transmit_new(&mut self, frames: Vec<Frame>, now: u64) {
        let datagram = Datagram { frames, ..Default::default() };
        if datagram.frames.iter().any(|frame| frame.reliability.is_reliable()) {
            self.window.on_reliable_send(datagram.size());
        }
        self.transmit(datagram, now);
    }

    /// Sends a datagram under a new index, also when it is sent again.
    fn transmit(&mut self, mut datagram: Datagram, now: u64) {
        let index = self.next_datagram;
        self.next_datagram += 1;
        self.datagrams.push(datagram.encode(index));
        if datagram.frames.iter().any(|frame| frame.reliability.is_reliable()) {
            datagram.sent_at = now;
            datagram.resend_at = now + self.window.resend_after();
            self.sent.insert(index, datagram);
        }
    }

    /// Cuts a message into parts that fit into a datagram.
    fn split(
        &mut self,
        message: Bytes,
        mut reliability: Reliability,
        channel: u8,
    ) -> Result<Vec<Frame>, MessageTooLarge> {
        let part_size = self.mtu - MAXIMUM_FRAME_HEADER_SIZE - DATAGRAM_HEADER_SIZE;
        let count = message.len().div_ceil(part_size).max(1);
        if count > MAXIMUM_SPLIT_COUNT {
            return Err(MessageTooLarge);
        }
        let mut id = 0;
        if count > 1 {
            // A lost part would make the others useless
            reliability = match reliability {
                Reliability::Unreliable => Reliability::Reliable,
                Reliability::UnreliableSeq => Reliability::ReliableSeq,
                Reliability::UnreliableAck => Reliability::ReliableAck,
                other => other,
            };
            id = self.next_split;
            self.next_split = self.next_split.wrapping_add(1);
        }
        let mut order_index = 0;
        if matches!(reliability, Reliability::ReliableOrd | Reliability::ReliableOrdAck) {
            let next = &mut self.next_order[usize::from(channel) % CHANNELS];
            order_index = *next;
            *next += 1;
        }
        let frames = (0..count).map(|index| {
            let start = index * part_size;
            let body = message.slice(start..message.len().min(start + part_size));
            Frame {
                order_index,
                order_channel: channel,
                part: (count > 1).then_some(Part { count: count as u32, id, index: index as u32 }),
                ..Frame::new(reliability, body)
            }
        });
        Ok(frames.collect())
    }
}

/// How far an index lies ahead of the expected one. Only its lower 24 bits travel.
fn distance(index: u32, expected: u32) -> i32 {
    ((index.wrapping_sub(expected) << 8) as i32) >> 8
}

#[cfg(test)]
mod tests;
