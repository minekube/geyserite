//! Bedrock interact translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockInteractTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockInteractTranslator.java
//!
//! Handles entity interaction packets from Bedrock clients.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Interact action type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractAction {
    /// No action
    None,
    /// Interact (right-click)
    Interact,
    /// Damage (attack)
    Damage,
    /// Leave vehicle
    LeaveVehicle,
    /// Mouseover (looking at entity)
    Mouseover,
    /// NPC open
    NpcOpen,
    /// Open inventory
    OpenInventory,
}

/// Bedrock interact packet
#[derive(Debug, Clone)]
pub struct ServerboundInteractPacket {
    /// Action type
    pub action: InteractAction,
    /// Target entity runtime ID
    pub target_runtime_entity_id: u64,
    /// Mouse position X (for mouseover)
    pub mouse_x: f32,
    /// Mouse position Y
    pub mouse_y: f32,
    /// Mouse position Z
    pub mouse_z: f32,
}

/// Translator for Bedrock interact packets
pub struct BedrockInteractTranslator;

impl PacketTranslator<ServerboundInteractPacket> for BedrockInteractTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundInteractPacket) {
        use geyserite_protocol_java::packets::serverbound::{InteractAction as JavaInteractAction, Hand, PlayerState};

        // Get the target entity
        let entity_cache = session.entity_cache().read();

        // Check if it's the player entity
        let player = session.player_entity();
        let target_entity = if packet.target_runtime_entity_id == player.geyser_id() {
            // Interacting with self (rare)
            Some(player.base().entity_id())
        } else {
            // Look up entity in cache
            entity_cache.get_java_id(packet.target_runtime_entity_id)
        };

        match packet.action {
            InteractAction::Interact => {
                // Right-click interaction with entity
                if let Some(entity_id) = target_entity {
                    // Don't interact if holding shield (Bedrock behavior)
                    // Shield Java item ID is typically 1156 in 1.21+
                    const SHIELD_ITEM_ID: i32 = 1156;
                    let item_in_hand = session.player_inventory().read().item_in_hand().clone();
                    if item_in_hand.is(SHIELD_ITEM_ID) {
                        tracing::debug!("Ignoring interact - holding shield");
                        return;
                    }

                    session.send_entity_interact(entity_id, JavaInteractAction::Interact, Hand::MainHand);
                    tracing::debug!("Interact with entity {} (Java ID {})", packet.target_runtime_entity_id, entity_id);
                } else {
                    tracing::debug!("Interact with unknown entity {}", packet.target_runtime_entity_id);
                }
            }
            InteractAction::Damage => {
                // Attack entity
                if let Some(entity_id) = target_entity {
                    session.send_entity_interact(entity_id, JavaInteractAction::Attack, Hand::MainHand);
                    tracing::debug!("Attack entity {} (Java ID {})", packet.target_runtime_entity_id, entity_id);
                } else {
                    tracing::debug!("Attack unknown entity {}", packet.target_runtime_entity_id);
                }
            }
            InteractAction::LeaveVehicle => {
                // Dismount from vehicle
                // Reset steering to avoid triggering isHandsBusy
                session.set_steering_left(false);
                session.set_steering_right(false);

                // The Bedrock client dismounts on its end. The server may not agree.
                // If server doesn't acknowledge, we need to remount the player.
                // This is handled by setting a flag and checking after a timeout.
                session.set_should_send_sneak(true);

                // TODO: Schedule a future to check if server acknowledged dismount
                // If not, send SetEntityLinkPacket to re-mount the player

                tracing::debug!("Leave vehicle {}", packet.target_runtime_entity_id);
            }
            InteractAction::Mouseover => {
                // Client is looking at entity - update interactive tag
                if packet.target_runtime_entity_id != 0 {
                    // Set the mouseover entity for interactive tag updates
                    drop(entity_cache); // Release read lock before write
                    session.set_mouseover_entity(Some(packet.target_runtime_entity_id));

                    // TODO: Update interactive tag text on the entity
                    // entity.update_interactive_tag();
                } else {
                    // No longer looking at any entity
                    session.set_mouseover_entity(None);
                    // Clear interactive tag text
                    // player.clear_interact_text(session);
                }
            }
            InteractAction::OpenInventory => {
                // Open mount inventory (horse, llama, etc.) or chest boat
                // Check if we're riding something with an inventory
                if let Some(vehicle_geyser_id) = player.vehicle_geyser_id() {
                    // Check entity type to determine what inventory to open
                    // For horses, send OpenVehicleInventory
                    session.send_player_command(PlayerState::OpenVehicleInventory);
                    tracing::debug!("Open vehicle inventory (vehicle {})", vehicle_geyser_id);
                } else {
                    // Not riding anything - this might be opening player inventory
                    // TODO: Open player inventory screen
                    tracing::debug!("Open inventory (not in vehicle)");
                }
            }
            InteractAction::NpcOpen => {
                // NPC interaction (Bedrock Education Edition feature)
                // Not typically used in Java Edition
                tracing::trace!("NPC open action (education feature)");
            }
            InteractAction::None => {
                // No action
            }
        }
    }
}

impl BedrockInteractTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockInteractTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_interact() {
        let packet = ServerboundInteractPacket {
            action: InteractAction::Interact,
            target_runtime_entity_id: 123,
            mouse_x: 0.0,
            mouse_y: 0.0,
            mouse_z: 0.0,
        };
        assert_eq!(packet.action, InteractAction::Interact);
    }

    #[test]
    fn test_leave_vehicle() {
        let packet = ServerboundInteractPacket {
            action: InteractAction::LeaveVehicle,
            target_runtime_entity_id: 456,
            mouse_x: 0.0,
            mouse_y: 0.0,
            mouse_z: 0.0,
        };
        assert_eq!(packet.action, InteractAction::LeaveVehicle);
    }
}
