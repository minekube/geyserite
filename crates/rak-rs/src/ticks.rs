//! When a session ticks.
//!
//! No Java counterpart: Java ticks every session every 10 ms, also if there is nothing to do.

/// Milliseconds between two ticks.
pub(crate) const TICK: i64 = 10;

/// Java ticks each session every 10 ms. This leaves out the ticks that would do nothing, so everything is still sent
/// when it would be with all of them, but a player who does nothing costs next to nothing.
///
/// All sessions tick in the same milliseconds, so that the process wakes up once for them and not for each.
#[derive(Debug)]
pub(crate) struct Ticks {
    next: i64,
}

impl Ticks {
    /// Begins with a tick at once.
    pub fn new(now: i64) -> Self {
        Self { next: now }
    }

    /// The time of the next tick.
    pub fn next(&self) -> i64 {
        self.next
    }

    /// Something arrived or is to be sent, which is for the next tick. This never puts off one that is due already.
    pub fn wake(&mut self, now: i64) {
        self.next = self.next.min(first_from(now + 1));
    }

    /// The session ticked. `due` is when it has something to do on its own.
    pub fn ticked(&mut self, now: i64, due: i64) {
        self.next = first_from(due.max(now + 1));
    }
}

/// The first tick that is not before a time.
fn first_from(time: i64) -> i64 {
    (time + TICK - 1).div_euclid(TICK) * TICK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_ticks_out_but_moves_none() {
        let mut ticks = Ticks::new(1003);
        assert_eq!(ticks.next(), 1003);
        ticks.ticked(1003, 3001);
        assert_eq!(ticks.next(), 3010);
        ticks.wake(1500);
        assert_eq!(ticks.next(), 1510);
        // Later events have to wait no longer, also if the tick is late
        for now in [1502, 1510, 1524] {
            ticks.wake(now);
        }
        assert_eq!(ticks.next(), 1510);
        // What is overdue still waits for the next one
        ticks.ticked(1524, 1200);
        assert_eq!(ticks.next(), 1530);
        ticks.ticked(1530, 1530);
        assert_eq!(ticks.next(), 1540);
        ticks.ticked(1540, 1550);
        assert_eq!(ticks.next(), 1550);
    }
}
