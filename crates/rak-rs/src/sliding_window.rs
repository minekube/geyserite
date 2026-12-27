//! How much may be in flight, and when to send it again.
//!
//! Ported from: org/cloudburstmc/netty/channel/raknet/RakSlidingWindow.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-raknet/src/main/java/org/cloudburstmc/netty/channel/raknet/RakSlidingWindow.java

use crate::datagram::Datagram;

const MAXIMUM_THRESHOLD: i64 = 2000;
const ADDITIONAL_VARIANCE: f64 = 30.0;

#[derive(Debug)]
pub(crate) struct SlidingWindow {
    mtu: f64,
    /// Bytes that may be in flight.
    cwnd: f64,
    /// Where slow start ends, once anything was lost.
    slow_start_threshold: Option<f64>,
    /// Estimated round trip time and its deviation in milliseconds.
    rtt: Option<(f64, f64)>,
    next_congestion_control_block: u32,
    backoff_this_block: bool,
    unacknowledged_bytes: i64,
}

impl SlidingWindow {
    pub fn new(mtu: usize) -> Self {
        Self {
            mtu: mtu as f64,
            cwnd: mtu as f64,
            slow_start_threshold: None,
            rtt: None,
            next_congestion_control_block: 0,
            backoff_this_block: false,
            unacknowledged_bytes: 0,
        }
    }

    pub fn retransmission_bandwidth(&self) -> i64 {
        self.unacknowledged_bytes
    }

    pub fn unacknowledged_bytes(&self) -> usize {
        self.unacknowledged_bytes.try_into().unwrap_or(0)
    }

    pub fn transmission_bandwidth(&self) -> i64 {
        (self.cwnd as i64 - self.unacknowledged_bytes).max(0)
    }

    pub fn on_reliable_send(&mut self, datagram: &Datagram) {
        self.unacknowledged_bytes += datagram.size() as i64;
    }

    /// `next_index` is the index the next datagram gets.
    pub fn on_resend(&mut self, next_index: u32) {
        if !self.backoff_this_block && self.cwnd > self.mtu * 2.0 {
            self.slow_start_threshold = Some((self.cwnd * 0.5).max(self.mtu));
            self.cwnd = self.mtu;
            self.next_congestion_control_block = next_index;
            self.backoff_this_block = true;
        }
    }

    pub fn on_nack(&mut self) {
        if !self.backoff_this_block {
            self.slow_start_threshold = Some(self.cwnd * 0.75);
        }
    }

    pub fn on_ack(&mut self, now: i64, datagram: &Datagram, next_index: u32) {
        self.unacknowledged_bytes -= datagram.size() as i64;
        let rtt = (now - datagram.send_time) as f64;
        self.rtt = Some(match self.rtt {
            None => (rtt, rtt),
            Some((estimated, deviation)) => {
                let difference = rtt - estimated;
                (estimated + 0.05 * difference, deviation + 0.05 * (difference.abs() - deviation))
            }
        });

        let new_period = datagram.index > self.next_congestion_control_block;
        if new_period {
            self.backoff_this_block = false;
            self.next_congestion_control_block = next_index;
        }
        if self.slow_start_threshold.is_none_or(|threshold| self.cwnd <= threshold) {
            self.cwnd += self.mtu;
            if let Some(threshold) = self.slow_start_threshold.filter(|threshold| self.cwnd > *threshold) {
                self.cwnd = threshold + self.mtu * self.mtu / self.cwnd;
            }
        } else if new_period {
            self.cwnd += self.mtu * self.mtu / self.cwnd;
        }
    }

    #[cfg(test)]
    pub fn round_trip(&self) -> Option<f64> {
        self.rtt.map(|(estimated, _)| estimated)
    }

    /// Milliseconds to wait for an acknowledgement before sending again.
    pub fn retransmission_timeout(&self) -> i64 {
        match self.rtt {
            None => MAXIMUM_THRESHOLD,
            Some((estimated, deviation)) => {
                ((2.0 * estimated + 4.0 * deviation + ADDITIONAL_VARIANCE) as i64).min(MAXIMUM_THRESHOLD)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn datagram(index: u32, send_time: i64) -> Datagram {
        Datagram { index, send_time, ..Default::default() }
    }

    #[test]
    fn grows_with_acknowledgements_and_falls_back_once_per_block() {
        let mut window = SlidingWindow::new(1000);
        for index in 0..10 {
            window.on_ack(50, &datagram(index, 0), 10);
        }
        assert_eq!(window.transmission_bandwidth(), 11_000 + 40); // The datagrams were never counted as sent

        window.on_resend(10);
        window.on_resend(11);
        assert_eq!(window.cwnd, 1000.0);
        assert_eq!(window.slow_start_threshold, Some(5500.0));
        window.on_nack();
        assert_eq!(window.slow_start_threshold, Some(5500.0));
        window.on_ack(50, &datagram(11, 0), 12);
        window.on_nack();
        assert_eq!(window.slow_start_threshold, Some(1500.0));
    }

    #[test]
    fn waits_longer_for_slow_and_uneven_peers() {
        let mut window = SlidingWindow::new(1000);
        assert_eq!(window.retransmission_timeout(), 2000);
        window.on_ack(100, &datagram(0, 0), 1);
        assert_eq!(window.retransmission_timeout(), 630);
        for index in 1..200 {
            window.on_ack(100, &datagram(index, 0), index + 1);
        }
        assert_eq!(window.retransmission_timeout(), 230);
        window.on_ack(5000, &datagram(200, 0), 201);
        assert_eq!(window.retransmission_timeout(), 1700);
    }
}
