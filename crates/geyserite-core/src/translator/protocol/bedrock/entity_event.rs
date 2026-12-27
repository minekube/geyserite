//! Bedrock entity event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/BedrockEntityEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/BedrockEntityEventTranslator.java
//!
//! Handles entity events from Bedrock clients.
//!
//! Note: Most entity events are server→client only. The client only sends
//! EATING_ITEM (for sound feedback) and COMPLETE_TRADE (for villager trading).

use std::time::Duration;

use crate::inventory::ContainerType;
use crate::session::GeyserSession;
use crate::translator::inventory::merchant::select_trade;
use crate::translator::PacketTranslator;
use bedrock_protocol_rs::packet::{EntityEventPacket, EntityEventType};

/// Translator for Bedrock entity event packets
pub struct BedrockEntityEventTranslator;

impl PacketTranslator<EntityEventPacket> for BedrockEntityEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: EntityEventPacket) {
        match packet.event_type {
            EntityEventType::EatingItem => {
                // EATING_ITEM (57) - Resend the packet so we get eating sounds
                // The Bedrock client expects to hear itself eating
                session.send_packet(&packet);
                tracing::trace!("Resent eating item event for sound feedback");
            }
            EntityEventType::CompleteTrade => {
                // COMPLETE_TRADE (62) - Player selected a trade with a villager
                // Send ServerboundSelectTradePacket to Java server
                // The data field contains the trade index
                let trade_index = packet.data;
                session.send_select_trade(trade_index);
                session.schedule_in_event_loop(Duration::from_millis(100), move |session| {
                    let merchant = session
                        .open_inventory()
                        .filter(|open| open.inventory().container_type() == Some(ContainerType::Merchant));
                    if let Some(merchant) = merchant {
                        select_trade(&session, &merchant, trade_index);
                    }
                });

                tracing::debug!("Player selected trade {}", trade_index);
            }
            _ => {
                // Most entity events are server→client only
                // Log unhandled events for debugging
                tracing::trace!(
                    "Entity {} event {:?} data={} (unhandled client→server event)",
                    packet.runtime_entity_id,
                    packet.event_type,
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
    use geyserite_protocol_java::packets::serverbound::ServerboundSelectTradePacket;

    fn event(event_type: EntityEventType) -> EntityEventPacket {
        EntityEventPacket { runtime_entity_id: 1, event_type, data: 2, fire_at_position: None }
    }

    #[tokio::test]
    async fn players_hear_themselves_eat() {
        let session = GeyserSession::for_test().await;
        BedrockEntityEventTranslator.translate(&session, event(EntityEventType::EatingItem));
        let [sent] = &session.take_sent::<EntityEventPacket>()[..] else { panic!("one packet") };
        assert_eq!((sent.runtime_entity_id, sent.event_type, sent.data), (1, EntityEventType::EatingItem, 2));
        assert!(session.sent_java_packets.lock().is_empty());
    }

    #[tokio::test]
    async fn the_server_hears_of_a_trade() {
        let session = GeyserSession::shared_for_test().await;
        BedrockEntityEventTranslator.translate(&session, event(EntityEventType::CompleteTrade));
        let mut trade = bytes::BytesMut::new();
        ServerboundSelectTradePacket::new(2).encode(&mut trade);
        assert_eq!(*session.sent_java_packets.lock(), [(ServerboundSelectTradePacket::PACKET_ID, trade.freeze())]);
        assert!(session.take_sent::<EntityEventPacket>().is_empty());
    }
}
