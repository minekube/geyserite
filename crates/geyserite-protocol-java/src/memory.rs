//! Ends packets that would need far more memory than they have bytes
//!
//! No Java counterpart: Java throws an `OutOfMemoryError` at some point and only loses the packet. Here
//! that would end the process, with everybody who plays.

use std::cell::Cell;
use std::collections::HashMap;
use std::hash::Hash;

/// How much the lists, maps, components and boxes of one packet may need.
///
/// This limit is ours, packets that need more are lost. A packet has at most 8 MiB, but an empty item
/// is one byte and needs 104, and one with a component needs 750 for its five bytes. This has room for a
/// command tree with 100,000 nodes, of which vanilla has 1,800 (1.20.3). NBT isn't counted, its limits
/// are those of Java.
pub const MAX_PACKET_MEMORY: usize = 32 << 20;

thread_local! {
    /// Without a limit outside of [`limited`]
    static LEFT: Cell<usize> = const { Cell::new(usize::MAX) };
}

/// A packet needs more than [`MAX_PACKET_MEMORY`]
#[derive(Debug)]
pub struct TooLarge;

impl std::fmt::Display for TooLarge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Needs more than {MAX_PACKET_MEMORY} bytes of memory")
    }
}

/// Reads one packet
pub(crate) fn limited<T>(read: impl FnOnce() -> T) -> T {
    struct Limit;

    impl Drop for Limit {
        fn drop(&mut self) {
            LEFT.set(usize::MAX);
        }
    }

    LEFT.set(MAX_PACKET_MEMORY);
    let _limit = Limit;
    read()
}

/// Has to be asked before memory is used that depends on what the packet says
pub(crate) fn spend(bytes: usize) -> Result<(), TooLarge> {
    LEFT.set(LEFT.get().checked_sub(bytes).ok_or(TooLarge)?);
    Ok(())
}

/// A list with room for `count` elements, which must not be more than there are bytes left
pub(crate) fn list<T>(count: usize) -> Result<Vec<T>, TooLarge> {
    spend(count.saturating_mul(size_of::<T>()))?;
    Ok(Vec::with_capacity(count))
}

/// The same for a map, which has up to two places for each entry
pub(crate) fn map<K: Eq + Hash, V>(count: usize) -> Result<HashMap<K, V>, TooLarge> {
    spend(count.saturating_mul(2 * size_of::<(K, V)>()))?;
    Ok(HashMap::with_capacity(count))
}
