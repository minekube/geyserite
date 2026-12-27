//! What the player presses
//!
//! Ported from: org/geysermc/geyser/session/cache/InputCache.java

use std::collections::BTreeSet;

use bedrock_protocol_rs::packet::{InputInteractionModel, InputMode, PlayerAuthInputData, PlayerAuthInputPacket};
use geyserite_protocol_java::packets::serverbound::ServerboundPlayerInputPacket;
use parking_lot::Mutex;

use crate::entity::spectate::EntitySpectateHelper;
use crate::entity::EntityFlag;
use crate::session::GeyserSession;

/// Java clients send their position at least this often, even if they don't move
const POSITION_REMINDER_TICKS: u32 = 20;

/// The keys of a Java player
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Keys {
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub shift: bool,
    pub sprint: bool,
}

#[derive(Default)]
pub struct InputCache(Mutex<State>);

#[derive(Default)]
struct State {
    keys: Keys,
    input_mode: InputMode,
    last_horizontal_collision: bool,
    ticks_since_last_move_packet: u32,
    jump_charge: JumpCharge,
}

/// How long the player already holds the jump key on a horse
#[derive(Default)]
struct JumpCharge {
    /// Negative while the vehicle rests after a jump
    ticks: i32,
    scale: f32,
}

impl InputCache {
    /// Tells the Java server what the player presses, if that changed. That's before the position,
    /// as of Java 1.21.2.
    pub fn process_inputs(&self, session: &GeyserSession, packet: &PlayerAuthInputPacket) {
        let has = |input| packet.input_data.contains(&input);
        if EntitySpectateHelper::is_spectating(session) && has(PlayerAuthInputData::JumpPressedRaw) {
            EntitySpectateHelper::cycle_mode(session);
        }
        self.0.lock().input_mode = packet.input_mode;

        let sneaking = is_sneaking(
            &packet.input_data,
            packet.input_mode,
            session.sneaking(),
            session.flying(),
            session.player_entity().is_inside_scaffolding(),
        );
        let (forward, backward, left, right) = directions(packet);
        let keys = Keys {
            forward,
            backward,
            left,
            right,
            // The raw values also come with locked input. But not always, like with a shield on
            // mobile, and in water the client may jump on its own.
            jump: has(PlayerAuthInputData::JumpCurrentRaw)
                || has(PlayerAuthInputData::JumpDown)
                || has(PlayerAuthInputData::AutoJumpingInWater),
            shift: session.should_send_sneak() || sneaking,
            sprint: has(PlayerAuthInputData::SprintDown),
        };

        if session.sneaking() != sneaking {
            if sneaking {
                session.start_sneaking(true);
            } else {
                session.stop_sneaking(true);
            }
        } else if sneaking {
            // The shield goes up again after its cooldown, without sneaking again
            let player = session.player_entity();
            let is_busy = player.base().get_flag(EntityFlag::Blocking) || player.base().get_flag(EntityFlag::UsingItem);
            if !is_busy && session.attempt_to_block() {
                player.update_bedrock_metadata(session);
            }
        }

        let old_keys = std::mem::replace(&mut self.0.lock().keys, keys);
        if old_keys != keys {
            session.send_java(ServerboundPlayerInputPacket::PACKET_ID, |buf| {
                ServerboundPlayerInputPacket::new(
                    keys.forward,
                    keys.backward,
                    keys.left,
                    keys.right,
                    keys.jump,
                    keys.shift,
                    keys.sprint,
                )
                .encode(buf);
            });
        }
        session.set_should_send_sneak(false);
    }

    pub fn was_jumping(&self) -> bool {
        self.0.lock().keys.jump
    }

    pub fn input_mode(&self) -> InputMode {
        self.0.lock().input_mode
    }

    pub fn set_input_mode(&self, input_mode: InputMode) {
        self.0.lock().input_mode = input_mode;
    }

    pub fn last_horizontal_collision(&self) -> bool {
        self.0.lock().last_horizontal_collision
    }

    pub fn set_last_horizontal_collision(&self, collision: bool) {
        self.0.lock().last_horizontal_collision = collision;
    }

    pub fn mark_position_packet_sent(&self) {
        self.0.lock().ticks_since_last_move_packet = 0;
    }

    /// Counts a tick. Returns whether to send the position although the player did not move.
    pub fn should_send_position_reminder(&self) -> bool {
        let mut state = self.0.lock();
        state.ticks_since_last_move_packet += 1;
        state.ticks_since_last_move_packet >= POSITION_REMINDER_TICKS
    }

    /// Charges the jump of a vehicle while the player holds the key. Returns its strength from 0
    /// to 100 once they let go.
    pub fn charge_vehicle_jump(&self, was_jumping: bool, holds_jump: bool) -> Option<i32> {
        let charge = &mut self.0.lock().jump_charge;
        if charge.ticks < 0 {
            charge.ticks += 1;
            if charge.ticks == 0 {
                charge.scale = 0.0;
            }
        }
        match (was_jumping, holds_jump) {
            (true, false) => {
                charge.ticks = -10;
                return Some((charge.scale * 100.0).floor() as i32);
            }
            (false, true) => *charge = JumpCharge::default(),
            (true, true) => {
                charge.ticks += 1;
                charge.scale = if charge.ticks < 10 {
                    charge.ticks as f32 * 0.1
                } else {
                    0.8 + 2.0 / (charge.ticks - 9) as f32 * 0.1
                };
            }
            (false, false) => {}
        }
        None
    }

