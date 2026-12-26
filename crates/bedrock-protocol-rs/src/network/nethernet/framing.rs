//! Splits messages into the segments a data channel carries, and joins them again.
//!
//! Each segment starts with one byte that says how many more follow, so the last one says 0.
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/NetherNetMessageAssembler.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/NetherNetMessageAssembler.java
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/NetherNetChannel.java (segment)
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/NetherNetChannel.java

use std::time::{Duration, Instant};

use bytes::{Bytes, BytesMut};
use tracing::debug;

use super::{MAX_ADVERTISED_MESSAGE_SIZE, MAX_RECEIVED_MESSAGE_SIZE, MAX_SEGMENTS, MAX_SEGMENT_PAYLOAD};
use crate::network::DisconnectReason;

/// How long a message may take, as with RakNet. In Java it is as long as the connection lasts.
const EXPIRES_AFTER: Duration = Duration::from_secs(30);

/// Charged per segment on top of its payload.
const SEGMENT_OVERHEAD: usize = 64;

/// How many segments a message takes, or `None` when its countdown cannot number them.
pub(super) fn segment_count(length: usize) -> Option<usize> {
    let segments = length.div_ceil(MAX_SEGMENT_PAYLOAD);
    (segments <= MAX_SEGMENTS).then_some(segments)
}

/// Takes the next segment off a message. There is none once the message is empty.
///
/// The caller has checked the length of the whole message with [`segment_count`].
pub(super) fn next_segment(message: &mut Bytes) -> Option<Vec<u8>> {
    let following = message.len().div_ceil(MAX_SEGMENT_PAYLOAD).checked_sub(1)?;
    let payload = message.split_to(message.len().min(MAX_SEGMENT_PAYLOAD));
    let mut segment = Vec::with_capacity(1 + payload.len());
    segment.push(following as u8);
    segment.extend_from_slice(&payload);
    Some(segment)
}

/// Framing the reliable channel cannot continue past.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct BrokenFraming {
    pub reason: DisconnectReason,
    pub what: String,
}

/// Joins the segments of one data channel.
///
/// The reliable channel promises every message, so dropping one would leave the session silently
/// out of step: like the retail client, framing out of step ends it. The unreliable channel loses
/// messages anyway, so it drops what it cannot deliver and resyncs.
pub(super) struct MessageAssembler {
    reliable: bool,
    /// What arrived of the next message, each with its own memory. One that grows would need up to twice as much.
    segments: Vec<Bytes>,
    size: usize,
    /// When the first of them came
    since: Option<Instant>,
    /// The countdown the next segment must carry, or `None` between messages.
    expected: Option<u8>,
    dropping: bool,
}

impl MessageAssembler {
    pub fn new(reliable: bool) -> Self {
        Self {
            reliable,
            segments: Vec::new(),
            size: 0,
            since: None,
            expected: None,
            dropping: false,
        }
    }

    /// Takes one segment and returns the message it completes, if any.
    pub fn decode(&mut self, segment: &[u8]) -> Result<Option<Bytes>, BrokenFraming> {
        if self.reliable && !(2..=MAX_ADVERTISED_MESSAGE_SIZE).contains(&segment.len()) {
            return Err(self.broken(
                DisconnectReason::BadPacket,
                format!("A frame of {} bytes", segment.len()),
            ));
        }
        let Some((&remaining, payload)) = segment.split_first() else {
            debug!("Empty message on the unreliable channel");
            return Ok(None);
        };

        if let Some(expected) = self.expected.filter(|expected| *expected != remaining) {
            if self.reliable {
                return Err(self.broken(
                    DisconnectReason::BadPacket,
                    format!("Expected segment {expected}, got {remaining}"),
                ));
            }
            // A countdown only ever falls. A higher one opens a new message, a lower one means
            // that segments of this message went missing, so its countdown is followed out and
            // the next message starts clean.
            debug!("Unreliable channel: expected segment {expected}, got {remaining}");
            self.clear();
            self.dropping = remaining < expected;
        }

        if !self.dropping && self.size + payload.len() > MAX_RECEIVED_MESSAGE_SIZE {
            if self.reliable {
                return Err(self.broken(
                    DisconnectReason::SplitQueueTooLong,
                    format!("A message over {MAX_RECEIVED_MESSAGE_SIZE} bytes"),
                ));
            }
            debug!("Dropping a message over {MAX_RECEIVED_MESSAGE_SIZE} bytes on the unreliable channel");
            self.clear();
            self.dropping = true;
        }

        self.expected = remaining.checked_sub(1);
        if self.dropping {
            self.dropping = remaining != 0;
            return Ok(None);
        }
        let segment = Bytes::copy_from_slice(payload);
        if remaining != 0 {
            self.size += segment.len();
            self.segments.push(segment);
            self.since.get_or_insert_with(Instant::now);
            return Ok(None);
        }
        let message = if self.segments.is_empty() {
            segment
        } else {
            let mut message = BytesMut::with_capacity(self.size + segment.len());
            self.segments.iter().for_each(|segment| message.extend_from_slice(segment));
            message.extend_from_slice(&segment);
            message.freeze()
        };
        self.clear();
        // Nothing but bare headers is no message
        Ok((!message.is_empty()).then_some(message))
    }

