//! Java container set data translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetDataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetDataTranslator.java
//!
//! This translator handles container property updates like furnace progress,
//! brewing stand progress, enchanting table levels, etc.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java container set data packet
///
/// Updates a single property of an inventory (progress bars, levels, etc.)
#[derive(Debug, Clone)]
pub struct ClientboundContainerSetDataPacket {
    /// Container ID (window ID)
    pub container_id: i32,
    /// Property index
    pub property: i32,
    /// Property value
    pub value: i32,
}

/// Container property types for different inventory types
pub mod container_properties {
    /// Furnace properties
    pub mod furnace {
        pub const BURN_TIME: i32 = 0;
        pub const BURN_TIME_TOTAL: i32 = 1;
        pub const COOK_TIME: i32 = 2;
        pub const COOK_TIME_TOTAL: i32 = 3;
    }

    /// Brewing stand properties
    pub mod brewing_stand {
        pub const BREW_TIME: i32 = 0;
        pub const FUEL: i32 = 1;
    }

    /// Enchanting table properties
    pub mod enchanting {
        pub const LEVEL_REQUIREMENT_TOP: i32 = 0;
        pub const LEVEL_REQUIREMENT_MIDDLE: i32 = 1;
        pub const LEVEL_REQUIREMENT_BOTTOM: i32 = 2;
        pub const ENCHANT_SEED: i32 = 3;
        pub const ENCHANT_ID_TOP: i32 = 4;
        pub const ENCHANT_ID_MIDDLE: i32 = 5;
        pub const ENCHANT_ID_BOTTOM: i32 = 6;
        pub const ENCHANT_LEVEL_TOP: i32 = 7;
        pub const ENCHANT_LEVEL_MIDDLE: i32 = 8;
        pub const ENCHANT_LEVEL_BOTTOM: i32 = 9;
    }

    /// Beacon properties
    pub mod beacon {
        pub const POWER_LEVEL: i32 = 0;
        pub const PRIMARY_EFFECT: i32 = 1;
        pub const SECONDARY_EFFECT: i32 = 2;
    }

    /// Anvil properties
    pub mod anvil {
        pub const REPAIR_COST: i32 = 0;
    }

    /// Lectern properties
    pub mod lectern {
        pub const PAGE: i32 = 0;
    }
}

/// Translator for Java container set data packets
pub struct JavaContainerSetDataTranslator;

impl PacketTranslator<ClientboundContainerSetDataPacket> for JavaContainerSetDataTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundContainerSetDataPacket) {
        // Get the open inventory
        let open_inventory = session.open_inventory();

        if let Some(ref holder) = *open_inventory {
            // Check if this is the right container
            if holder.java_id() != packet.container_id {
                tracing::debug!(
                    "Container data for wrong container: expected {}, got {}",
                    holder.java_id(),
                    packet.container_id
                );
                return;
            }

            // Update the property and send to Bedrock client
            holder.update_property(session, packet.property, packet.value);

            tracing::trace!(
                "Container {} property {} = {}",
                packet.container_id,
                packet.property,
                packet.value
            );
        } else if packet.container_id == 0 {
            // Player inventory doesn't use container data
            tracing::trace!("Container data for player inventory ignored");
        } else {
            tracing::debug!(
                "Container data for container {} but no inventory open",
                packet.container_id
            );
        }
    }
}

impl JavaContainerSetDataTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaContainerSetDataTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundContainerSetDataPacket {
            container_id: 1,
            property: container_properties::furnace::COOK_TIME,
            value: 100,
        };

        assert_eq!(packet.container_id, 1);
        assert_eq!(packet.property, 2);
        assert_eq!(packet.value, 100);
    }

    #[test]
    fn test_property_constants() {
        assert_eq!(container_properties::furnace::BURN_TIME, 0);
        assert_eq!(container_properties::brewing_stand::BREW_TIME, 0);
        assert_eq!(container_properties::enchanting::ENCHANT_SEED, 3);
    }
}
