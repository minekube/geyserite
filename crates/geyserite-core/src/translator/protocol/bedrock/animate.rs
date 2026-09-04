//! Bedrock animate translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockAnimateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockAnimateTranslator.java
//!
//! Handles animation packets from the Bedrock client, such as arm swings.

use std::time::Duration;

use bedrock_protocol_rs::packet::AnimateAction;
use bedrock_protocol_rs::packet::AnimatePacket;
use geyserite_protocol_java::packets::serverbound::GameMode;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Bedrock animate packets
///
/// When the Bedrock player swings their arm, we forward this to the Java server.
/// The full implementation handles complex timing for packet limiters and
/// touch device vs Windows differences.
pub struct BedrockAnimateTranslator;

impl PacketTranslator<AnimatePacket> for BedrockAnimateTranslator {
    fn translate(&self, session: &GeyserSession, packet: AnimatePacket) {
        // Stop the player sending animations before they have fully spawned into the server
        if !session.is_spawned() {
            return;
        }

        match packet.action {
            AnimateAction::SwingArm => {
                // If this is the case, we just hit the air. Poor air.
                // Touch devices send PlayerAuthInputPackets with MISSED_SWING, and then the animate packet.
                // This tends to happen 1-2 ticks after the auth input packet.
                let current_tick = session.ticks();
                let last_air_hit = session.last_air_hit_tick();

                if current_tick.saturating_sub(last_air_hit) < 3 {
                    return;
                }

                // Windows unfortunately sends the animate packet first, then the auth input packet with MISSED_SWING.
                // Often, these are sent in the same tick. In that case, the wait here ensures the auth input packet
                // is processed first. Other times, there is a 1-tick-delay, which would result in the swing packet
                // sent here. The BedrockAuthInputTranslator's MISSED_SWING case also accounts for that by checking
                // if a swing was sent a tick ago here.

                // We schedule this with a 0.5 tick delay to handle packet ordering between animate packets
                // and auth input packets. This matches Java Geyser's behavior.
                let delay_ms = (session.milliseconds_per_tick() * 0.5) as u64;
                session.schedule_in_event_loop(Duration::from_millis(delay_ms), |session| {
                    // Re-check conditions after the delay
                    // So, generally, a Java player can only do one *thing* at a time.
                    // If a player right-clicks, for example, then there's probably only one action associated with
                    // that right-click that will send a swing.
                    // The only exception I can think of to this, *maybe*, is a player dropping items
                    // Bedrock is a little funkier than this - it can send several arm animation packets in the
                    // same tick, notably with high levels of haste applied.
                    // Packet limiters do not like this and can crash the player.
                    // If arm animation ticks is 0, then we just sent an arm swing packet this tick.
                    // See https://github.com/GeyserMC/Geyser/issues/2875
                    if session.arm_animation_ticks() != 0
                        && (session.ticks().saturating_sub(session.last_air_hit_tick()) > 2)
                        && session.game_mode() != GameMode::Spectator.id() as u32
                    {
                        session.send_arm_swing();
                        session.activate_arm_animation_ticking();
                    }
                });

                tracing::trace!(
                    "Arm swing scheduled: tick={}, last_air_hit={}, arm_anim_ticks={}",
                    current_tick,
                    last_air_hit,
                    session.arm_animation_ticks()
                );
            }
            AnimateAction::WakeUp => {
                // Player is leaving a bed
                // Send ClientCommandPacket with LEAVE_BED action to Java server
                session.send_leave_bed();
                tracing::debug!(
                    "Player {} is waking up from bed",
                    crate::geyser::Geyser::instance().privacy_policy().detail(&session.username())
                );
            }
            AnimateAction::CriticalHit | AnimateAction::MagicCriticalHit => {
                // Critical hit animations are handled by the server
                // We don't need to forward these
            }
            AnimateAction::RowRight | AnimateAction::RowLeft => {
                // Boat rowing visual animations
                // The actual paddle input is handled via PlayerAuthInputPacket PADDLE_LEFT/PADDLE_RIGHT flags
                // which sets steering_left/steering_right on the session. The Java server calculates
                // boat movement from player input, so we don't need to forward these visual animations.
                tracing::trace!("Boat rowing animation: rowing_time={}", packet.rowing_time);
            }
            AnimateAction::NoAction => {
                // No action needed
            }
        }
    }
}
