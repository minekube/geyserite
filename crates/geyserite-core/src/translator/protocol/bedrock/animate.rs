//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockAnimateTranslator.java

use std::time::Duration;

use bedrock_protocol_rs::packet::{AnimateAction, AnimatePacket};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct BedrockAnimateTranslator;

impl PacketTranslator<AnimatePacket> for BedrockAnimateTranslator {
    fn translate(&self, session: &GeyserSession, packet: AnimatePacket) {
        if !session.is_spawned() || packet.action != AnimateAction::SwingArm {
            return;
        }

        // Touch clients send the swing into the air with their input, and this packet 1-2 ticks later
        if hit_air(session) {
            return;
        }

        // Windows clients send this packet first, and often the input in the same tick. This also
        // has to arrive after an attack.
        let half_tick = Duration::from_micros((session.milliseconds_per_tick() * 500.0) as u64);
        session.schedule_in_event_loop(half_tick, |session| {
            // Bedrock can swing more than once in a tick, for example with much haste. Packet
            // limiters kick players for it: https://github.com/GeyserMC/Geyser/issues/2875
            if session.arm_animation_ticks() != 0 && !hit_air(&session) && !session.is_spectator() {
                session.send_arm_swing();
                session.activate_arm_animation_ticking();
            }
        });
    }
}

fn hit_air(session: &GeyserSession) -> bool {
    session.ticks() - session.last_air_hit_tick() < 3
}
