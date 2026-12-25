//! Bedrock network stack latency translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockNetworkStackLatencyTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockNetworkStackLatencyTranslator.java
//!
//! Handles network stack latency responses from Bedrock clients.
//! Updated in upstream commit 531221321 to use callback-based approach.
//!
//! The callback queue stores functions to be executed when the client responds.
//! This is used for keep alive, ping, form image loading, and inventory opening.

use bedrock_protocol_rs::packet::NetworkStackLatencyPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translator for Bedrock network stack latency packets
///
/// Polls and executes callbacks from the latency ping cache.
/// Callbacks are added by send_network_latency_stack_packet() and executed
/// in the order they were sent.
pub struct BedrockNetworkStackLatencyTranslator;

impl PacketTranslator<NetworkStackLatencyPacket> for BedrockNetworkStackLatencyTranslator {
    fn translate(&self, session: &GeyserSession, packet: NetworkStackLatencyPacket) {
        // We should receive these packets in the same order they were sent
        // Poll the callback and execute it
        let latency_ping = session.poll_latency_ping();

        match latency_ping {
            Some(callback) => {
                tracing::trace!(
                    "Executing latency callback (timestamp: {})",
                    packet.timestamp
                );
                callback(session);
            }
            None => {
                tracing::debug!(
                    "Received a latency packet that we don't have a ping for: timestamp={}",
                    packet.timestamp
                );
            }
        }
    }
}

impl BedrockNetworkStackLatencyTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockNetworkStackLatencyTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use parking_lot::Mutex;

    #[tokio::test]
    async fn answers_run_what_waits_for_them_in_order() {
        let session = GeyserSession::for_test().await;
        let ran = Arc::new(Mutex::new(Vec::new()));
        for name in ["first", "second"] {
            let ran = ran.clone();
            session.send_network_latency_stack_packet(1, false, move |_| ran.lock().push(name));
        }
        // The client may round the time, so only the order counts. The third answer is for nothing.
        for expected in [&["first"][..], &["first", "second"], &["first", "second"]] {
            let answer = NetworkStackLatencyPacket { timestamp: -1, needs_response: false };
            BedrockNetworkStackLatencyTranslator.translate(&session, answer);
            assert_eq!(*ran.lock(), expected);
        }
    }
}
