//! Ends packets that would need far more memory than they have bytes
//!
//! No Java counterpart: Java throws an `OutOfMemoryError` at some point and only loses the packet. Here
//! that would end the process, with everybody who plays.

use std::cell::Cell;
use std::collections::HashMap;
use std::hash::Hash;

/// How much the lists, maps, components, boxes and NBT of one packet may need.
///
/// This limit is ours, packets that need more are lost. A packet has at most 8 MiB, but an empty item
/// is one byte and needs 16, and one with a component needs over 100 for its five bytes. This has room for a
/// command tree with 100,000 nodes, of which vanilla has 1,800 (1.20.3).
pub const MAX_PACKET_MEMORY: usize = 16 << 20;

thread_local! {
    /// Without a limit outside of [`limited`]
    static LEFT: Cell<usize> = const { Cell::new(usize::MAX) };
    /// Whether something was refused since [`limited_to`] started
    static RAN_OUT: Cell<bool> = const { Cell::new(false) };
}

/// A packet needs more than [`MAX_PACKET_MEMORY`]
#[derive(Debug)]
pub struct TooLarge;

impl std::fmt::Display for TooLarge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Needs more than {MAX_PACKET_MEMORY} bytes of memory")
    }
}

/// Sets what is left when it is dropped, so also after a panic
struct Restore(usize);

impl Drop for Restore {
    fn drop(&mut self) {
        LEFT.set(self.0);
    }
}

/// Reads one packet. Whoever calls `MinecraftPacket::deserialize` without this has no limit.
pub fn limited<T>(read: impl FnOnce() -> T) -> T {
    let _after = Restore(LEFT.replace(MAX_PACKET_MEMORY));
    read()
}

/// Reads one packet if it needs at most so much, which is less than it may. Otherwise there is no result.
pub fn limited_to<T>(bytes: usize, read: impl FnOnce() -> T) -> Option<T> {
    RAN_OUT.set(false);
    let _after = Restore(LEFT.replace(bytes));
    let result = read();
    (!RAN_OUT.get()).then_some(result)
}

/// Counts for the packet that is read. If there is none, this has the limit of one for itself.
pub(crate) fn of_a_packet<T>(read: impl FnOnce() -> T) -> T {
    if LEFT.get() <= MAX_PACKET_MEMORY {
        read()
    } else {
        limited(read)
    }
}

/// Makes something out of what is gone afterwards, so nothing of it counts any more, not even the result.
/// Has the limit of a packet, too, if none is read.
pub(crate) fn temporary<T>(make: impl FnOnce() -> T) -> T {
    let left = LEFT.get();
    let _after = Restore(left);
    LEFT.set(left.min(MAX_PACKET_MEMORY));
    make()
}

/// Has to be asked before memory is used that depends on what the packet says
pub(crate) fn spend(bytes: usize) -> Result<(), TooLarge> {
    let Some(left) = LEFT.get().checked_sub(bytes) else {
        RAN_OUT.set(true);
        return Err(TooLarge);
    };
    LEFT.set(left);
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
