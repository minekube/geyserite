//! Java ticking step translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaTickingStepTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaTickingStepTranslator.java
//!
//! Handles step ticks updates from the Java server.
//! This is used when the world is frozen and the server sends
//! step tick commands (e.g., via /tick step).

use geyserite_protocol_java::packets::clientbound::ClientboundTickingStepPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java ticking step packets
///
/// Updates the session's step ticks count when the server sends
/// a ticking step command (used when world ticking is frozen).
pub struct JavaTickingStepTranslator;

impl PacketTranslator<ClientboundTickingStepPacket> for JavaTickingStepTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundTickingStepPacket) {
        session.set_step_ticks(packet.tick_steps);
    }
}
