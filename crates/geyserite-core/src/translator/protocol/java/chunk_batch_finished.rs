//! Java ChunkBatchFinished translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaChunkBatchFinishedTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaChunkBatchFinishedTranslator.java
//!
//! Responds to the server that a chunk batch was received.

use geyserite_protocol_java::packets::clientbound::ClientboundChunkBatchFinishedPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java chunk batch finished packets
///
/// Java answers here at once, which we do once the client has most of what was sent to it.
pub struct JavaChunkBatchFinishedTranslator;

impl PacketTranslator<ClientboundChunkBatchFinishedPacket> for JavaChunkBatchFinishedTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundChunkBatchFinishedPacket) {
        session.chunk_batch_finished(usize::try_from(packet.batch_size).unwrap_or(0));
    }
}
