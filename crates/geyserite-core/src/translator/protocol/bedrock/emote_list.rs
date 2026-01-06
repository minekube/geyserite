//! Bedrock emote list translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockEmoteListTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockEmoteListTranslator.java
//!
//! Handles the emote list packet sent by the Bedrock client containing
//! available emote IDs.

use bedrockrs_proto::v786::packets::EmoteListPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Bedrock emote list packets
///
/// The Bedrock client sends a list of emote piece IDs that it has available.
/// We store these for later use when the player uses an emote.
pub struct BedrockEmoteListTranslator;

impl PacketTranslator<EmoteListPacket> for BedrockEmoteListTranslator {
    fn translate(&self, session: &GeyserSession, packet: EmoteListPacket) {
        session.refresh_emotes(packet.emote_piece_ids);
    }
}
