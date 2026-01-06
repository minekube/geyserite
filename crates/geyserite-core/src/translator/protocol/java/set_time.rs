//! Java set time translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSetTimeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSetTimeTranslator.java
//!
//! Handles time updates from the Java server by sending a SetTimePacket
//! to the Bedrock client.

use bedrockrs_proto::v786::packets::SetTimePacket;
use bedrockrs_proto::v786::GamePackets;

use geyserite_protocol_java::packets::clientbound::ClientboundSetTimePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java time packets
///
/// Converts Java day time to Bedrock time format and sends a SetTimePacket.
pub struct JavaSetTimeTranslator;

impl PacketTranslator<ClientboundSetTimePacket> for JavaSetTimeTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetTimePacket) {
        // TODO: Store world ticks in world cache
        // session.set_world_ticks(packet.world_age);

        let time = packet.time_of_day;

        // https://minecraft.wiki/w/Day-night_cycle#24-hour_Minecraft_day
        // We use modulus to prevent an integer overflow
        // 24000 is the range of ticks that a Minecraft day can be
        // We multiply by 8 so all moon phases are visible
        let bedrock_time = (time.abs() % (24000 * 8)) as i32;

        let set_time_packet = SetTimePacket { time: bedrock_time };

        tracing::debug!(
            "Setting time: Java day_time={}, Bedrock time={}",
            time,
            bedrock_time
        );

        session.queue_upstream_packet(GamePackets::SetTime(set_time_packet));

        // TODO: Update daylight cycle gamerule if changed
        // if session.is_daylight_cycle() != (time >= 0) {
        //     session.set_daylight_cycle(time >= 0);
        // }
    }
}
