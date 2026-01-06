//! Java clear titles translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/title/JavaClearTitlesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/title/JavaClearTitlesTranslator.java
//!
//! Handles clearing titles on the Bedrock client when requested by the Java server.

use bedrockrs_proto::v786::packets::{SetTitlePacket, TitleType};
use bedrockrs_proto::v786::GamePackets;
use geyserite_protocol_java::packets::clientbound::ClientboundClearTitlesPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java clear titles packets
///
/// Sends a SetTitlePacket with Type.Clear to the Bedrock client.
/// If reset_times is true, also resets the title timing to defaults.
pub struct JavaClearTitlesTranslator;

impl PacketTranslator<ClientboundClearTitlesPacket> for JavaClearTitlesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundClearTitlesPacket) {
        // Send clear title packet
        let title_packet = SetTitlePacket {
            title_type: TitleType::Clear,
            title_text: String::new(),
            fade_in_time: 0,
            stay_time: 0,
            fade_out_time: 0,
            xuid: String::new(),
            platform_online_id: String::new(),
            filtered_title_text: String::new(),
        };

        session.queue_upstream_packet(GamePackets::SetTitle(title_packet));

        // If reset is true, reset the title timing to defaults
        if packet.reset {
            session.world_cache().reset_title_times();
            // Send the reset times to the client
            send_title_times(session);
        }
    }
}

/// Helper to send title times packet
fn send_title_times(session: &GeyserSession) {
    let world_cache = session.world_cache();
    let fade_in = world_cache.true_title_fade_in_time();
    let stay = world_cache.true_title_stay_time();
    let fade_out = world_cache.true_title_fade_out_time();

    // Calculate tick rate multiplier (Bedrock runs at 20 TPS = 50ms per tick)
    let ms_per_tick = session.milliseconds_per_tick();
    let tickrate_multiplier = (ms_per_tick / 50.0).round() as i32;
    let tickrate_multiplier = tickrate_multiplier.max(1);

    let times_packet = SetTitlePacket {
        title_type: TitleType::Times,
        title_text: String::new(),
        fade_in_time: fade_in * tickrate_multiplier,
        stay_time: stay * tickrate_multiplier,
        fade_out_time: fade_out * tickrate_multiplier,
        xuid: String::new(),
        platform_online_id: String::new(),
        filtered_title_text: String::new(),
    };

    session.queue_upstream_packet(GamePackets::SetTitle(times_packet));
}
