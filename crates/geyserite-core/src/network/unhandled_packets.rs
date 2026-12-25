//! What the log says about packets that nobody handles or that fail
//!
//! Ported from: org/geysermc/geyser/registry/PacketTranslatorRegistry.java

use geyserite_protocol_java::{ProtocolState, MINECRAFT_CODEC};

use crate::geyser::Geyser;
use crate::session::GeyserSession;
use crate::text::GeyserLocale;

/// A server can make every packet fail, which must not flood the log
const LOGGED_FAILURES_PER_SESSION: u32 = 5;

/// We know that nothing happens with these
const IGNORED_PACKETS: &[&str] = &[
    // We don't track the sizes of chunk batches
    "ClientboundChunkBatchStartPacket",
    "ClientboundDelimiterPacket",
    // Bedrock calculates the light on its own
    "ClientboundLightUpdatePacket",
    "ClientboundSetSimulationDistancePacket",
    "ClientboundPongResponsePacket",
    "ClientboundAddTransientBlockPacket",
    // Only for the crash reports of the Java client
    "ClientboundCustomReportDetailsPacket",
    "ClientboundDebugBlockValuePacket",
    "ClientboundDebugChunkValuePacket",
    "ClientboundDebugEntityValuePacket",
    "ClientboundDebugEventPacket",
    "ClientboundDebugSamplePacket",
    // These don't do anything on Java
    "ClientboundPlayerCombatEnterPacket",
    "ClientboundPlayerCombatEndPacket",
    // Only the text and the icon of the server list
    "ClientboundServerDataPacket",
    // Only the answer to a question that we never ask
    "ClientboundTagQueryPacket",
    // Bedrock has nothing like these
    "ClientboundTabListPacket",
    "ClientboundPostEffectsPacket",
    "ClientboundPlaceGhostRecipePacket",
    "ClientboundRecipeBookSettingsPacket",
    "ClientboundResetChatPacket",
    "ClientboundCommandSuggestionsPacket",
    "ClientboundCustomChatCompletionsPacket",
    "ClientboundDeleteChatPacket",
    "ClientboundTestInstanceBlockStatus",
    // Geyser doesn't handle these either
    "ClientboundResourcePackPopPacket",
    "ClientboundChunksBiomesPacket",
    "ClientboundGameTestHighlightPosPacket",
    "ClientboundHurtAnimationPacket",
    "ClientboundProjectilePowerPacket",
    // The client sends it all the time
    "ServerboundDiagnosticsPacket",
];

/// The class of a packet of the Java server
pub fn java_packet_name(state: ProtocolState, id: i32) -> Option<&'static str> {
    let name = MINECRAFT_CODEC.get_registry(state)?.get_clientbound_name(id)?;
    name.rsplit("::").next()
}

fn is_ignored(packet: &str) -> bool {
    IGNORED_PACKETS.contains(&packet)
}

/// Mentions a packet of the Java server that has no translator
pub fn log_unhandled_java(state: ProtocolState, id: i32) {
    match java_packet_name(state, id) {
        Some(name) if is_ignored(name) => {}
        name => tracing::debug!("Could not find packet for {} (0x{id:02X})", name.unwrap_or("an unknown type")),
    }
}

/// Mentions a packet of the client that has no translator
pub fn log_unhandled_bedrock(id: u32) {
    match bedrock_protocol_rs::codec::packet_name(id) {
        Some(name) if is_ignored(&format!("{name}Packet")) => {}
        name => tracing::debug!("Could not find packet for {} ({id})", name.unwrap_or("an unknown type")),
    }
}

/// Logs that a packet is lost, unless too many of the session were already
pub fn log_failure(session: &GeyserSession, packet: &str, error: &str) {
    let debug_mode = Geyser::try_instance().is_some_and(|geyser| geyser.config().debug_mode);
    if session.increment_translator_failures() <= LOGGED_FAILURES_PER_SESSION || debug_mode {
        let message =
            GeyserLocale::get_locale_string_log_args("geyser.network.translator.packet.failed", &[packet]);
        tracing::error!("{message} {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ignored_packet_exists() {
        let states = [ProtocolState::Status, ProtocolState::Configuration, ProtocolState::Game];
        let java: Vec<_> =
            states.iter().flat_map(|state| (0..256).filter_map(|id| java_packet_name(*state, id))).collect();
        for packet in IGNORED_PACKETS.iter().filter(|packet| packet.starts_with("Clientbound")) {
            assert!(java.contains(packet), "{packet}");
        }
        let diagnostics = (0..512).filter_map(bedrock_protocol_rs::codec::packet_name);
        assert_eq!(diagnostics.filter(|name| is_ignored(&format!("{name}Packet"))).count(), 1);
    }

    #[tokio::test]
    async fn a_session_counts_its_failures() {
        let session = GeyserSession::for_test().await;
        assert_eq!(session.increment_translator_failures(), 1);
        log_failure(&session, "ClientboundLoginPacket", "a reason");
        assert_eq!(session.increment_translator_failures(), 3);
    }
}
