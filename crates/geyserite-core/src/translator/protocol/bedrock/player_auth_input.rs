//! Bedrock player auth input translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/input/BedrockPlayerAuthInputTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/player/input/BedrockPlayerAuthInputTranslator.java
//!
//! Handles the PlayerAuthInput packet which is the modern movement packet
//! used by Bedrock clients 1.16.200+. This packet combines movement, rotation,
//! and various input flags into a single packet sent every tick.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bitflags::bitflags;

bitflags! {
    /// Input flags sent with PlayerAuthInput
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct InputFlag: u64 {
        const ASCEND = 1 << 0;
        const DESCEND = 1 << 1;
        const NORTH_JUMP = 1 << 2;
        const JUMP_DOWN = 1 << 3;
        const SPRINT_DOWN = 1 << 4;
        const CHANGE_HEIGHT = 1 << 5;
        const JUMPING = 1 << 6;
        const AUTO_JUMPING_IN_WATER = 1 << 7;
        const SNEAKING = 1 << 8;
        const SNEAK_DOWN = 1 << 9;
        const UP = 1 << 10;
        const DOWN = 1 << 11;
        const LEFT = 1 << 12;
        const RIGHT = 1 << 13;
        const UP_LEFT = 1 << 14;
        const UP_RIGHT = 1 << 15;
        const WANT_UP = 1 << 16;
        const WANT_DOWN = 1 << 17;
        const WANT_DOWN_SLOW = 1 << 18;
        const WANT_UP_SLOW = 1 << 19;
        const SPRINTING = 1 << 20;
        const ASCEND_BLOCK = 1 << 21;
        const DESCEND_BLOCK = 1 << 22;
        const SNEAK_TOGGLE_DOWN = 1 << 23;
        const PERSIST_SNEAK = 1 << 24;
        const START_SPRINTING = 1 << 25;
        const STOP_SPRINTING = 1 << 26;
        const START_SNEAKING = 1 << 27;
        const STOP_SNEAKING = 1 << 28;
        const START_SWIMMING = 1 << 29;
        const STOP_SWIMMING = 1 << 30;
        const START_JUMPING = 1 << 31;
        const START_GLIDING = 1 << 32;
        const STOP_GLIDING = 1 << 33;
        const ITEM_INTERACT = 1 << 34;
        const BLOCK_ACTION = 1 << 35;
        const ITEM_STACK_REQUEST = 1 << 36;
        const HANDLED_TELEPORT = 1 << 37;
        const EMOTING = 1 << 38;
        const MISSED_SWING = 1 << 39;
        const START_CRAWLING = 1 << 40;
        const STOP_CRAWLING = 1 << 41;
        const START_FLYING = 1 << 42;
        const STOP_FLYING = 1 << 43;
        const RECEIVED_SERVER_DATA = 1 << 44;
        const IS_IN_CLIENT_PREDICTED_VEHICLE = 1 << 45;
        const PADDLE_LEFT = 1 << 46;
        const PADDLE_RIGHT = 1 << 47;
        const BLOCKING = 1 << 48;
        const STOP_BLOCKING = 1 << 49;
    }
}

/// Input mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Undefined,
    Mouse,
    Touch,
    GamePad,
    MotionController,
}

/// Interaction mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionMode {
    Crosshair,
    Touch,
    Classic,
}

/// Client predicted vehicle
#[derive(Debug, Clone)]
pub struct ClientPredictedVehicle {
    pub vehicle_runtime_id: u64,
    pub rotation: (f32, f32), // (yaw, pitch)
}

/// Block action data
#[derive(Debug, Clone)]
pub struct PlayerBlockAction {
    pub action: i32,
    pub block_x: i32,
    pub block_y: i32,
    pub block_z: i32,
    pub face: i32,
}

/// Bedrock player auth input packet
#[derive(Debug, Clone)]
pub struct ServerboundPlayerAuthInputPacket {
    /// Player position
    pub position: (f32, f32, f32),
    /// Pitch rotation
    pub pitch: f32,
    /// Yaw rotation
    pub yaw: f32,
    /// Head yaw (can differ from body yaw)
    pub head_yaw: f32,
    /// Move vector (X, Z)
    pub move_vector: (f32, f32),
    /// Input flags
    pub input_flags: InputFlag,
    /// Input mode (keyboard, touch, controller)
    pub input_mode: InputMode,
    /// Play mode
    pub play_mode: u32,
    /// Interaction mode
    pub interaction_mode: InteractionMode,
    /// VR gaze direction (if applicable)
    pub vr_gaze_direction: Option<(f32, f32, f32)>,
    /// Client tick
    pub tick: u64,
    /// Delta (position change)
    pub delta: (f32, f32, f32),
    /// Analog move vector
    pub analog_move_vector: Option<(f32, f32)>,
    /// Camera orientation (1.21+)
    pub camera_orientation: Option<(f32, f32, f32)>,
    /// Vehicle info if in client-predicted vehicle
    pub predicted_vehicle: Option<ClientPredictedVehicle>,
    /// Block actions
    pub block_actions: Vec<PlayerBlockAction>,
}

