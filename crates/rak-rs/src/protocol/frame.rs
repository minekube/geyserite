//! One message, or one part of a split message, inside a RakNet datagram.
//!
//! Ported from: org/cloudburstmc/netty/channel/raknet/packet/EncapsulatedPacket.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-raknet/src/main/java/org/cloudburstmc/netty/channel/raknet/packet/EncapsulatedPacket.java

use bytes::{Buf, BufMut, Bytes};

use super::reliability::Reliability;

const FLAG_SPLIT: u8 = 0x10;
const FLAG_NEEDS_B_AND_AS: u8 = 0x04;

/// Which part of which split message a frame carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub count: u32,
    pub id: u16,
    pub index: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub reliability: Reliability,
    pub reliable_index: u32,
    pub sequence_index: u32,
    pub order_index: u32,
    pub order_channel: u8,
    pub part: Option<Part>,
    pub body: Bytes,
}

impl Frame {
    pub fn new(reliability: Reliability, body: Bytes) -> Self {
        Self {
            reliability,
            reliable_index: 0,
            sequence_index: 0,
            order_index: 0,
            order_channel: 0,
            part: None,
            body,
        }
    }

    /// The bytes this frame takes in a datagram.
    pub fn size(&self) -> usize {
        Self::header_size(self.reliability, self.part.is_some()) + self.body.len()
    }

    fn header_size(reliability: Reliability, split: bool) -> usize {
        let mut size = 3;
        if reliability.is_reliable() {
            size += 3;
        }
        if reliability.is_sequenced() {
            size += 3;
        }
        if reliability.is_sequenced_or_ordered() {
            size += 4;
        }
        if split {
            size += 10;
        }
        size
    }

    pub fn write(&self, buf: &mut Vec<u8>) {
        let mut flags = self.reliability.to_flags() | FLAG_NEEDS_B_AND_AS;
        if self.part.is_some() {
            flags |= FLAG_SPLIT;
        }
        buf.put_u8(flags);
        buf.put_u16((self.body.len() as u16) << 3);
        if self.reliability.is_reliable() {
            buf.put_uint_le(u64::from(self.reliable_index & 0xff_ffff), 3);
        }
        if self.reliability.is_sequenced() {
            buf.put_uint_le(u64::from(self.sequence_index & 0xff_ffff), 3);
        }
        if self.reliability.is_sequenced_or_ordered() {
            buf.put_uint_le(u64::from(self.order_index & 0xff_ffff), 3);
            buf.put_u8(self.order_channel);
        }
        if let Some(part) = &self.part {
            buf.put_u32(part.count);
            buf.put_u16(part.id);
            buf.put_u32(part.index);
        }
        buf.put_slice(&self.body);
    }

    /// Reads the next frame, `None` if it is cut off. The body shares the memory of `buf`.
    pub fn read(buf: &mut Bytes) -> Option<Self> {
        let flags = *buf.first()?;
        let reliability = Reliability::from_flags(flags);
        let split = flags & FLAG_SPLIT != 0;
        if buf.len() < Self::header_size(reliability, split) {
            return None;
        }
        buf.advance(1);
        let length = (usize::from(buf.get_u16()) + 7) >> 3;

        let mut frame = Self::new(reliability, Bytes::new());
        if reliability.is_reliable() {
            frame.reliable_index = buf.get_uint_le(3) as u32;
        }
        if reliability.is_sequenced() {
            frame.sequence_index = buf.get_uint_le(3) as u32;
        }
        if reliability.is_sequenced_or_ordered() {
            frame.order_index = buf.get_uint_le(3) as u32;
            frame.order_channel = buf.get_u8();
        }
        if split {
            frame.part = Some(Part { count: buf.get_u32(), id: buf.get_u16(), index: buf.get_u32() });
        }
        if buf.len() < length {
            return None;
        }
        frame.body = buf.split_to(length);
        Some(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_fields_in_the_order_of_java() {
        let frame = Frame {
            reliable_index: 0x010203,
            order_index: 0x040506,
            order_channel: 7,
            part: Some(Part { count: 2, id: 9, index: 1 }),
            ..Frame::new(Reliability::ReliableOrd, Bytes::from_static(b"ab"))
        };
        let mut bytes = Vec::new();
        frame.write(&mut bytes);
        let expected = [
            0x74, 0, 16, // flags, length in bits
            3, 2, 1, // reliable index
            6, 5, 4, 7, // order index and channel
            0, 0, 0, 2, 0, 9, 0, 0, 0, 1, // part
            b'a', b'b',
        ];
        assert_eq!(bytes, expected);
        assert_eq!(frame.size(), expected.len());
        assert_eq!(Frame::read(&mut Bytes::from(bytes)), Some(frame));
    }

    #[test]
    fn refuses_a_frame_that_is_cut_off() {
        let mut bytes = Vec::new();
        Frame::new(Reliability::ReliableOrd, Bytes::from_static(b"body")).write(&mut bytes);
        for length in 0..bytes.len() {
            assert_eq!(Frame::read(&mut Bytes::copy_from_slice(&bytes[..length])), None, "{length} bytes");
        }
    }
}
