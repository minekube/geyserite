//! Puts a split message back together.
//!
//! Ported from: org/cloudburstmc/netty/util/SplitPacketHelper.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-raknet/src/main/java/org/cloudburstmc/netty/util/SplitPacketHelper.java

use std::collections::BTreeMap;

use bytes::{Bytes, BytesMut};

use crate::datagram::Part;
use crate::protocol::{Malformed, MAXIMUM_RECEIVED_SPLIT_COUNT};

/// A peer that takes longer for one message is lagging severely, or gone.
const EXPIRES_AFTER: i64 = 30_000;
/// Charged per part on top of its payload, or empty ones would cost a peer nothing.
const PART_OVERHEAD: usize = 64;
/// Charged per message, however small its parts are. Measured are about 590 bytes for this, its place in the session
/// and the first node of the parts.
pub(crate) const MESSAGE_OVERHEAD: usize = 600;

#[derive(Debug)]
pub(crate) struct SplitPacket {
    id: u16,
    count: u32,
    created: i64,
    /// Only those that arrived, so an announced count alone costs no memory.
    parts: BTreeMap<u32, Bytes>,
    payload_size: usize,
}

impl SplitPacket {
    pub fn new(part: Part, now: i64) -> Result<Self, Malformed> {
        if part.count < 2 || part.count as usize > MAXIMUM_RECEIVED_SPLIT_COUNT {
            return Err(Malformed("split message with too few or too many parts"));
        }
        Ok(Self { id: part.id, count: part.count, created: now, parts: BTreeMap::new(), payload_size: 0 })
    }

    /// Whether the part was cut from this message.
    pub fn matches(&self, part: Part) -> bool {
        self.id == part.id && self.count == part.count
    }

    /// The whole message, once this was the last part missing.
    pub fn add(&mut self, part: Part, payload: &Bytes) -> Result<Option<Bytes>, Malformed> {
        if part.index >= self.count {
            return Err(Malformed("split message part out of range"));
        }
        if self.parts.contains_key(&part.index) {
            return Ok(None);
        }
        // Copied, as a small part would keep the whole datagram it came in
        self.parts.insert(part.index, Bytes::copy_from_slice(payload));
        self.payload_size += payload.len();
        if self.parts.len() < self.count as usize {
            return Ok(None);
        }
        let mut message = BytesMut::with_capacity(self.payload_size);
        for part in self.parts.values() {
            message.extend_from_slice(part);
        }
        Ok(Some(message.freeze()))
    }

    /// Bytes held so far.
    pub fn size(&self) -> usize {
        MESSAGE_OVERHEAD + self.payload_size + self.parts.len() * PART_OVERHEAD
    }

    pub fn expired(&self, now: i64) -> bool {
        now >= self.expires()
    }

    pub fn expires(&self) -> i64 {
        self.created + EXPIRES_AFTER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(count: u32, index: u32) -> Part {
        Part { count, id: 0, index }
    }

    #[test]
    fn size_tracks_the_bytes_held() {
        let mut split = SplitPacket::new(part(3, 0), 0).unwrap();
        assert_eq!(split.size(), MESSAGE_OVERHEAD);
        assert_eq!(split.add(part(3, 0), &Bytes::from(vec![1; 100])), Ok(None));
        assert_eq!(split.size(), MESSAGE_OVERHEAD + 100 + PART_OVERHEAD);
        // A duplicate must not be counted twice
        assert_eq!(split.add(part(3, 0), &Bytes::from(vec![9; 100])), Ok(None));
        assert_eq!(split.size(), MESSAGE_OVERHEAD + 100 + PART_OVERHEAD);
        assert_eq!(split.add(part(3, 2), &Bytes::from(vec![3; 25])), Ok(None));
        assert_eq!(split.size(), MESSAGE_OVERHEAD + 125 + 2 * PART_OVERHEAD);
        let message = split.add(part(3, 1), &Bytes::from(vec![2; 50])).unwrap().unwrap();
        assert_eq!(message[..], [vec![1; 100], vec![2; 50], vec![3; 25]].concat());
        assert_eq!(split.size(), MESSAGE_OVERHEAD + 175 + 3 * PART_OVERHEAD);
    }

    #[test]
    fn expires_after_the_timeout() {
        let split = SplitPacket::new(part(2, 0), 5).unwrap();
        assert!(!split.expired(30_004));
        assert!(split.expired(30_005));
    }

    #[test]
    fn accepts_more_parts_than_it_sends_but_not_any_number() {
        let most = MAXIMUM_RECEIVED_SPLIT_COUNT as u32;
        assert!(SplitPacket::new(part(most, 0), 0).is_ok());
        assert!(SplitPacket::new(part(most + 1, 0), 0).is_err());
        assert!(SplitPacket::new(part(1, 0), 0).is_err());
        assert!(SplitPacket::new(part(2, 0), 0).unwrap().add(part(2, 2), &Bytes::new()).is_err());
    }
}
