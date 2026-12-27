//! Java set time translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSetTimeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSetTimeTranslator.java
//!
//! Handles time updates from the Java server by sending a SetTimePacket to the Bedrock client.
//!
//! Protocol 775 (26.1) rework: `ClientboundSetTimePacket` now carries a `Map<clockId,
//! ClockNetworkState>` (`clockUpdates`) instead of the old single `dayTime`/`tickDayTime` pair,
//! as part of Minecraft's client-side clock rework (arbitrary server-defined per-dimension
//! clocks, not just the day-night cycle). Geyser's own Java translator was updated for this in
//! upstream commit ee8e3d5c0, then extended by a later commit in this port's range: only the
//! current dimension's *default* clock (`JavaDimension.defaultClock()`, looked up in the
//! `minecraft:world_clock` registry to get its network/clock ID) is translated - or, if the
//! dimension declares no default clock at all, the registry's single clock if it only has one.
//! This is a deliberate limitation carried
//! over from upstream Java itself ("We only translate the dimension's default clock right now
//! (or, if only one clock exists, we translate that), which will work for vanilla, but probably
//! less so for custom dimensions") - not an interim/incomplete port on this side.

use geyserite_protocol_java::packets::clientbound::ClientboundSetTimePacket;

use crate::registry::java::JavaRegistries;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java time packets
///
/// Converts Java game time to Bedrock time format and sends a SetTimePacket for the current
/// dimension's default clock, if any.
pub struct JavaSetTimeTranslator;

impl PacketTranslator<ClientboundSetTimePacket> for JavaSetTimeTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetTimePacket) {
        session.world_cache().set_game_ticks(packet.game_time);

        // We only translate the dimension's default clock right now (or, if only one clock
        // exists, we translate that), which will work for vanilla, but probably less so for
        // custom dimensions. Nevertheless, this is the best effort we can do right now, and
        // better than just translating the overworld clock.
        let default_clock = session.dimension_default_clock();
        let registries = session.java_registries();
        let clocks = registries.registry(JavaRegistries::WORLD_CLOCK);
        let network_id = match &default_clock {
            Some(default_clock) => clocks.id(default_clock),
            None if clocks.len() == 1 => Some(0),
            // No registry has this one, but Java looks for it, and a server can send it
            None => Some(-1),
        };
        let Some(network_id) = network_id else {
            return;
        };

        let Some(state) = packet.clock_updates.get(&network_id) else {
            return;
        };

        tracing::debug!(
            "Setting time: default_clock={:?}, total_ticks={}, partial_tick={}, rate={}",
            default_clock,
            state.total_ticks,
            state.partial_tick,
            state.rate
        );

        session
            .world_cache()
            .set_time_ticks(session, state.total_ticks, state.partial_tick as f64);
        // We need to send a gamerule if this changed
        session.world_cache().set_clock_rate(session, state.rate);
    }
}
