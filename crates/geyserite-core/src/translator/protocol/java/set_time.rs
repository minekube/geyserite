//! Java set time translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSetTimeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSetTimeTranslator.java
//!
//! Handles time updates from the Java server by sending a SetTimePacket
//! to the Bedrock client.
//!
//! Protocol 775 (26.1) wire-format note: `ClientboundSetTimePacket` was rewritten upstream
//! (see `geyserite-protocol-java`'s `ClientboundSetTimePacket` doc) to replace the old single
//! `dayTime`/`tickDayTime` pair with a `Map<clockId, ClockNetworkState>` (`clockUpdates`), as
//! part of Minecraft's client-side clock rework (arbitrary server-defined clocks, not just the
//! day-night cycle). Geyser's own Java translator (`upstream/GeyserMC/Geyser`) has not been
//! updated for this yet - its pinned MCProtocolLib dependency still targets the pre-775 wire
//! format - so there is no upstream reference for the "real" clockId -> Bedrock-time mapping to
//! port. This translator is therefore an interim, best-effort adaptation (not a full port) that
//! preserves the old day-night-cycle behavior using whatever single clock entry the server
//! happens to send: `rate == 0.0` is treated as the wire-level analog of the old
//! `tickDayTime == false` (a clock that isn't advancing), matching `ClockNetworkState`'s
//! documented semantics. Revisit once Geyser's own clock-rework translator lands.

use bedrock_protocol_rs::packet::{SetTimePacket, GameRulesChangedPacket, GameRuleData, GameRuleValue};
use geyserite_protocol_java::packets::clientbound::ClientboundSetTimePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java time packets
///
/// Converts Java game time to Bedrock time format and sends a SetTimePacket.
pub struct JavaSetTimeTranslator;

impl PacketTranslator<ClientboundSetTimePacket> for JavaSetTimeTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetTimePacket) {
        // Store world ticks in world cache
        session.world_cache().set_world_ticks(packet.game_time);

        // Interim mapping (see module doc): use the first clock update present, if any,
        // falling back to `game_time` when the server sends no clock entries at all.
        let (time, daylight_cycle_enabled) = match packet.clock_updates.values().next() {
            Some(state) => (state.total_ticks, state.rate != 0.0),
            None => (packet.game_time, true),
        };

        // https://minecraft.wiki/w/Day-night_cycle#24-hour_Minecraft_day
        // We use modulus to prevent an integer overflow
        // 24000 is the range of ticks that a Minecraft day can be
        // We multiply by 8 so all moon phases are visible
        let bedrock_time = (time.abs() % (24000 * 8)) as i32;

        let set_time_packet = SetTimePacket::new(bedrock_time);

        tracing::debug!(
            "Setting time: Java time={}, Bedrock time={}",
            time,
            bedrock_time
        );

        session.send_packet(&set_time_packet);

        // Update daylight cycle gamerule if changed
        // Ported from: JavaSetTimeTranslator.java - session.setDaylightCycle(packet.isTickDayTime())
        // (pre-775 shape; see module doc for the interim 775 mapping)
        if session.world_cache().is_daylight_cycle() != daylight_cycle_enabled {
            session.world_cache().set_daylight_cycle(daylight_cycle_enabled);
            let gamerule_packet = GameRulesChangedPacket {
                game_rules: vec![GameRuleData {
                    name: "dodaylightcycle".to_string(),
                    editable: false,
                    value: GameRuleValue::Bool(daylight_cycle_enabled),
                }],
            };
            session.send_packet(&gamerule_packet);
            tracing::debug!("Daylight cycle changed to: {}", daylight_cycle_enabled);
        }
    }
}
