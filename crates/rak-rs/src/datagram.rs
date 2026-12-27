//! Datagrams and the messages, or parts of messages, inside them.
//!
//! Ported from: org/cloudburstmc/netty/channel/raknet/packet/RakDatagramPacket.java
//! Ported from: org/cloudburstmc/netty/channel/raknet/packet/EncapsulatedPacket.java
//! Ported from: org/cloudburstmc/netty/handler/codec/raknet/common/RakDatagramCodec.java
//! Link: https://github.com/CloudburstMC/Network/tree/develop/transport-raknet/src/main/java/org/cloudburstmc/netty/channel/raknet/packet

use std::collections::VecDeque;

use bytes::{BufMut, Bytes, BytesMut};

use crate::protocol::{
    Malformed, ReadExt, Reliability, DATAGRAM_HEADER_SIZE, FLAG_ACK, FLAG_CONTINUOUS_SEND, FLAG_NACK,
    FLAG_NEEDS_B_AND_AS, FLAG_SPLIT, FLAG_VALID,
};

/// Which part of a split message a frame carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Part {
    pub count: u32,
    pub id: u16,
    pub index: u32,
}

/// One message, or one part of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Frame {
    pub reliability: Reliability,
    pub reliable_index: u32,
    pub ordering_index: u32,
    pub ordering_channel: u8,
    pub part: Option<Part>,
    pub payload: Bytes,
}

impl Frame {
    pub fn size(&self) -> usize {
        3 + self.reliability.header_size() + if self.part.is_some() { 10 } else { 0 } + self.payload.len()
    }

    fn encode(&self, out: &mut BytesMut) {
        let mut flags = (self.reliability as u8) << 5 | FLAG_NEEDS_B_AND_AS;
        if self.part.is_some() {
            flags |= FLAG_SPLIT;
        }
        out.put_u8(flags);
        out.put_u16((self.payload.len() << 3) as u16);
        if self.reliability.is_reliable() {
            put_u24_le(out, self.reliable_index);
        }
        if self.reliability.is_sequenced() {
            put_u24_le(out, 0); // Nothing is sent sequenced yet, in Java neither
        }
        if self.reliability.is_ordered() || self.reliability.is_sequenced() {
            put_u24_le(out, self.ordering_index);
            out.put_u8(self.ordering_channel);
        }
        if let Some(part) = self.part {
            out.put_u32(part.count);
            out.put_u16(part.id);
            out.put_u32(part.index);
        }
        out.put_slice(&self.payload);
    }

    fn decode(buffer: &mut Bytes) -> Result<Self, Malformed> {
        let flags = buffer.u8()?;
        let reliability = Reliability::from_flags(flags);
        let length = (usize::from(buffer.u16()?) + 7) >> 3;
        let reliable_index = if reliability.is_reliable() { buffer.u24_le()? } else { 0 };
        if reliability.is_sequenced() {
            buffer.u24_le()?; // Sequence index
        }
        let (ordering_index, ordering_channel) = if reliability.is_ordered() || reliability.is_sequenced() {
            (buffer.u24_le()?, buffer.u8()?)
        } else {
            (0, 0)
        };
        let part = if flags & FLAG_SPLIT != 0 {
            Some(Part { count: buffer.u32()?, id: buffer.u16()?, index: buffer.u32()? })
        } else {
            None
        };
        let payload = buffer.take_bytes(length)?;
        Ok(Self { reliability, reliable_index, ordering_index, ordering_channel, part, payload })
    }
}

fn put_u24_le(out: &mut BytesMut, value: u32) {
    out.put_uint_le(u64::from(value & 0xff_ffff), 3);
}

/// Frames that travel together, and are resent together.
#[derive(Debug, Clone, Default)]
pub(crate) struct Datagram {
    pub index: u32,
    pub frames: Vec<Frame>,
    pub send_time: i64,
    pub next_send: i64,
    /// Of all frames together
    pub(crate) size: usize,
    /// The indices it was sent with before, and when
    pub earlier: Vec<(u32, i64)>,
}

impl Datagram {
    /// Takes the frame if it still fits.
    pub fn try_add(&mut self, frame: Frame, mtu: usize) -> Result<(), Frame> {
        if self.size() + frame.size() > mtu - DATAGRAM_HEADER_SIZE {
            return Err(frame);
        }
        self.size += frame.size();
        self.frames.push(frame);
        Ok(())
    }

    pub fn size(&self) -> usize {
        DATAGRAM_HEADER_SIZE + self.size
    }

    pub fn encode(&self) -> Bytes {
        let mut out = BytesMut::with_capacity(self.size());
        let mut flags = FLAG_VALID | FLAG_NEEDS_B_AND_AS;
        if self.frames.iter().any(|frame| frame.part.is_some()) {
            flags |= FLAG_CONTINUOUS_SEND;
        }
        out.put_u8(flags);
        put_u24_le(&mut out, self.index);
        for frame in &self.frames {
            frame.encode(&mut out);
        }
        out.freeze()
    }
}

/// What a peer with a session sends.
#[derive(Debug)]
pub(crate) enum Received {
    Datagram {
        index: u32,
        frames: Vec<Frame>,
    },
    Acknowledge {
        nack: bool,
        ranges: Vec<Range>,
    },
    /// Not from a session, such as a late offline message
    Other,
}

/// The first and the last datagram index it covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Range {
    pub start: u32,
    pub end: u32,
}