    pub fn reset_vehicle_jump(&self) {
        self.0.lock().jump_charge.scale = 0.0;
    }
}

/// Whether the player goes forward, backward, left and right. A touch player with the classic
/// controls has buttons for it, also in the corners. Everything with a joystick sends a vector.
fn directions(packet: &PlayerAuthInputPacket) -> (bool, bool, bool, bool) {
    use PlayerAuthInputData as D;
    let is_classic_touch = has_classic_touch_controls(packet);
    if packet.input_mode != InputMode::Mouse && !is_classic_touch {
        let (x, y) = packet.analog_move_vector;
        return (y > 0.0, y < 0.0, x > 0.0, x < 0.0);
    }
    let has = |input, corners: [D; 2]| {
        packet.input_data.contains(&input)
            || (is_classic_touch && corners.iter().any(|it| packet.input_data.contains(it)))
    };
    (
        has(D::Up, [D::UpLeft, D::UpRight]),
        has(D::Down, [D::DownLeft, D::DownRight]),
        has(D::Left, [D::UpLeft, D::DownLeft]),
        has(D::Right, [D::UpRight, D::DownRight]),
    )
}

pub fn has_classic_touch_controls(packet: &PlayerAuthInputPacket) -> bool {
    packet.input_mode == InputMode::Touch && packet.input_interaction_model == InputInteractionModel::Classic
}

/// The `Sneaking` input can't be used, it stays on if a player opens a chest while they sneak
fn is_sneaking(
    input: &BTreeSet<PlayerAuthInputData>,
    input_mode: InputMode,
    was_sneaking: bool,
    flying: bool,
    inside_scaffolding: bool,
) -> bool {
    use PlayerAuthInputData as D;
    if flying {
        // There is no start and stop then. Mobile sends the first one, Windows the second one.
        return input.contains(&D::Descend) || input.contains(&D::SneakDown);
    }
    // Mobile players go down in scaffolding block by block, without this they would start and stop
    // to sneak on each one. The others keep the input too, but don't descend like that.
    if input.contains(&D::PersistSneak) && input_mode == InputMode::Touch && inside_scaffolding {
        return input.contains(&D::DescendBlock) && input.contains(&D::SneakCurrentRaw);
    }
    // Both can come at once, then the last one counts
    if input.contains(&D::StopSneaking) {
        false
    } else {
        was_sneaking || input.contains(&D::StartSneaking)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PlayerAuthInputData as D;

    fn sneaks(input: &[D], mode: InputMode, was_sneaking: bool, flying: bool, scaffolding: bool) -> bool {
        is_sneaking(&input.iter().copied().collect(), mode, was_sneaking, flying, scaffolding)
    }

    #[test]
    fn the_last_sneak_input_counts() {
        assert!(!sneaks(&[D::StartSneaking, D::StopSneaking], InputMode::Mouse, true, false, false));
        assert!(sneaks(&[D::StartSneaking], InputMode::Mouse, false, false, false));
        assert!(sneaks(&[], InputMode::Mouse, true, false, false));
    }

    #[test]
    fn a_flying_player_descends_to_sneak() {
        assert!(sneaks(&[D::Descend], InputMode::Gamepad, false, true, false));
        assert!(sneaks(&[D::SneakDown], InputMode::Mouse, false, true, false));
        assert!(!sneaks(&[D::StartSneaking], InputMode::Mouse, true, true, false));
    }

    #[test]
    fn a_touch_player_descends_in_scaffolding() {
        let descend = [D::PersistSneak, D::DescendBlock, D::SneakCurrentRaw];
        assert!(sneaks(&descend, InputMode::Touch, false, false, true));
        assert!(!sneaks(&descend[..2], InputMode::Touch, true, false, true));
        assert!(sneaks(&descend[..2], InputMode::Touch, true, false, false));
        assert!(sneaks(&descend[..2], InputMode::Gamepad, true, false, true));
    }

    #[test]
    fn classic_touch_controls_have_corners() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.input_mode = InputMode::Touch;
        packet.input_interaction_model = InputInteractionModel::Classic;
        packet.set_flag(D::UpLeft);
        assert_eq!(directions(&packet), (true, false, true, false));

        // With a joystick only the vector counts
        packet.input_interaction_model = InputInteractionModel::Crosshair;
        packet.analog_move_vector = (-0.5, -0.1);
        assert_eq!(directions(&packet), (false, true, false, true));
    }

    #[test]
    fn a_vehicle_jumps_with_the_charge_of_a_java_client() {
        let input = InputCache::default();
        assert_eq!(input.charge_vehicle_jump(false, true), None);
        for _ in 0..5 {
            assert_eq!(input.charge_vehicle_jump(true, true), None);
        }
        assert_eq!(input.charge_vehicle_jump(true, false), Some(50));

        // It's the strongest in the middle, then it goes down to 80
        input.charge_vehicle_jump(false, true);
        for _ in 0..10 {
            input.charge_vehicle_jump(true, true);
        }
        assert_eq!(input.charge_vehicle_jump(true, false), Some(100));
        input.charge_vehicle_jump(false, true);
        for _ in 0..100 {
            input.charge_vehicle_jump(true, true);
        }
        assert_eq!(input.charge_vehicle_jump(true, false), Some(80));
    }

    #[test]
    fn a_position_is_due_after_a_second() {
        let input = InputCache::default();
        assert!((1..20).all(|_| !input.should_send_position_reminder()));
        assert!(input.should_send_position_reminder());
        input.mark_position_packet_sent();
        assert!(!input.should_send_position_reminder());
    }
}
