//! Java set time translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSetTimeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSetTimeTranslator.java
//!
//! Handles time updates from the Java server by sending a SetTimePacket
//! to the Bedrock client.

use bedrock_protocol_rs::packet::{SetTimePacket, GameRulesChangedPacket, GameRuleData, GameRuleValue};
use geyserite_protocol_java::packets::clientbound::ClientboundSetTimePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java time packets
///
/// Converts Java day time to Bedrock time format and sends a SetTimePacket.
pub struct JavaSetTimeTranslator;

impl PacketTranslator<ClientboundSetTimePacket> for JavaSetTimeTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetTimePacket) {
        // Store world ticks in world cache
        session.world_cache().set_world_ticks(packet.world_age);

        let time = packet.time_of_day;

        // https://minecraft.wiki/w/Day-night_cycle#24-hour_Minecraft_day
        // We use modulus to prevent an integer overflow
        // 24000 is the range of ticks that a Minecraft day can be
        // We multiply by 8 so all moon phases are visible
        let bedrock_time = (time.abs() % (24000 * 8)) as i32;

        let set_time_packet = SetTimePacket::new(bedrock_time);

        tracing::debug!(
            "Setting time: Java day_time={}, Bedrock time={}",
            time,
            bedrock_time
        );

        session.send_packet(&set_time_packet);

        // Update daylight cycle gamerule if changed
        // Negative time values indicate the daylight cycle is disabled
        // Ported from: JavaSetTimeTranslator.java - session.setDaylightCycle(packet.isTickDayTime())
        let daylight_cycle_enabled = time >= 0;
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
