//! Java ticking state translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaTickingStateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaTickingStateTranslator.java
//!
//! Handles tick rate and frozen state updates from the Java server.
//! This is used for the /tick command in Minecraft 1.20.3+.

use geyserite_protocol_java::packets::clientbound::ClientboundTickingStatePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java ticking state packets
///
/// Updates the session's tick rate and frozen state when the server
/// changes them (e.g., via the /tick command).
pub struct JavaTickingStateTranslator;

impl PacketTranslator<ClientboundTickingStatePacket> for JavaTickingStateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundTickingStatePacket) {
        session.update_ticking_state(packet.tick_rate, packet.is_frozen);
    }
}
