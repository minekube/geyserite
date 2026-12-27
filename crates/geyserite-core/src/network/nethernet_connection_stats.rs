//! How one player's NetherNet connection is doing.
//!
//! Ported from: org/geysermc/geyser/network/bedrock/nethernet/NetherNetConnectionStats.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/nethernet/NetherNetConnectionStats.java

use bedrock_protocol_rs::network::nethernet::NetherNetStats;

/// One line for a list of players.
pub fn summary(player: &str, stats: &NetherNetStats) -> String {
    let sctp = &stats.sctp;
    format!(
        "{player}: round trip {} ms, queued {}, retransmitted {}, timeouts {}",
        sctp.rtt.as_millis(),
        bytes(stats.queued_to_send as u64),
        sctp.retransmitted_chunks,
        sctp.timeouts
    )
}

/// Everything about one player, a line each.
pub fn details(player: &str, stats: &NetherNetStats) -> String {
    let sctp = &stats.sctp;
    let path = if stats.path.is_empty() { String::new() } else { format!(" ({})", stats.path) };
    [
        format!("{player}{path}"),
        format!("  Round trip: {} ms, retransmit timeout {} ms", sctp.rtt.as_millis(), sctp.rto.as_millis()),
        format!(
            "  Windows: congestion {}, client receive {}",
            bytes(sctp.congestion_window.into()),
            bytes(sctp.peer_receive_window.into())
        ),
        format!(
            "  Queued: {} to send ({} chunks in flight), {} received",
            bytes(stats.queued_to_send as u64),
            sctp.unacknowledged_chunks,
            bytes((sctp.receive_queue + stats.unread) as u64)
        ),
        format!(
            "  Retransmitted: {} chunks ({} fast retransmits), timeouts: {}",
            sctp.retransmitted_chunks, sctp.fast_retransmits, sctp.timeouts
        ),
        format!("  Gap reports from the client: {}", sctp.gap_reports),
    ]
    .join("\n")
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
    use bedrock_protocol_rs::network::nethernet::SctpStats;
    use std::time::Duration;

    #[test]
    fn describes_a_connection() {
        let stats = NetherNetStats {
            sctp: SctpStats {
                rtt: Duration::from_millis(42),
                rto: Duration::from_millis(300),
                congestion_window: 122_880,
                peer_receive_window: 262_144,
                unacknowledged_chunks: 12,
                receive_queue: 0,
                retransmitted_chunks: 15,
                fast_retransmits: 4,
                timeouts: 1,
                gap_reports: 30,
            },
            path: "host -> srflx".to_owned(),
            round_trip: Some(Duration::from_millis(41)),
            queued_to_send: 3072,
            unread: 0,
            datagrams_sent: 200,
            bytes_sent: 122_880,
            datagrams_received: 3000,
            bytes_received: 2_097_152,
        };
        assert_eq!(summary("Steve", &stats), "Steve: round trip 42 ms, queued 3.0 KiB, retransmitted 15, timeouts 1");
        assert_eq!(
            details("Steve", &stats),
            "Steve (host -> srflx)\n  Round trip: 42 ms, retransmit timeout 300 ms\n  \
             Windows: congestion 120.0 KiB, client receive 256.0 KiB\n  \
             Queued: 3.0 KiB to send (12 chunks in flight), 0 B received\n  \
             Retransmitted: 15 chunks (4 fast retransmits), timeouts: 1\n  \
             Gap reports from the client: 30"
        );
        let new = NetherNetStats { path: String::new(), ..stats };
        assert!(details("Steve", &new).starts_with("Steve\n  Round trip: 42 ms, "));
    }

    #[test]
    fn shortens_byte_counts() {
        assert_eq!([1023, 1024, 1024 * 1536].map(bytes), ["1023 B", "1.0 KiB", "1.5 MiB"]);
    }
}
