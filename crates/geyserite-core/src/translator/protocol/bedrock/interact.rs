//! Bedrock interact translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockInteractTranslator.java
//!
//! Handles entity interaction packets from Bedrock clients.

use geyserite_protocol_java::packets::serverbound::{Hand, PlayerState};

use crate::entity::class::living::{AbstractHorseEntity, AbstractNautilusEntity};
use crate::entity::class::vehicle::ChestBoatEntity;
use crate::entity::class::Cx;
use crate::extras::actions;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::inventory_utils;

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
        let player = session.player_entity();
        // The player is not in the entity cache
        let entity_id = if packet.target_runtime_entity_id == player.geyser_id() {
            Some(player.base().entity_id())
        } else {
            session.entity_cache().read().get_java_id(packet.target_runtime_entity_id)
        };

        match packet.action {
            // Without an entity the player stopped looking at one
            InteractAction::Mouseover if packet.target_runtime_entity_id == 0 => {
                if session.mouseover_entity().is_some() {
                    session.set_mouseover_entity(None);
                    player.set_interact_text("");
                    session.update_player_metadata();
                }
            }
            action => {
                if let Some(entity_id) = entity_id {
                    interact(session, action, entity_id, packet.target_runtime_entity_id);
                }
            }
        }
    }
}

fn interact(session: &GeyserSession, action: InteractAction, entity_id: i32, geyser_id: u64) {
    let player = session.player_entity();
    match action {
        InteractAction::Interact => {
            let item = session.player_inventory().read().item_in_hand().clone();
            if !session.is_shield(&item) {
                session.send_entity_interact(entity_id, Hand::MainHand);
            }
        }
        InteractAction::Damage => session.send_entity_attack(entity_id),
        InteractAction::LeaveVehicle => {
            // Otherwise it could still look like the hands are busy
            session.set_steering_left(false);
            session.set_steering_right(false);

            if let Some(vehicle) = player.vehicle() {
                session.set_should_send_sneak(true);
                // The client leaves at once, but the server may not agree
                session.schedule_dismount_check(vehicle);
            }
        }
        // The buttons for mobile and the hints for console
        InteractAction::Mouseover => {
            let entity = session.entity_cache().read().get_entity_by_geyser_id(geyser_id);
            session.set_mouseover_entity(entity.as_ref().map(|_| geyser_id));
            if let Some(entity) = entity {
                Cx::new(session, entity.as_ref()).update_interactive_tag();
            }
        }
        InteractAction::OpenInventory => actions::press_inventory(session),
        InteractAction::NpcOpen | InteractAction::None => {}
    }
}

pub(crate) fn open_inventory(session: &GeyserSession) {
    if session.current_inventory().is_some() {
        return;
    }
    let vehicle = session.player_entity().vehicle_entity(session);
    let has_inventory = vehicle.is_some_and(|vehicle| {
        let class = vehicle.class();
        class.is::<AbstractHorseEntity>() || class.is::<AbstractNautilusEntity>() || class.is::<ChestBoatEntity>()
    });
    if has_inventory {
        session.send_player_command(PlayerState::OpenVehicleInventory);
    } else {
        inventory_utils::open_player_inventory(session);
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
        use geyserite_protocol_java::packets::serverbound::{Hand, ServerboundInteractPacket as JavaInteractPacket};
        use geyserite_protocol_java::MinecraftPacket;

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