    /// What the message that is not complete yet needs
    pub fn unfinished_bytes(&self) -> usize {
        self.size + self.segments.len() * SEGMENT_OVERHEAD
    }

    /// Gives up a message that takes too long. The reliable channel can't go on without it.
    pub fn expire(&mut self, now: Instant) -> Result<(), BrokenFraming> {
        if self.since.is_none_or(|since| now.saturating_duration_since(since) < EXPIRES_AFTER) {
            return Ok(());
        }
        if self.reliable {
            return Err(self.broken(DisconnectReason::SplitQueueTooLong, "A message that is never complete".to_owned()));
        }
        debug!("Dropping a message on the unreliable channel that is never complete");
        // What still comes of it is no message of its own
        let expected = self.expected;
        self.clear();
        (self.expected, self.dropping) = (expected, true);
        Ok(())
    }

    fn broken(&mut self, reason: DisconnectReason, what: String) -> BrokenFraming {
        self.clear();
        BrokenFraming {
            reason,
            what: format!("{what} on the reliable channel"),
        }
    }

    fn clear(&mut self) {
        self.segments = Vec::new();
        self.size = 0;
        self.since = None;
        self.expected = None;
        self.dropping = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segments(message: &[u8]) -> impl Iterator<Item = Vec<u8>> {
        let mut rest = Bytes::copy_from_slice(message);
        std::iter::from_fn(move || next_segment(&mut rest))
    }

    fn join(assembler: &mut MessageAssembler, frames: &[&[u8]]) -> Vec<Bytes> {
        frames
            .iter()
            .filter_map(|frame| assembler.decode(frame).unwrap())
            .collect()
    }

    #[test]
    fn a_message_counts_down_to_zero() {
        let message: Vec<u8> = (0..MAX_SEGMENT_PAYLOAD * 2 + 3).map(|i| i as u8).collect();
        let segments: Vec<_> = segments(&message).collect();

        assert_eq!(segments.iter().map(|s| s[0]).collect::<Vec<_>>(), [2, 1, 0]);
        assert_eq!(segments.iter().map(Vec::len).collect::<Vec<_>>(), [10_000, 10_000, 4]);
        assert_eq!(segments[2][1..], message[MAX_SEGMENT_PAYLOAD * 2..]);
    }

    #[test]
    fn a_full_segment_is_not_followed_by_an_empty_one() {
        assert_eq!(segment_count(0), Some(0));
        assert_eq!(segment_count(1), Some(1));
        assert_eq!(segment_count(MAX_SEGMENT_PAYLOAD), Some(1));
        assert_eq!(segment_count(MAX_SEGMENT_PAYLOAD + 1), Some(2));
        assert_eq!(segment_count(MAX_SEGMENT_PAYLOAD * 256), Some(256));
        assert_eq!(segment_count(MAX_SEGMENT_PAYLOAD * 256 + 1), None);
        assert_eq!(segments(&[]).count(), 0);
        assert_eq!(segments(&vec![0; MAX_SEGMENT_PAYLOAD * 256]).next().unwrap()[0], 255);
    }

    #[test]
    fn joins_segments_and_starts_over() {
        let mut assembler = MessageAssembler::new(true);
        let messages = join(
            &mut assembler,
            &[&[2, b'a'], &[1, b'b', b'c'], &[0, b'd'], &[0, b'e']],
        );
        assert_eq!(messages, [Bytes::from("abcd"), Bytes::from("e")]);
    }

    #[test]
    fn a_large_message_leaves_no_buffer_behind() {
        for reliable in [true, false] {
            let mut assembler = MessageAssembler::new(reliable);
            let message = vec![7; 1_000_000];
            let joined = segments(&message).find_map(|segment| assembler.decode(&segment).unwrap());
            assert_eq!(joined.unwrap(), message);
            assert_eq!((assembler.unfinished_bytes(), assembler.segments.capacity()), (0, 0));
        }
        // Neither does one that never ends
        let mut assembler = MessageAssembler::new(true);
        assert!(assembler.decode(&[vec![9], vec![7; 200_000]].concat()).unwrap().is_none());
        assert_eq!(assembler.unfinished_bytes(), 200_000 + SEGMENT_OVERHEAD);
        assert!(assembler.decode(&[9, 7]).is_err());
        assert_eq!((assembler.unfinished_bytes(), assembler.segments.capacity()), (0, 0));
    }

    #[test]
    fn a_message_that_is_never_complete_expires() {
        for reliable in [true, false] {
            let mut assembler = MessageAssembler::new(reliable);
            let start = Instant::now();
            assert!(assembler.expire(start + EXPIRES_AFTER * 9).is_ok());
            assert!(join(&mut assembler, &[&[3, 1], &[2, 1]]).is_empty());
            assert!(assembler.expire(start + EXPIRES_AFTER / 2).is_ok());
            assert!(assembler.unfinished_bytes() > 0);
            let expired = assembler.expire(Instant::now() + EXPIRES_AFTER);
            assert_eq!(expired.is_err(), reliable);
            assert_eq!(assembler.unfinished_bytes(), 0);
            if !reliable {
                // Its end is dropped, and the next one arrives
                assert_eq!(join(&mut assembler, &[&[1, 1], &[0, 1], &[0, 9]]), [Bytes::from_static(&[9])]);
            }
        }
    }

    #[test]
    fn the_reliable_channel_ends_on_broken_framing() {
        for frames in [&[&[0u8][..]][..], &[&[]], &[&[2, 1], &[0, 1]], &[&[2, 1], &[2, 1]]] {
            let mut assembler = MessageAssembler::new(true);
            let (last, first) = frames.split_last().unwrap();
            assert!(join(&mut assembler, first).is_empty());
            assert_eq!(
                assembler.decode(last).unwrap_err().reason,
                DisconnectReason::BadPacket,
                "{frames:?}"
            );
        }
        let oversized = vec![0; MAX_ADVERTISED_MESSAGE_SIZE + 1];
        assert!(MessageAssembler::new(true).decode(&oversized).is_err());
        assert!(MessageAssembler::new(true).decode(&oversized[1..]).is_ok());
    }

    #[test]
    fn a_message_over_eight_mebibytes_ends_the_reliable_channel() {
        let mut assembler = MessageAssembler::new(true);
        let mut segment = vec![0; MAX_ADVERTISED_MESSAGE_SIZE];
        let broken = (0..=255u8).rev().find_map(|countdown| {
            segment[0] = countdown;
            assembler.decode(&segment).err()
        });
        assert_eq!(broken.unwrap().reason, DisconnectReason::SplitQueueTooLong);
    }

    #[test]
    fn the_unreliable_channel_resyncs() {
        // The segment 1 of the first message is lost: its rest is dropped, the next one arrives
        let mut assembler = MessageAssembler::new(false);
        let messages = join(&mut assembler, &[&[3, 1], &[1, 1], &[0, 1], &[0, 9]]);
        assert_eq!(messages, [Bytes::from_static(&[9])]);

        // The end is lost: a higher countdown opens a new message
        let mut assembler = MessageAssembler::new(false);
        let messages = join(&mut assembler, &[&[2, 1], &[3, 5], &[2, 6], &[1, 7], &[0, 8]]);
        assert_eq!(messages, [Bytes::from_static(&[5, 6, 7, 8])]);

        // Empty and bare messages are nothing
        assert!(join(&mut MessageAssembler::new(false), &[&[], &[0], &[1], &[0]]).is_empty());
    }
}
