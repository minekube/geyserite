//! Java set titles animation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/title/JavaSetTitlesAnimationTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/title/JavaSetTitlesAnimationTranslator.java
//!
//! Handles title animation timing (fade in, stay, fade out) on the Bedrock client.

use bedrockrs_proto::v786::packets::{SetTitlePacket, TitleType};
use bedrockrs_proto::v786::GamePackets;
use geyserite_protocol_java::packets::clientbound::ClientboundSetTitlesAnimationPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java titles animation packets
///
/// Sets the fade in, stay, and fade out times for titles on the Bedrock client.
/// Also stores the times in the world cache for potential later use.
pub struct JavaSetTitlesAnimationTranslator;

impl PacketTranslator<ClientboundSetTitlesAnimationPacket> for JavaSetTitlesAnimationTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetTitlesAnimationPacket) {
        let fade_in_time = packet.fade_in;
        let stay_time = packet.stay;
        let fade_out_time = packet.fade_out;

        // Store the title times in the world cache
        session.world_cache().set_title_times(fade_in_time, stay_time, fade_out_time);

        // Calculate tick rate multiplier
        // Bedrock runs at 20 TPS (50ms per tick), so we need to adjust for different server tick rates
        let ms_per_tick = session.milliseconds_per_tick();
        let tickrate_multiplier = (ms_per_tick / 50.0).round() as i32;
        let tickrate_multiplier = tickrate_multiplier.max(1);

        let title_packet = SetTitlePacket {
            title_type: TitleType::Times,
            title_text: String::new(),
            fade_in_time: fade_in_time * tickrate_multiplier,
            stay_time: stay_time * tickrate_multiplier,
            fade_out_time: fade_out_time * tickrate_multiplier,
            xuid: String::new(),
            platform_online_id: String::new(),
            filtered_title_text: String::new(),
        };

        session.queue_upstream_packet(GamePackets::SetTitle(title_packet));
    }
}
