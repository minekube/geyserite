//! Base packet translator trait
//!
//! Ported from: org/geysermc/geyser/translator/protocol/PacketTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/PacketTranslator.java

use crate::session::GeyserSession;

/// Base trait for packet translators
///
/// All packet translators implement this trait to convert packets between
/// Bedrock and Java protocols.
pub trait PacketTranslator<T>: Send + Sync {
    /// Translate a packet and handle it in the session
    ///
    /// # Arguments
    /// * `session` - The Geyser session handling this packet
    /// * `packet` - The packet to translate
    fn translate(&self, session: &mut GeyserSession, packet: &T);

    /// Determines if this packet should be handled in the session's event loop.
    ///
    /// This should generally be true - only when the packet has to be executed
    /// immediately should it be false.
    ///
    /// Note: This method is only used for bedrock packets. Java packets have a more
    /// sophisticated system through MCProtocolLib.
    ///
    /// Default implementation returns true.
    fn should_execute_in_event_loop(&self) -> bool {
        true
    }
}
