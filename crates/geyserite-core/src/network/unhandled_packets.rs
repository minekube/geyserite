//! What the log says about packets that nobody handles or that fail
//!
//! Ported from: org/geysermc/geyser/registry/PacketTranslatorRegistry.java

use std::fmt::{self, Display, Write};

use geyserite_protocol_java::{ProtocolState, MINECRAFT_CODEC};

use crate::geyser::Geyser;
use crate::session::GeyserSession;
use crate::text::GeyserLocale;

/// A server can make every packet fail, which must not flood the log
const LOGGED_FAILURES_PER_SESSION: u32 = 5;

/// The most of a text that the log shows if a server decides what is in it
const LOGGED_BYTES: usize = 1024;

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

/// The start of a text for the log. The rest isn't even written: a packet with everything in it can have many
/// megabytes.
pub fn brief(text: impl Display) -> String {
    struct Start(String);
    impl Write for Start {
        fn write_str(&mut self, text: &str) -> fmt::Result {
            let left = LOGGED_BYTES - self.0.len();
            if text.len() <= left {
                self.0.push_str(text);
                return Ok(());
            }
            self.0.push_str(&text[..text.floor_char_boundary(left)]);
            Err(fmt::Error)
        }
    }
    let mut start = Start(String::new());
    if write!(start, "{text}").is_err() {
        start.0.push_str("...");
    }
    start.0
}

/// Logs that a packet is lost, unless too many of the session were already
pub fn log_failure(session: &GeyserSession, packet: &str, error: impl Display) {
    let debug_mode = Geyser::try_instance().is_some_and(|geyser| geyser.config().debug_mode);
    if session.increment_translator_failures() <= LOGGED_FAILURES_PER_SESSION || debug_mode {
        let message =
            GeyserLocale::get_locale_string_log_args("geyser.network.translator.packet.failed", &[packet]);
        tracing::error!("{message} {}", brief(error));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use geyserite_protocol_java::packet::RawPacket;
    use geyserite_protocol_java::packets::clientbound::ClientboundSystemChatPacket;

    use super::*;
    use crate::network::java_handler::JavaPacketHandler;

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

    #[test]
    fn long_texts_are_cut() {
        assert_eq!(brief("short"), "short");
        let long = "\u{20ac}".repeat(LOGGED_BYTES);
        let cut = brief(format_args!("a{long}"));
        assert!(cut.starts_with("a\u{20ac}") && cut.ends_with("\u{20ac}..."), "{cut}");
        assert!((LOGGED_BYTES - 3..=LOGGED_BYTES + 3).contains(&cut.len()));
        // Many short pieces, as from a list
        assert_eq!(brief(format_args!("{:?}", vec![1; 1_000_000])).len(), LOGGED_BYTES + 3);
    }

    /// Counts the bytes of the log
    #[derive(Clone, Default)]
    struct Log(Arc<AtomicUsize>);

    impl std::io::Write for Log {
        fn write(&mut self, line: &[u8]) -> std::io::Result<usize> {
            self.0.fetch_add(line.len(), Ordering::Relaxed);
            Ok(line.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn broken_texts_do_not_fill_the_log() {
        const NUMBERS: usize = 500_000;
        const INT_ARRAY: u8 = 11;
        let session = GeyserSession::shared_for_test().await;
        let handler = JavaPacketHandler::new(session.clone());
        // An array of numbers is no text. As text in the log, it had 2 MB for every packet.
        let mut data = vec![INT_ARRAY];
        data.extend((NUMBERS as u32).to_be_bytes());
        data.resize(data.len() + NUMBERS * 4 + 1, 0);
        let id = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap();
        let id = id.get_clientbound_id::<ClientboundSystemChatPacket>().unwrap();
        let packet = RawPacket::new(id, data.into());

        let log = Log::default();
        let writer = log.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::INFO)
            .with_writer(move || writer.clone())
            .finish();
        tracing::subscriber::with_default(subscriber, || (0..100).for_each(|_| handler.handle_packet(packet.clone())));
        let logged = log.0.load(Ordering::Relaxed);
        assert!((1..LOGGED_FAILURES_PER_SESSION as usize * 2 * LOGGED_BYTES).contains(&logged), "{logged} bytes");
        assert!(!session.is_closed());
        // All of them count, but only the first ones are in the log
        assert_eq!(session.increment_translator_failures(), 101);
    }

    #[tokio::test]
    async fn a_session_counts_its_failures() {
        let session = GeyserSession::for_test().await;
        assert_eq!(session.increment_translator_failures(), 1);
        log_failure(&session, "ClientboundLoginPacket", "a reason");
        assert_eq!(session.increment_translator_failures(), 3);
    }
}
