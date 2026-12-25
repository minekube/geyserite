//! Java container set content translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetContentTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetContentTranslator.java

use std::fmt::Display;

pub use geyserite_protocol_java::packets::ClientboundContainerSetContentPacket;

use super::container_set_slot::update_smithing_table_output;
use crate::session::GeyserSession;
use crate::translator::inventory::smithing;
use crate::translator::PacketTranslator;
use crate::util::inventory_utils;

/// Translator for Java container set content packets
pub struct JavaContainerSetContentTranslator;

impl PacketTranslator<ClientboundContainerSetContentPacket> for JavaContainerSetContentTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundContainerSetContentPacket) {
        let _turn = session.inventory_turn();
        let Some(holder) = session.get_inventory(packet.container_id) else {
            return;
        };

        let size = holder.size() as usize;
        for (slot, item) in packet.items.iter().enumerate() {
            if slot >= size {
                log_container_content_overflow(
                    crate::privacy::runtime_detail(&session.username()),
                    slot,
                    size,
                );
                // 1.18.1 behavior: the previous items will be correctly set, but the state ID and
                // carried item will not, as this produces a stack trace on the client.
                holder.update_inventory(session);
                return;
            }
            holder.set_item(session, slot as i32, session.item_from_java(item));
        }
        holder.update_inventory(session);
        session.set_state_id(&holder, packet.state_id);

        session.set_cursor(session.item_from_java(&packet.carried_item));
        inventory_utils::update_cursor(session);

        if holder.is_smithing() {
            // On 1.21.1, the recipe output is sometimes only updated here. This can be replicated
            // with shift-clicking the last item into the smithing table.
            if let Some(output) = packet.items.get(smithing::OUTPUT as usize) {
                update_smithing_table_output(session, &holder, smithing::OUTPUT, output);
            }
        }
    }
}

/// Production log boundary for the session identity in a malformed inventory update.
pub(crate) fn log_container_content_overflow(player: impl Display, slot: usize, inventory_size: usize) {
    tracing::warn!(
        "ContainerSetContentPacket sent to {} exceeds inventory size! Slot {} >= Size {}",
        player,
        slot,
        inventory_size
    );
}

impl JavaContainerSetContentTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaContainerSetContentTranslator {
    fn default() -> Self {
        Self::new()
    }
}
