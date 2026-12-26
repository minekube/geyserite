//! How one player's NetherNet connection is doing.
//!
//! Ported from: org/geysermc/geyser/network/bedrock/nethernet/NetherNetConnectionStats.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/nethernet/NetherNetConnectionStats.java
//!
//! The WebRTC library tells neither the retransmit timeout, the windows nor how often something was
//! sent again, so these are left out, and it counts the bytes instead.

use bedrock_protocol_rs::network::nethernet::NetherNetStats;

/// One line for a list of players.
pub fn summary(player: &str, stats: &NetherNetStats) -> String {
    format!("{player}: round trip {}, queued {}", round_trip(stats), bytes(stats.queued_to_send as u64))
}

/// Everything about one player, a line each.
pub fn details(player: &str, stats: &NetherNetStats) -> String {
    let path = if stats.path.is_empty() { String::new() } else { format!(" ({})", stats.path) };
    format!(
        "{player}{path}\n  Round trip: {}\n  Queued: {} to send, {} received\n  Total: {} sent, {} received",
        round_trip(stats),
        bytes(stats.queued_to_send as u64),
        bytes(stats.unread as u64),
        bytes(stats.bytes_sent),
        bytes(stats.bytes_received)
    )
}

fn round_trip(stats: &NetherNetStats) -> String {
    stats.round_trip.map_or_else(|| "not measured yet".to_owned(), |time| format!("{} ms", time.as_millis()))
}

pub(crate) fn bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KiB", bytes as f64 / KIB),
        _ => format!("{:.1} MiB", bytes as f64 / (KIB * KIB)),
    }
}

/// Ported from: org/geysermc/geyser/network/bedrock/nethernet/NetherNetConnectionStatsTest.java
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn describes_a_connection() {
        let stats = NetherNetStats {
            path: "host -> srflx".to_owned(),
            round_trip: Some(Duration::from_millis(42)),
            queued_to_send: 3072,
            unread: 0,
            datagrams_sent: 200,
            bytes_sent: 122_880,
            datagrams_received: 3000,
            bytes_received: 2_097_152,
        };
        assert_eq!(summary("Steve", &stats), "Steve: round trip 42 ms, queued 3.0 KiB");
        assert_eq!(
            details("Steve", &stats),
            "Steve (host -> srflx)\n  Round trip: 42 ms\n  Queued: 3.0 KiB to send, 0 B received\n  \
             Total: 120.0 KiB sent, 2.0 MiB received"
        );
        let new = NetherNetStats { path: String::new(), round_trip: None, ..stats };
        assert!(details("Steve", &new).starts_with("Steve\n  Round trip: not measured yet\n"));
    }

    #[test]
    fn shortens_byte_counts() {
        assert_eq!([1023, 1024, 1024 * 1536].map(bytes), ["1023 B", "1.0 KiB", "1.5 MiB"]);
    }
}
