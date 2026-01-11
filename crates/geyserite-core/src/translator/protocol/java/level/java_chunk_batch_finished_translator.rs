//! Java chunk batch finished translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaChunkBatchFinishedTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaChunkBatchFinishedTranslator.java

use crate::session::GeyserSession;
use crate::translator::protocol::PacketTranslator;
use geyserite_protocol_java::packets::clientbound::JavaChunkBatchFinishedPacket;

/// Java chunk batch finished translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaChunkBatchFinishedTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaChunkBatchFinishedTranslator.java
pub struct JavaChunkBatchFinishedTranslator;

impl PacketTranslator<JavaChunkBatchFinishedPacket> for JavaChunkBatchFinishedTranslator {
    fn translate(&self, session: &mut GeyserSession, packet: &JavaChunkBatchFinishedPacket) {
        session.send_java_chunk_batch_received(packet.batch_size);
    }
}