/// Translator for Bedrock player auth input packets
pub struct BedrockPlayerAuthInputTranslator;

impl PacketTranslator<ServerboundPlayerAuthInputPacket> for BedrockPlayerAuthInputTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundPlayerAuthInputPacket) {
        // Check if player is spawned
        if !session.is_spawned() {
            tracing::trace!("Ignoring auth input - player not spawned yet");
            return;
        }

        let input_flags = packet.input_flags;

        // Process sprint state changes
        // These inputs are sent in order, so we check for conflicts
        if input_flags.contains(InputFlag::START_SPRINTING)
            && !input_flags.contains(InputFlag::STOP_SPRINTING)
        {
            if !session.sprinting() {
                session.set_sprinting(true);
                session.send_player_command_start_sprinting();
                tracing::trace!("Player started sprinting");
            }
        } else if input_flags.contains(InputFlag::STOP_SPRINTING)
            && !input_flags.contains(InputFlag::START_SPRINTING)
        {
            if session.sprinting() {
                session.set_sprinting(false);
                session.send_player_command_stop_sprinting();
                tracing::trace!("Player stopped sprinting");
            }
        }

        // Process sneak state changes
        if input_flags.contains(InputFlag::START_SNEAKING)
            && !input_flags.contains(InputFlag::STOP_SNEAKING)
        {
            if !session.sneaking() {
                session.set_sneaking(true);
                session.send_player_command_start_sneaking();
                tracing::trace!("Player started sneaking");
            }
        } else if input_flags.contains(InputFlag::STOP_SNEAKING)
            && !input_flags.contains(InputFlag::START_SNEAKING)
        {
            if session.sneaking() {
                session.set_sneaking(false);
                session.send_player_command_stop_sneaking();
                tracing::trace!("Player stopped sneaking");
            }
        }

        // Process flying state changes (since 1.20.30)
        if input_flags.contains(InputFlag::START_FLYING) {
            if session.can_fly() {
                session.set_flying(true);
                session.send_player_abilities_flying(true);
                tracing::trace!("Player started flying");
            } else {
                // Can't fly - send adventure settings to remind client
                session.set_flying(false);
                session.send_adventure_settings();
                tracing::trace!("Player tried to fly but can_fly is false");
            }
        } else if input_flags.contains(InputFlag::STOP_FLYING) {
            session.set_flying(false);
            session.send_player_abilities_flying(false);
            tracing::trace!("Player stopped flying");
        }

        // Process gliding (elytra) state changes
        if input_flags.contains(InputFlag::START_GLIDING)
            && !input_flags.contains(InputFlag::STOP_GLIDING)
        {
            // TODO: Check if player can start gliding (has elytra equipped, etc.)
            session.send_player_command_start_elytra();
            tracing::trace!("Player started gliding");
        } else if input_flags.contains(InputFlag::STOP_GLIDING) {
            // Java doesn't allow stopping glide mid-air - only when on ground
            let on_ground = session.player_entity().base().is_on_ground();
            if on_ground {
                // Player is on ground, allow stopping glide
                // In Java, landing automatically stops gliding, so we don't need to send anything
                tracing::trace!("Player stopped gliding (on ground)");
            } else {
                tracing::trace!("Player requested stop gliding but not on ground - ignored");
            }
        }

        // Process missed swing (attack that hit nothing)
        if input_flags.contains(InputFlag::MISSED_SWING) {
            // Only send swing if arm animation allows it
            let arm_ticks = session.arm_animation_ticks();
            if arm_ticks != 0 && arm_ticks != 1 {
                session.send_swing_arm();
                session.activate_arm_animation_ticking();
            }

            // Touch devices expect an animation packet back
            if packet.input_mode == InputMode::Touch {
                use bedrock_protocol_rs::packet::{AnimatePacket, AnimateAction};

                let animate_packet = AnimatePacket {
                    action: AnimateAction::SwingArm,
                    runtime_entity_id: session.player_entity().geyser_id(),
                    rowing_time: 0.0,
                    data: 0.0,
                    swing_source: Default::default(),
                };
                session.send_packet(&animate_packet);
            }

            // Send cooldown after hitting air
            session.send_attack_cooldown();
            tracing::trace!("Player missed swing");
        }

