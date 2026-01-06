//! Java keep alive translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaKeepAliveTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaKeepAliveTranslator.java
//!
//! Handles keep alive packets from the Java server by forwarding them
//! to the Bedrock client as NetworkStackLatencyPacket for ping measurement.

use bedrockrs_proto::v786::packets::NetworkStackLatencyPacket;
use bedrockrs_proto::v786::GamePackets;

use geyserite_protocol_java::packets::clientbound::ClientboundKeepAlivePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java keep alive packets
///
/// The keep alive ID is forwarded to the Bedrock client as a
/// NetworkStackLatencyPacket timestamp. When the client responds,
/// we can measure the round-trip latency and respond to the Java server.
pub struct JavaKeepAliveTranslator;

impl PacketTranslator<ClientboundKeepAlivePacket> for JavaKeepAliveTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundKeepAlivePacket) {
        // TODO: Check if ping forwarding is enabled in config
        // if !session.geyser().config().gameplay().forward_player_ping() {
        //     return;
        // }

        // Store the keep alive ID in cache for when client responds
        session.add_keep_alive(packet.id);

        let mut timestamp = packet.id;

        // Handle edge case for Long.MIN_VALUE (no absolute value representation)
        if timestamp == i64::MIN {
            timestamp = i64::MAX;
        } else {
            timestamp = timestamp.abs();
        }

        // Bedrock will overflow on timestamps that are too large
        // Keep leftmost digits for easier debugging
        while timestamp > 10_000_000_000 {
            timestamp /= 10;
        }

        let latency_packet = NetworkStackLatencyPacket {
            creation_time: timestamp as u64,
            is_from_server: true,
        };

        tracing::debug!(
            "Forwarding keep alive to Bedrock (id: {}, timestamp: {})",
            packet.id,
            timestamp
        );

        // Send immediately for accurate latency measurement
        session.queue_upstream_packet_immediately(GamePackets::NetworkStackLatency(latency_packet));
    }
}
