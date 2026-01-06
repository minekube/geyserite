//! Bedrock toggle crafter slot request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockToggleCrafterSlotRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockToggleCrafterSlotRequestTranslator.java
//!
//! Handles crafter slot toggle requests from Bedrock clients (1.21+ crafter block).

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Bedrock toggle crafter slot request packet
#[derive(Debug, Clone)]
pub struct ServerboundToggleCrafterSlotRequestPacket {
    /// Block position X
    pub x: i32,
    /// Block position Y
    pub y: i32,
    /// Block position Z
    pub z: i32,
    /// Slot to toggle (0-8)
    pub slot: u8,
    /// New disabled state (Bedrock uses "disabled", Java uses "enabled")
    pub disabled: bool,
}

/// Translator for Bedrock toggle crafter slot request packets
///
/// The crafter block has 9 slots that can be individually enabled/disabled.
/// This controls which slots participate in crafting.
pub struct BedrockToggleCrafterSlotRequestTranslator;

impl PacketTranslator<ServerboundToggleCrafterSlotRequestPacket>
    for BedrockToggleCrafterSlotRequestTranslator
{
    fn translate(
        &self,
        session: &GeyserSession,
        packet: ServerboundToggleCrafterSlotRequestPacket,
    ) {
        // Get the currently open container (should be a crafter)
        let container_id = session.open_container_id();
        if container_id < 0 {
            tracing::debug!(
                "Crafter slot toggle but no container open at ({}, {}, {})",
                packet.x,
                packet.y,
                packet.z
            );
            return;
        }

        // In a full implementation, we'd verify the open inventory is a CrafterContainer:
        // if let Some(inventory) = session.open_inventory() {
        //     if !inventory.is_crafter() {
        //         return;
        //     }
        // }

        // Note: Bedrock uses "disabled", Java uses "enabled"
        // So we invert the disabled flag to get the enabled state
        let enabled = !packet.disabled;

        tracing::debug!(
            "Crafter slot {} toggle: enabled={} at ({}, {}, {}) container={}",
            packet.slot,
            enabled,
            packet.x,
            packet.y,
            packet.z,
            container_id
        );

        session.send_container_slot_state_changed(packet.slot as i32, container_id, enabled);
    }
}

impl BedrockToggleCrafterSlotRequestTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockToggleCrafterSlotRequestTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_toggle_slot() {
        let packet = ServerboundToggleCrafterSlotRequestPacket {
            x: 0,
            y: 64,
            z: 0,
            slot: 4,
            disabled: true,
        };
        assert!(packet.disabled);
        assert_eq!(packet.slot, 4);
    }

    #[test]
    fn test_state_inversion() {
        // Bedrock disabled=true means Java enabled=false
        let packet = ServerboundToggleCrafterSlotRequestPacket {
            x: 0,
            y: 64,
            z: 0,
            slot: 0,
            disabled: true,
        };
        let java_enabled = !packet.disabled;
        assert!(!java_enabled);

        // Bedrock disabled=false means Java enabled=true
        let packet2 = ServerboundToggleCrafterSlotRequestPacket {
            x: 0,
            y: 64,
            z: 0,
            slot: 0,
            disabled: false,
        };
        let java_enabled2 = !packet2.disabled;
        assert!(java_enabled2);
    }
}
