#[cfg(test)]
mod queue_test;

pub(crate) mod outbound_queue;
pub(crate) mod payload_queue;
pub(crate) mod pending_queue;
pub(crate) mod reassembly_queue;

/// The capacity a queue shrinks to once most of it is unused, if it has far too much. It would otherwise
/// keep room for the most it ever held until the association ends. By an eighth and a half, elements are
/// rarely moved, no matter how the queue grows and shrinks.
fn capacity_to_shrink_to(len: usize, capacity: usize) -> Option<usize> {
    const LEAST: usize = 4;
    (capacity > LEAST * 2 && len < capacity.div_ceil(8)).then(|| LEAST.max(len * 2))
}
