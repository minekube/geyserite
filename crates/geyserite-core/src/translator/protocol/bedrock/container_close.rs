//! Bedrock container close translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockContainerCloseTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockContainerCloseTranslator.java

use std::time::Duration;

use bedrock_protocol_rs::packet::ContainerClosePacket;

use crate::inventory::ContainerType;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::inventory_utils;

/// Translator for Bedrock container close packets
pub struct BedrockContainerCloseTranslator;

impl PacketTranslator<ContainerClosePacket> for BedrockContainerCloseTranslator {
    fn translate(&self, session: &GeyserSession, packet: ContainerClosePacket) {
        tracing::debug!("{packet:?}");
        let _turn = session.inventory_turn();
        let mut bedrock_id = i32::from(packet.id);

        // Client wants close confirmation
        session.send_packet(&packet);
        session.set_closing_inventory(false);

        let current = session.current_inventory();
        if let Some(holder) = current.as_ref().filter(|_| bedrock_id == -1) {
            let is_merchant = holder.container().is_some_and(|container| {
                container.inventory().container_type() == Some(ContainerType::Merchant)
            });
            // 1.16.200 - window ID is always -1 sent from Bedrock for merchant containers
            if is_merchant {
                bedrock_id = holder.bedrock_id();
            } else if holder.bedrock_id() == session.pending_or_current_bedrock_inventory_id() {
                // 1.21.70: Bedrock can reject opening inventories, which occasionally happens if
                // virtual ones are opened too quickly. We just try and queue a new one.
                holder.with_inventory_mut(session, |inventory| inventory.set_displayed(false));
                if holder.container().is_some_and(|container| container.try_open_again()) {
                    holder.set_pending(session, true);
                    session.schedule_in_event_loop(Duration::from_millis(150), |session| {
                        inventory_utils::schedule_inventory_open(&session);
                    });
                    return;
                }
                tracing::warn!("Exceeded 7 attempts to open a virtual inventory!");
                // Prevent inventory deadlocks by letting the code below close the inventory
                bedrock_id = holder.bedrock_id();
            }
        }

        session.set_pending_or_current_bedrock_inventory_id(-1);

        let Some(holder) = current else {
            // We must wait until current inventory is closed to ensure the form displays and is
            // not immediately closed by the client
            session.form_cache().resend_after_container_close(session);
            return;
        };
        if bedrock_id == holder.bedrock_id() {
            // Send close confirmation to Java edition if container closing is client-initiated
            inventory_utils::send_java_container_close(session, &holder);
            inventory_utils::close_inventory(session, Some(&holder), false);
        } else {
            inventory_utils::open_pending_inventory(session);
        }
    }
}

impl BedrockContainerCloseTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockContainerCloseTranslator {
    fn default() -> Self {
        Self::new()
    }
}
