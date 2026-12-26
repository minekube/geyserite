//! Packets that are the same for every player, so they are only written once
//!
//! No Java counterpart: Java writes them for each player.

use std::sync::Arc;

use bytes::Bytes;
use parking_lot::Mutex;

/// Some packets as they are sent, for each version of the protocol that somebody joined with
#[derive(Debug, Default)]
pub(crate) struct WrittenPackets(Mutex<Vec<(i32, Arc<[Bytes]>)>>);

impl WrittenPackets {
    pub const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    /// The packets for a version of the codec. The first player who needs them writes them.
    pub fn get(&self, codec: i32, write: impl FnOnce() -> Vec<Bytes>) -> Arc<[Bytes]> {
        let mut known = self.0.lock();
        if let Some((_, packets)) = known.iter().find(|(version, _)| *version == codec) {
            return packets.clone();
        }
        let packets: Arc<[Bytes]> = write().into();
        known.push((codec, packets.clone()));
        packets
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_version_is_written_once() {
        let packets = WrittenPackets::new();
        for version in [1, 2] {
            let written = packets.get(version, || vec![vec![version as u8].into()]);
            assert_eq!(*written, [vec![version as u8]]);
            assert!(Arc::ptr_eq(&written, &packets.get(version, || panic!("it is there already"))));
        }
    }
}
