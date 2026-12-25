//! How much may be in flight, and when to send again what was not acknowledged.
//!
//! Ported from: org/cloudburstmc/netty/channel/raknet/RakSlidingWindow.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-raknet/src/main/java/org/cloudburstmc/netty/channel/raknet/RakSlidingWindow.java

/// The longest wait before a datagram is sent again, in milliseconds.
const MAXIMUM_THRESHOLD: u64 = 2000;
const ADDITIONAL_VARIANCE: f64 = 30.0;

#[derive(Debug)]
pub struct SlidingWindow {
    mtu: f64,
    /// Bytes that may be in flight
    size: f64,
    slow_start_threshold: f64,
    /// Average round trip time and how much it varies, once there is a first one
    round_trip: Option<(f64, f64)>,
    next_congestion_block: u32,
    backed_off: bool,
    unacknowledged: usize,
}

impl SlidingWindow {
    pub fn new(mtu: usize) -> Self {
        Self {
            mtu: mtu as f64,
            size: mtu as f64,
            slow_start_threshold: 0.0,
            round_trip: None,
            next_congestion_block: 0,
            backed_off: false,
            unacknowledged: 0,
        }
    }

    pub fn retransmission_bandwidth(&self) -> usize {
        self.unacknowledged
    }

    pub fn transmission_bandwidth(&self) -> usize {
        (self.size as usize).saturating_sub(self.unacknowledged)
    }

    pub fn on_reliable_send(&mut self, bytes: usize) {
        self.unacknowledged += bytes;
    }

    /// Datagrams had to be sent again because no acknowledgement came.
    pub fn on_resend(&mut self, next_datagram: u32) {
        if !self.backed_off && self.size > self.mtu * 2.0 {
            self.slow_start_threshold = (self.size * 0.5).max(self.mtu);
            self.size = self.mtu;
            self.next_congestion_block = next_datagram;
            self.backed_off = true;
        }
    }

    /// The peer reported a datagram as missing.
    pub fn on_nack(&mut self) {
        if !self.backed_off {
            self.slow_start_threshold = self.size * 0.75;
        }
    }

    pub fn on_ack(&mut self, round_trip: u64, bytes: usize, datagram: u32, next_datagram: u32) {
        self.unacknowledged = self.unacknowledged.saturating_sub(bytes);

        let round_trip = round_trip as f64;
        self.round_trip = Some(match self.round_trip {
            None => (round_trip, round_trip),
            Some((average, deviation)) => {
                let difference = round_trip - average;
                (average + 0.05 * difference, deviation + 0.05 * (difference.abs() - deviation))
            }
        });

        let new_block = datagram > self.next_congestion_block;
        if new_block {
            self.backed_off = false;
            self.next_congestion_block = next_datagram;
        }

        let threshold = self.slow_start_threshold;
        if threshold == 0.0 || self.size <= threshold {
            self.size += self.mtu;
            if threshold != 0.0 && self.size > threshold {
                self.size = threshold + self.mtu * self.mtu / self.size;
            }
        } else if new_block {
            self.size += self.mtu * self.mtu / self.size;
        }
    }

    /// How long to wait for an acknowledgement, in milliseconds.
    pub fn resend_after(&self) -> u64 {
        self.round_trip.map_or(MAXIMUM_THRESHOLD, |(average, deviation)| {
            ((2.0 * average + 4.0 * deviation + ADDITIONAL_VARIANCE) as u64).min(MAXIMUM_THRESHOLD)
        })
    }
}
