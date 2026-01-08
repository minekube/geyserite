//! Handles RequestPermissionsPacket from Bedrock clients
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockRequestPermissionsPacket.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockRequestPermissionsPacket.java
//!
//! Sent occasionally by a BDS client when opening the client side server settings menu.

use bedrock_protocol_rs::packet::RequestPermissionsPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct BedrockRequestPermissionsTranslator;

impl PacketTranslator<RequestPermissionsPacket> for BedrockRequestPermissionsTranslator {
    fn translate(&self, session: &GeyserSession, _packet: RequestPermissionsPacket) {
        session.send_adventure_settings();
    }
}
