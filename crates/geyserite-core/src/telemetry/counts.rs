//! What is counted for a session, and the metrics that all sessions together become
//!
//! No Java counterpart: Java Geyser only has the statistics of bStats.
//!
//! The counters are in the connections and the session. Nothing here runs for a packet.

use std::time::Duration;

use bedrock_protocol_rs::network::{Connection, Moved, Traffic};

use super::otlp::{Label, Metric};
use crate::network::DownstreamSession;

const RECEIVED: &[Label] = &[("network.io.direction", "receive")];
const SENT: &[Label] = &[("network.io.direction", "transmit")];

/// A number of a session that only grows
pub struct Counter {
    pub metric: Metric,
    pub labels: &'static [Label],
    /// What it is called in the record of the session
    pub attribute: &'static str,
}

const fn counter(
    name: &'static str,
    unit: &'static str,
    labels: &'static [Label],
    attribute: &'static str,
    description: &'static str,
) -> Counter {
    Counter { metric: Metric { name, unit, description }, labels, attribute }
}

pub const COUNT: usize = 20;

/// In the order of [`Counts`]. The points of a metric are next to each other.
pub const COUNTERS: [Counter; COUNT] = [
    counter(
        "geyserite.bedrock.io",
        "By",
        RECEIVED,
        "geyserite.bedrock.received",
        "Batches of Bedrock clients, compressed, without RakNet or NetherNet",
    ),
    counter("geyserite.bedrock.io", "By", SENT, "geyserite.bedrock.sent", ""),
    counter(
        "geyserite.bedrock.uncompressed.io",
        "By",
        RECEIVED,
        "geyserite.bedrock.received.uncompressed",
        "The same, before compression",
    ),
    counter("geyserite.bedrock.uncompressed.io", "By", SENT, "geyserite.bedrock.sent.uncompressed", ""),
    counter(
        "geyserite.bedrock.packets",
        "{packet}",
        RECEIVED,
        "geyserite.bedrock.received.packets",
        "Packets of Bedrock clients",
    ),
    counter("geyserite.bedrock.packets", "{packet}", SENT, "geyserite.bedrock.sent.packets", ""),
    counter(
        "geyserite.java.io",
        "By",
        RECEIVED,
        "geyserite.java.received",
        "Contents of the TCP connections to Java servers, compressed",
    ),
    counter("geyserite.java.io", "By", SENT, "geyserite.java.sent", ""),
    counter(
        "geyserite.java.uncompressed.io",
        "By",
        RECEIVED,
        "geyserite.java.received.uncompressed",
        "The same, before compression",
    ),
    counter("geyserite.java.uncompressed.io", "By", SENT, "geyserite.java.sent.uncompressed", ""),
    counter(
        "geyserite.java.packets",
        "{packet}",
        RECEIVED,
        "geyserite.java.received.packets",
        "Packets of Java servers",
    ),
    counter("geyserite.java.packets", "{packet}", SENT, "geyserite.java.sent.packets", ""),
    counter(
        "geyserite.bedrock.network.io",
        "By",
        RECEIVED,
        "geyserite.bedrock.network.received",
        "Contents of the UDP datagrams of RakNet and NetherNet, with what is sent again",
    ),
    counter("geyserite.bedrock.network.io", "By", SENT, "geyserite.bedrock.network.sent", ""),
    counter(
        "geyserite.bedrock.network.datagrams",
        "{datagram}",
        RECEIVED,
        "geyserite.bedrock.network.received.datagrams",
        "How many of these datagrams there are. Each has another 28 bytes of headers with IPv4, and 48 with IPv6",
    ),
    counter("geyserite.bedrock.network.datagrams", "{datagram}", SENT, "geyserite.bedrock.network.sent.datagrams", ""),
    counter(
        "geyserite.raknet.resends",
        "{datagram}",
        &[],
        "geyserite.raknet.resent",
        "Datagrams of RakNet that were sent again, as the client missed them or didn't confirm them in time",
    ),
    counter(
        "geyserite.raknet.missing",
        "{datagram}",
        &[],
        "geyserite.raknet.missing",
        "Datagrams of RakNet clients that never arrived",
    ),
    counter(
        "geyserite.chunks.translated",
        "{chunk}",
        &[],
        "geyserite.chunks.translated",
        "Chunks for clients. A slow one doesn't get those that it doesn't need anymore",
    ),
    counter(
        "geyserite.server.switches",
        "{switch}",
        &[],
        "geyserite.server.switches",
        "How often a proxy sent a player to another Java server",
    ),
];