impl Received {
    pub fn decode(mut buffer: Bytes) -> Result<Self, Malformed> {
        let flags = buffer.u8()?;
        if flags & FLAG_VALID == 0 {
            return Ok(Self::Other);
        }
        if flags & (FLAG_ACK | FLAG_NACK) != 0 {
            let count = usize::from(buffer.u16()?);
            let mut ranges = Vec::with_capacity(count.min(buffer.len() / 4));
            for _ in 0..count {
                let singleton = buffer.u8()? != 0;
                let start = buffer.u24_le()?;
                let end = if singleton { start } else { buffer.u24_le()? };
                ranges.push(Range { start, end });
            }
            return Ok(Self::Acknowledge { nack: flags & FLAG_NACK != 0, ranges });
        }
        let index = buffer.u24_le()?;
        let mut frames = Vec::new();
        while !buffer.is_empty() {
            frames.push(Frame::decode(&mut buffer)?);
        }
        Ok(Self::Datagram { index, frames })
    }
}

/// Takes as many ranges as fit into one datagram of this size.
///
/// Ported from: org/cloudburstmc/netty/util/RakUtils.java
pub(crate) fn encode_ranges(nack: bool, ranges: &mut VecDeque<Range>, size: usize) -> Bytes {
    let mut out = BytesMut::with_capacity(size);
    out.put_u8(FLAG_VALID | if nack { FLAG_NACK } else { FLAG_ACK });
    out.put_u16(0);
    let mut count: u16 = 0;
    while let Some(range) = ranges.front_mut() {
        let (start, last) = (range.start, range.end);
        // RakNet refuses all ranges if one ends before it starts, so this one ends where the 24 bits start over
        let end = last.min(start | 0xff_ffff);
        let singleton = start == end;
        if out.len() + if singleton { 4 } else { 7 } > size {
            break;
        }
        if end < last {
            range.start = end + 1;
        } else {
            ranges.pop_front();
        }
        count += 1;
        out.put_u8(singleton.into());
        put_u24_le(&mut out, start);
        if !singleton {
            put_u24_le(&mut out, end);
        }
    }
    out[1..3].copy_from_slice(&count.to_be_bytes());
    out.freeze()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(reliability: Reliability, part: Option<Part>, payload: &'static [u8]) -> Frame {
        let ordering = if reliability.is_ordered() || reliability.is_sequenced() { (0x01_02_03, 5) } else { (0, 0) };
        Frame {
            reliability,
            reliable_index: if reliability.is_reliable() { 0xab_cd_ef } else { 0 },
            ordering_index: ordering.0,
            ordering_channel: ordering.1,
            part,
            payload: Bytes::from_static(payload),
        }
    }

    #[test]
    fn a_datagram_has_the_bytes_of_java() {
        let mut datagram = Datagram { index: 0x01_02_03, ..Default::default() };
        let part = Part { count: 2, id: 0x1234, index: 1 };
        datagram.try_add(frame(Reliability::ReliableOrdered, Some(part), &[0xaa, 0xbb]), 576).unwrap();
        datagram.try_add(frame(Reliability::Unreliable, None, &[0xcc]), 576).unwrap();
        let bytes = datagram.encode();
        assert_eq!(bytes.len(), datagram.size());
        assert_eq!(
            bytes[..],
            [
                0x8c, 3, 2, 1, // Flags, index
                0x74, 0, 16, 0xef, 0xcd, 0xab, 3, 2, 1, 5, 0, 0, 0, 2, 0x12, 0x34, 0, 0, 0, 1, 0xaa, 0xbb, //
                0x04, 0, 8, 0xcc,
            ]
        );
    }

    #[test]
    fn every_reliability_survives_the_wire() {
        for flags in 0..8 {
            let reliability = Reliability::from_flags(flags << 5);
            for part in [None, Some(Part { count: 8192, id: 65535, index: 8191 })] {
                let mut datagram = Datagram { index: 7, ..Default::default() };
                let sent = frame(reliability, part, &[1, 2, 3]);
                datagram.try_add(sent.clone(), 576).unwrap();
                assert_eq!(datagram.encode().len(), datagram.size());
                match Received::decode(datagram.encode()).unwrap() {
                    Received::Datagram { index, frames } => assert_eq!((index, frames), (7, vec![sent])),
                    other => panic!("{other:?}"),
                }
            }
        }
    }

    #[test]
    fn a_truncated_datagram_is_refused_as_a_whole() {
        let mut datagram = Datagram::default();
        datagram.try_add(frame(Reliability::ReliableOrdered, None, &[1, 2, 3]), 576).unwrap();
        let bytes = datagram.encode();
        for length in 5..bytes.len() {
            assert!(Received::decode(bytes.slice(..length)).is_err(), "{length}");
        }
    }

    #[test]
    fn a_range_ends_where_the_indices_start_over() {
        let mut ranges =
            VecDeque::from([Range { start: 0xff_fffe, end: 0x100_0001 }, Range { start: 0x100_0003, end: 0x100_0003 }]);
        match Received::decode(encode_ranges(false, &mut ranges, 64)).unwrap() {
            Received::Acknowledge { nack: false, ranges } => {
                let expected = [(0xff_fffe, 0xff_ffff), (0, 1), (3, 3)].map(|(start, end)| Range { start, end });
                assert_eq!(ranges, expected);
            }
            other => panic!("{other:?}"),
        }
        assert!(ranges.is_empty());
    }

    #[test]
    fn ranges_are_split_over_datagrams() {
        let mut ranges: VecDeque<Range> = (0..100).map(|start| Range { start, end: start + start % 2 }).collect();
        let sent: Vec<Range> = ranges.iter().copied().collect();
        let mut received = Vec::new();
        while !ranges.is_empty() {
            let bytes = encode_ranges(true, &mut ranges, 64);
            assert!(bytes.len() <= 64);
            match Received::decode(bytes).unwrap() {
                Received::Acknowledge { nack: true, ranges } => received.extend(ranges),
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(received, sent);
    }
}
