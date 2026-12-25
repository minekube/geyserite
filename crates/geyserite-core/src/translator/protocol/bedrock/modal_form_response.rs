//! Bedrock modal form response translator
//!
//! Java handles these in `UpstreamPacketHandler.handle(ModalFormResponsePacket)`.
//!
//! Ported from: org/geysermc/geyser/network/bedrock/UpstreamPacketHandler.java

use bedrock_protocol_rs::packet::ModalFormResponsePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct BedrockModalFormResponseTranslator;

impl PacketTranslator<ModalFormResponsePacket> for BedrockModalFormResponseTranslator {
    fn translate(&self, session: &GeyserSession, packet: ModalFormResponsePacket) {
        session.form_cache().handle_response(session, &packet);
    }
}
