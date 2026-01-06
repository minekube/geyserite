//! Bedrock entity event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/BedrockEntityEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/BedrockEntityEventTranslator.java
//!
//! Handles entity events from Bedrock clients.
//!
//! Note: Most entity events are server→client only. The client only sends
//! EATING_ITEM (for sound feedback) and COMPLETE_TRADE (for villager trading).

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrockrs_proto::v786::enums::ActorEvent;
use bedrockrs_proto::v786::packets::ActorEventPacket;
use bedrockrs_proto::v786::types::ActorRuntimeID;
use bedrockrs_proto::v786::GamePackets;

/// Translator for Bedrock entity event packets
pub struct BedrockEntityEventTranslator;

impl PacketTranslator<ActorEventPacket> for BedrockEntityEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: ActorEventPacket) {
        match packet.event_id {
            ActorEvent::Feed => {
                // EATING_ITEM (57) - Resend the packet so we get eating sounds
                // The Bedrock client expects to hear itself eating
                let resend = ActorEventPacket {
                    target_runtime_id: packet.target_runtime_id.clone(),
                    event_id: ActorEvent::Feed,
                    data: packet.data,
                };
                session.queue_upstream_packet(GamePackets::ActorEvent(resend));
                tracing::trace!("Resent eating item event for sound feedback");
            }
            ActorEvent::NotifyTrade => {
                // COMPLETE_TRADE (62) - Player selected a trade with a villager
                // Send ServerboundSelectTradePacket to Java server
                // The data field contains the trade index
                let trade_index = packet.data;
                session.send_select_trade(trade_index);

                tracing::debug!("Player selected trade {}", trade_index);
            }
            _ => {
                // Most entity events are server→client only
                // Log unhandled events for debugging
                tracing::trace!(
                    "Entity {} event {:?} data={} (unhandled client→server event)",
                    packet.target_runtime_id.0,
                    packet.event_id,
                    packet.data
                );
            }
        }
    }
}

impl BedrockEntityEventTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockEntityEventTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_event_translator_exists() {
        let _translator = BedrockEntityEventTranslator::new();
    }
}
