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
}
