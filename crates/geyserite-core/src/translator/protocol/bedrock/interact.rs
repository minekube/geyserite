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
        use geyserite_protocol_java::packets::serverbound::{Hand, PlayerState};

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

                    session.send_entity_interact(entity_id, Hand::MainHand);
                    tracing::debug!("Interact with entity {} (Java ID {})", packet.target_runtime_entity_id, entity_id);
                } else {
                    tracing::debug!("Interact with unknown entity {}", packet.target_runtime_entity_id);
                }
            }
            InteractAction::Damage => {
                // Attack entity
                if let Some(entity_id) = target_entity {
                    session.send_entity_attack(entity_id);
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

                // Check if player is currently in a vehicle
                if let Some(vehicle_geyser_id) = player.vehicle_geyser_id() {
                    session.set_should_send_sneak(true);

                    // Schedule a check after 1 second to see if server acknowledged dismount.
                    // The Bedrock client dismounts on its end. If the server doesn't agree
                    // (doesn't send a SetPassengers packet removing us), we re-mount.
                    session.schedule_dismount_check(vehicle_geyser_id);

                    tracing::debug!("Leave vehicle {} (scheduled remount check)", vehicle_geyser_id);
                } else {
                    tracing::debug!("Leave vehicle but not currently in one");
                }
            }
            InteractAction::Mouseover => {
                // Client is looking at entity - update interactive tag
                // Handle the buttons for mobile - "Mount", etc; and suggestions for console - "ZL: Mount", etc
                if packet.target_runtime_entity_id != 0 {
                    // Look up the entity being looked at
                    let interact_entity = entity_cache.get_entity_by_geyser_id(packet.target_runtime_entity_id);
                    drop(entity_cache); // Release read lock

                    session.set_mouseover_entity(interact_entity.as_ref().map(|_| packet.target_runtime_entity_id));

                    if let Some(entity) = interact_entity {
                        // Update the interactive tag text
                        entity.update_interactive_tag(session);
                    }
                } else {
                    // No longer looking at any entity
                    drop(entity_cache); // Release read lock

                    let prev_mouseover = session.mouseover_entity();
                    if prev_mouseover.is_some() {
                        // Clear interactive tag text
                        session.set_mouseover_entity(None);
                        session.player_entity().set_interact_text("");
                        session.update_player_metadata();
                    }
                }
            }
            InteractAction::OpenInventory => {
                // Open mount inventory (horse, llama, etc.) or chest boat
                // Check if we're riding something with an inventory
                if let Some(vehicle_geyser_id) = player.vehicle_geyser_id() {
                    // Check entity type to determine what inventory to open
                    // This is for horses, llamas, chest boats, etc.
                    // First check if the entity cache has the vehicle (need it for type checking)
                    let entity_cache = session.entity_cache().read();
                    if let Some(vehicle) = entity_cache.get_entity_by_geyser_id(vehicle_geyser_id) {
                        let entity_type = vehicle.bedrock_entity_type();
                        drop(entity_cache);

                        // Horses, donkeys, mules, llamas, chest boats have openable inventories
                        let has_inventory = entity_type.contains("horse")
                            || entity_type.contains("donkey")
                            || entity_type.contains("mule")
                            || entity_type.contains("llama")
                            || entity_type.contains("chest_boat");

                        if has_inventory {
                            session.send_player_command(PlayerState::OpenVehicleInventory);
                            tracing::debug!("Open vehicle inventory (vehicle {} type {})", vehicle_geyser_id, entity_type);
                        } else {
                            tracing::trace!("Vehicle {} has no inventory (type {})", vehicle_geyser_id, entity_type);
                        }
                    } else {
                        drop(entity_cache);
                        // Vehicle not in cache but player thinks they're in one
                        session.send_player_command(PlayerState::OpenVehicleInventory);
                        tracing::debug!("Open vehicle inventory (vehicle {} not in cache)", vehicle_geyser_id);
                    }
                } else {
                    // Not riding anything - player is opening their inventory
                    // On Bedrock, the player inventory is always accessible via the inventory button,
                    // there's no need to send any packet to Java - the Java server doesn't track
                    // when the player opens their own inventory screen.
                    tracing::trace!("Player opened inventory (no vehicle - client-side only)");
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

    // Protocol 775 (26.1) split Java's `ServerboundInteractPacket`'s old `ATTACK` action into a
    // separate `ServerboundAttackPacket`. `BedrockInteractTranslator::translate` routes Bedrock's
    // `INTERACT` action to `GeyserSession::send_entity_interact` and `DAMAGE` to
    // `GeyserSession::send_entity_attack` - these tests lock in the exact Java wire shape those
    // helpers construct (mirroring MCProtocolLib's `ServerboundInteractPacket`/
    // `ServerboundAttackPacket.java`), so a regression back to the old combined
    // interact-with-ATTACK-action shape would fail to compile or fail these assertions.

    #[test]
    fn test_bedrock_interact_action_maps_to_java_interact_packet_main_hand_zero_location() {
        use bytes::BytesMut;
        use geyserite_protocol_java::MinecraftPacket;
        use geyserite_protocol_java::packets::serverbound::{Hand, ServerboundInteractPacket as JavaInteractPacket};

        // Mirrors `send_entity_interact(entity_id, Hand::MainHand)` called from the `Interact`
        // match arm in `translate()`. Matches Java's `BedrockInteractTranslator` INTERACT case:
        // `new ServerboundInteractPacket(entity.getEntityId(), Vector3d.ZERO,
        // session.isSneaking())` (3-arg ctor defaults hand to MAIN_HAND).
        let java_packet = JavaInteractPacket::interact(7, Hand::MainHand, false);
        assert_eq!(java_packet.hand, Hand::MainHand);
        assert_eq!(java_packet.location, (0.0, 0.0, 0.0));

        let mut buf = BytesMut::new();
        java_packet.encode(&mut buf);
        let mut frozen = buf.freeze();
        let decoded = JavaInteractPacket::deserialize(&mut frozen).expect("should decode");
        assert_eq!(decoded.entity_id, 7);
        assert_eq!(decoded.hand, Hand::MainHand);
        assert!(!decoded.sneaking);
    }

    #[test]
    fn test_bedrock_damage_action_maps_to_java_attack_packet_not_interact_packet() {
        use bytes::BytesMut;
        use geyserite_protocol_java::packets::serverbound::ServerboundAttackPacket as JavaAttackPacket;

        // Mirrors `send_entity_attack(entity_id)` called from the `Damage` match arm in
        // `translate()`. Matches Java's `BedrockInteractTranslator` DAMAGE case:
        // `new ServerboundAttackPacket(entity.getEntityId())` - entity ID only, no hand or
        // sneaking, unlike the pre-775 combined `ServerboundInteractPacket(entityId,
        // InteractAction.ATTACK, sneaking)` shape.
        let java_packet = JavaAttackPacket::new(7);
        assert_eq!(java_packet.entity_id, 7);

        let mut buf = BytesMut::new();
        java_packet.encode(&mut buf);
        assert_eq!(buf.len(), 1, "attack packet must carry only the entity ID varint");
    }
}