/// The numbers of [`COUNTERS`]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts(pub [u64; COUNT]);

/// What only the telemetry of a session counts
#[derive(Debug, Clone, Copy, Default)]
pub struct GameCounts {
    pub chunks: u64,
    pub switches: u64,
}

impl Counts {
    pub fn read(connection: &Connection, server: Option<&DownstreamSession>, game: GameCounts) -> Self {
        let both = |traffic: &Traffic| (traffic.received.read(), traffic.sent.read());
        let (from_client, to_client) = both(connection.traffic());
        let (from_server, to_server) = server.map(|server| both(server.traffic())).unwrap_or_default();
        let raknet = connection.raknet_stats().unwrap_or_default();
        let network = match connection.nethernet_stats() {
            Some(it) => [it.bytes_received, it.bytes_sent, it.datagrams_received, it.datagrams_sent],
            None => [raknet.bytes_received, raknet.bytes_sent, raknet.datagrams_received, raknet.datagrams_sent],
        };
        let sides = |received: Moved, sent: Moved| {
            let numbers = [received.bytes, sent.bytes, received.uncompressed, sent.uncompressed];
            [&numbers[..], &[received.packets, sent.packets]].concat()
        };
        let numbers = [
            sides(from_client, to_client),
            sides(from_server, to_server),
            network.into(),
            vec![raknet.resent, raknet.missing, game.chunks, game.switches],
        ];
        Self(numbers.concat().try_into().expect("as many as there are counters"))
    }

    pub fn add_since(&mut self, now: Self, before: Self) {
        for (sum, (now, before)) in self.0.iter_mut().zip(now.0.into_iter().zip(before.0)) {
            *sum += now.saturating_sub(before);
        }
    }

    /// The larger ones of both. A datagram that seemed to be lost can still arrive, but was counted already.
    pub fn most(self, other: Self) -> Self {
        Self(std::array::from_fn(|index| self.0[index].max(other.0[index])))
    }
}

/// How often something took how long. Many threads can add to it.
pub struct Histogram {
    /// In seconds
    bounds: &'static [f64],
    counts: Box<[std::sync::atomic::AtomicU64]>,
    nanoseconds: std::sync::atomic::AtomicU64,
}

impl Histogram {
    pub fn new(bounds: &'static [f64]) -> Self {
        Self {
            bounds,
            counts: (0..=bounds.len()).map(|_| Default::default()).collect(),
            nanoseconds: Default::default(),
        }
    }

    pub fn add(&self, duration: Duration) {
        use std::sync::atomic::Ordering::Relaxed;
        let seconds = duration.as_secs_f64();
        let index = self.bounds.partition_point(|bound| *bound < seconds);
        self.counts[index].fetch_add(1, Relaxed);
        self.nanoseconds.fetch_add(duration.as_nanos() as u64, Relaxed);
    }

    pub fn durations(&self) -> super::otlp::Durations {
        use std::sync::atomic::Ordering::Relaxed;
        super::otlp::Durations {
            bounds: self.bounds,
            counts: self.counts.iter().map(|count| count.load(Relaxed)).collect(),
            sum: Duration::from_nanos(self.nanoseconds.load(Relaxed)).as_secs_f64(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_only_late_is_not_counted_twice() {
        let missing = |number| {
            let mut counts = Counts::default();
            counts.0[17] = number;
            counts
        };
        assert_eq!(COUNTERS[17].metric.name, "geyserite.raknet.missing");
        let (mut sum, mut before) = (Counts::default(), Counts::default());
        for now in [3, 2, 3, 4] {
            sum.add_since(missing(now), before);
            before = before.most(missing(now));
        }
        assert_eq!(sum, missing(4));
    }

    #[test]
    fn a_duration_is_in_the_part_that_ends_with_it() {
        let histogram = Histogram::new(&[0.1, 1.0]);
        for milliseconds in [1, 100, 101, 5000] {
            histogram.add(Duration::from_millis(milliseconds));
        }
        let durations = histogram.durations();
        assert_eq!((&durations.counts[..], durations.sum), (&[2, 1, 1][..], 5.202));
    }
}
