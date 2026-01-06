//! Bedrock chunk radius request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockRequestChunkRadiusTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockRequestChunkRadiusTranslator.java
//!
//! Handles when the Bedrock client updates its desired render distance.

// TODO: Migrate to bedrock_protocol_rs::packet::RequestChunkRadiusPacket
// once GamePackets is updated to use the new type
use bedrockrs_proto::v786::packets::RequestChunkRadiusPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Bedrock chunk radius requests
///
/// Sent when the client updates its desired render distance.
pub struct BedrockRequestChunkRadiusTranslator;

impl PacketTranslator<RequestChunkRadiusPacket> for BedrockRequestChunkRadiusTranslator {
    fn translate(&self, session: &GeyserSession, packet: RequestChunkRadiusPacket) {
        session.set_client_render_distance(packet.chunk_radius);

        if session.is_logged_in() {
            session.send_java_client_settings();
        }
    }
}
