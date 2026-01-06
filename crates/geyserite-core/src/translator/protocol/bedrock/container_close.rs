//! Bedrock container close translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockContainerCloseTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockContainerCloseTranslator.java
//!
//! Handles container close requests from Bedrock clients.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrockrs_proto::v786::packets::ContainerClosePacket;
use bedrockrs_proto::v786::GamePackets;

/// Legacy container type enum (for backwards compatibility exports)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerType {
    None,
    Inventory,
    Container,
    Workbench,
    Furnace,
    EnchantingTable,
    BrewingStand,
    Anvil,
    Dispenser,
    Dropper,
    Hopper,
    Cauldron,
    MinecartChest,
    MinecartHopper,
    Horse,
    Beacon,
    StructureEditor,
    Trading,
    CommandBlock,
    Jukebox,
    Armor,
    Hand,
    CompoundCreator,
    ElementConstructor,
    MaterialReducer,
    LabTable,
    Loom,
    Lectern,
    Grindstone,
    BlastFurnace,
    Smoker,
    Stonecutter,
    Cartography,
    Hud,
    JigsawEditor,
    SmithingTable,
    ChestBoat,
    DecoratedPot,
    Crafter,
}

/// Legacy packet type (for backwards compatibility exports)
#[derive(Debug, Clone)]
pub struct ServerboundContainerClosePacket {
    pub window_id: i8,
    pub container_type: ContainerType,
    pub server_initiated: bool,
}

/// Translator for Bedrock container close packets
pub struct BedrockContainerCloseTranslator;

impl PacketTranslator<ContainerClosePacket> for BedrockContainerCloseTranslator {
    fn translate(&self, session: &GeyserSession, packet: ContainerClosePacket) {
        // Get container ID from packet - ContainerID is an enum
        let bedrock_id = format!("{:?}", packet.container_id);
        let bedrock_id_num: i8 = match packet.container_id {
            bedrockrs_proto::v786::enums::ContainerID::Inventory => 0,
            bedrockrs_proto::v786::enums::ContainerID::First => 1,
            bedrockrs_proto::v786::enums::ContainerID::Last => 100,
            bedrockrs_proto::v786::enums::ContainerID::Offhand => 119,
            bedrockrs_proto::v786::enums::ContainerID::Armor => 120,
            bedrockrs_proto::v786::enums::ContainerID::SelectionSlots => 122,
            bedrockrs_proto::v786::enums::ContainerID::PlayerOnlyUI => 124,
            _ => -1,
        };

        tracing::debug!(
            "Container close: container_id={}, type={:?}, server_initiated={}",
            bedrock_id,
            packet.container_type,
            packet.server_initiated_close
        );

        // Send close confirmation back to client (always echo the packet)
        // Client expects this echo to confirm the close was processed
        let response = ContainerClosePacket {
            container_id: packet.container_id.clone(),
            container_type: packet.container_type.clone(),
            server_initiated_close: false, // Our response is not server-initiated
        };
        session.queue_upstream_packet(GamePackets::ContainerClose(response));

        // Reset closing inventory flag
        session.set_closing_inventory(false);

        // Get current inventory holder
        let holder = session.open_inventory();
        let current_container_id = session.open_container_id();

        // Handle -1 window ID (rejection case in 1.21.70+)
        // When Bedrock rejects opening an inventory, it sends close with ID -1
        if bedrock_id_num == -1 {
            if let Some(ref holder) = *holder {
                // Check if this is a merchant inventory (always uses -1)
                // or if we need to retry opening the virtual inventory
                let holder_bedrock_id = holder.java_id(); // TODO: Use bedrock_id once added

                if session.pending_bedrock_inventory_id() == holder_bedrock_id {
                    // Virtual inventory was rejected, try to reopen
                    let attempts = session.get_container_open_attempts();
                    if attempts < 7 {
                        session.increment_container_open_attempts();
                        tracing::debug!(
                            "Virtual inventory rejected, scheduling retry (attempt {})",
                            attempts + 1
                        );
                        // Schedule retry using NetworkStackLatency hack
                        session.schedule_virtual_inventory_retry();
                        return;
                    } else {
                        tracing::warn!("Exceeded 7 attempts to open virtual inventory!");
                    }
                }
            }
        }

        // Reset pending/current bedrock inventory ID
        session.set_pending_bedrock_inventory_id(-1);

        // Close the inventory holder if the IDs match
        drop(holder); // Release the read lock before calling close
        if current_container_id >= 0 {
            // Send Java container close if this was client-initiated
            if !packet.server_initiated_close {
                session.send_container_close(current_container_id);
                tracing::debug!("Sent Java container close for ID {}", current_container_id);
            }

            // Close the inventory in our state
            session.close_current_inventory(false);
        }

        // Try to open any pending inventory
        session.try_open_pending_inventory();

        // If no holder was open, resend any cached forms
        // (forms are blocked while inventories are open)
        if current_container_id < 0 {
            session.resend_cached_forms();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_close_inventory() {
        let packet = ServerboundContainerClosePacket {
            window_id: 0,
            container_type: ContainerType::Inventory,
            server_initiated: false,
        };
        assert_eq!(packet.window_id, 0);
    }

    #[test]
    fn test_server_initiated() {
        let packet = ServerboundContainerClosePacket {
            window_id: 1,
            container_type: ContainerType::Container,
            server_initiated: true,
        };
        assert!(packet.server_initiated);
    }
}
