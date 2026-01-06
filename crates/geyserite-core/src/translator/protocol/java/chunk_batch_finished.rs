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
/// The vanilla client uses a ChunkBatchSizeCalculator to calculate the desiredChunksPerTick,
/// but currently we just send an arbitrary value. The server clamps the value between 0.01 and 64.
pub struct JavaChunkBatchFinishedTranslator;

impl PacketTranslator<ClientboundChunkBatchFinishedPacket> for JavaChunkBatchFinishedTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundChunkBatchFinishedPacket) {
        tracing::debug!("Chunk batch finished, size={}", packet.batch_size);

        // Send acknowledgement to the Java server
        // Using a fixed value of 20 chunks per tick (same as Java Geyser)
        // TODO: Queue via downstream session event loop:
        // session.queue_downstream_action(|ds| async move {
        //     ds.send_chunk_batch_received(20.0).await;
        // });
        let _ = session; // Suppress unused warning until downstream sending is implemented
    }
}
