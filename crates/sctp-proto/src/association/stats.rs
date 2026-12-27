use core::cell::Cell;
use core::time::Duration;

/// How an association is doing. The counters are totals since it began.
#[derive(Default, Debug, Copy, Clone, PartialEq, Eq)]
pub struct TransportStats {
    /// Smoothed, and zero until something was acknowledged
    pub rtt: Duration,
    /// How long it waits for an acknowledgement before it sends again
    pub rto: Duration,
    /// Bytes it may have in flight
    pub congestion_window: u32,
    /// Bytes the peer said it can still take
    pub peer_receive_window: u32,
    /// DATA chunks sent and not acknowledged yet
    pub unacknowledged_chunks: usize,
    /// Bytes received that wait for the rest of their message or for one before it
    pub receive_queue: usize,
    /// DATA chunks sent again, by fast retransmit or timeout
    pub retransmitted_chunks: u64,
    /// Packets sent again because the peer reported gaps
    pub fast_retransmits: u64,
    /// How often the retransmission timer expired
    pub timeouts: u64,
    /// Acknowledgements of the peer that reported missing data
    pub gap_reports: u64,
}

std::thread_local! {
    static OBSERVED: Cell<Option<Observed>> = const { Cell::new(None) };
}

#[derive(Copy, Clone)]
enum Observed {
    Nothing,
    Association(TransportStats),
}

/// Runs something that handles a timeout of an association, and also returns how that one is doing.
/// This is for users of a library that keeps its association to itself.
pub fn observe_timeout<R>(run: impl FnOnce() -> R) -> (R, Option<TransportStats>) {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            OBSERVED.set(None);
        }
    }
    OBSERVED.set(Some(Observed::Nothing));
    let _reset = Reset;
    let result = run();
    let stats = match OBSERVED.get() {
        Some(Observed::Association(stats)) => Some(stats),
        _ => None,
    };
    (result, stats)
}

/// Whether somebody wants to know how the association is doing whose timeout is handled now
pub(crate) fn is_observed() -> bool {
    OBSERVED.get().is_some()
}

pub(crate) fn observed(stats: TransportStats) {
    OBSERVED.set(Some(Observed::Association(stats)));
}

/// Association statistics
#[derive(Default, Debug, Copy, Clone)]
pub struct AssociationStats {
    n_datas: u64,
    n_sacks: u64,
    pub(crate) n_t3timeouts: u64,
    n_ack_timeouts: u64,
    n_fast_retrans: u64,
    pub(crate) n_retransmitted_chunks: u64,
    pub(crate) n_fast_retrans_packets: u64,
    pub(crate) n_gap_sacks: u64,
}

impl AssociationStats {
    pub fn inc_datas(&mut self) {
        self.n_datas += 1;
    }

    pub fn get_num_datas(&mut self) -> u64 {
        self.n_datas
    }

    pub fn inc_sacks(&mut self) {
        self.n_sacks += 1;
    }

    pub fn get_num_sacks(&mut self) -> u64 {
        self.n_sacks
    }

    pub fn inc_t3timeouts(&mut self) {
        self.n_t3timeouts += 1;
    }

    pub fn get_num_t3timeouts(&mut self) -> u64 {
        self.n_t3timeouts
    }

    pub fn inc_ack_timeouts(&mut self) {
        self.n_ack_timeouts += 1;
    }

    pub fn get_num_ack_timeouts(&mut self) -> u64 {
        self.n_ack_timeouts
    }

    pub fn inc_fast_retrans(&mut self) {
        self.n_fast_retrans += 1;
    }

    pub fn get_num_fast_retrans(&mut self) -> u64 {
        self.n_fast_retrans
    }

    pub fn reset(&mut self) {
        self.n_datas = 0;
        self.n_sacks = 0;
        self.n_t3timeouts = 0;
        self.n_ack_timeouts = 0;
        self.n_fast_retrans = 0;
        self.n_retransmitted_chunks = 0;
        self.n_fast_retrans_packets = 0;
        self.n_gap_sacks = 0;
    }
}