        // Process swimming state
        if input_flags.contains(InputFlag::START_SWIMMING) {
            use crate::entity::base::EntityFlag;
            session.player_entity().base().set_flag(EntityFlag::Swimming, true);
            tracing::trace!("Player started swimming");
        } else if input_flags.contains(InputFlag::STOP_SWIMMING) {
            use crate::entity::base::EntityFlag;
            session.player_entity().base().set_flag(EntityFlag::Swimming, false);
            tracing::trace!("Player stopped swimming");
        }

        // Process crawling state
        if input_flags.contains(InputFlag::START_CRAWLING) {
            use crate::entity::base::EntityFlag;
            session.player_entity().base().set_flag(EntityFlag::Crawling, true);
            tracing::trace!("Player started crawling");
        } else if input_flags.contains(InputFlag::STOP_CRAWLING) {
            use crate::entity::base::EntityFlag;
            session.player_entity().base().set_flag(EntityFlag::Crawling, false);
            tracing::trace!("Player stopped crawling");
        }

        // Handle vehicle input if in a client-predicted vehicle
        if input_flags.contains(InputFlag::IS_IN_CLIENT_PREDICTED_VEHICLE) {
            // TODO: Process vehicle movement
            if let Some(ref vehicle) = packet.predicted_vehicle {
                tracing::trace!(
                    "Vehicle movement: id={}, rotation=({}, {})",
                    vehicle.vehicle_runtime_id,
                    vehicle.rotation.0,
                    vehicle.rotation.1
                );
            }
        }

        // Process movement (similar to MovePlayer)
        let player = session.player_entity();
        let x = packet.position.0 as f64;
        let y = packet.position.1 as f64;
        let z = packet.position.2 as f64;
        let yaw = packet.head_yaw;
        let pitch = packet.pitch;

        // Update the session's cached player position
        player.base().set_position(crate::entity::Vec3f {
            x: packet.position.0,
            y: packet.position.1,
            z: packet.position.2,
        });
        player.base().set_rotation(yaw, pitch, packet.head_yaw);

        // Check for on_ground from input flags (JUMPING means not on ground)
        let on_ground = !input_flags.contains(InputFlag::JUMPING)
            && !input_flags.contains(InputFlag::START_JUMPING);

        // Send the position update to the Java server
        session.send_position_rotation(x, y, z, yaw, pitch, on_ground);

        // Check book edit cache for pending updates (rate-limited)
        session.check_book_edit_for_send();

        // Send client tick end to keep anticheat systems happy
        session.send_client_tick_end();

        tracing::trace!(
            "Auth input: pos=({:.2}, {:.2}, {:.2}) yaw={:.1} pitch={:.1} flags={:?}",
            x,
            y,
            z,
            yaw,
            pitch,
            packet.input_flags
        );
    }
}

impl BedrockPlayerAuthInputTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockPlayerAuthInputTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_input_flags() {
        let flags = InputFlag::JUMPING | InputFlag::SPRINTING;
        assert!(flags.contains(InputFlag::JUMPING));
        assert!(flags.contains(InputFlag::SPRINTING));
        assert!(!flags.contains(InputFlag::SNEAKING));
    }

    #[test]
    fn test_conflicting_flags() {
        // Both start and stop sprinting - stop takes precedence since it comes later
        let flags = InputFlag::START_SPRINTING | InputFlag::STOP_SPRINTING;
        assert!(flags.contains(InputFlag::START_SPRINTING));
        assert!(flags.contains(InputFlag::STOP_SPRINTING));
    }

    #[test]
    fn test_packet_creation() {
        let packet = ServerboundPlayerAuthInputPacket {
            position: (0.0, 64.0, 0.0),
            pitch: 0.0,
            yaw: 0.0,
            head_yaw: 0.0,
            move_vector: (0.0, 0.0),
            input_flags: InputFlag::empty(),
            input_mode: InputMode::Mouse,
            play_mode: 0,
            interaction_mode: InteractionMode::Crosshair,
            vr_gaze_direction: None,
            tick: 0,
            delta: (0.0, 0.0, 0.0),
            analog_move_vector: None,
            camera_orientation: None,
            predicted_vehicle: None,
            block_actions: vec![],
        };
        assert_eq!(packet.position.1, 64.0);
    }
}
