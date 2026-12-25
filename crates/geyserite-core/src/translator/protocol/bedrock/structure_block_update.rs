//! The screen of the structure block
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockStructureBlockUpdateTranslator.java

use bedrock_protocol_rs::packet::StructureBlockUpdatePacket;
use bedrock_protocol_rs::types::StructureBlockType;
use geyserite_protocol_java::packets::serverbound::{
    UpdateStructureBlockAction, UpdateStructureBlockMode,
};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::structure_block_utils::send_java_structure_packet;

pub struct BedrockStructureBlockUpdateTranslator;

impl PacketTranslator<StructureBlockUpdatePacket> for BedrockStructureBlockUpdateTranslator {
    fn translate(&self, session: &GeyserSession, packet: StructureBlockUpdatePacket) {
        let action = match packet.structure_type {
            StructureBlockType::Load if packet.powered => UpdateStructureBlockAction::LoadStructure,
            StructureBlockType::Save if packet.powered => UpdateStructureBlockAction::SaveStructure,
            _ => UpdateStructureBlockAction::UpdateData,
        };
        let mode = match packet.structure_type {
            StructureBlockType::Corner => UpdateStructureBlockMode::Corner,
            StructureBlockType::Data => UpdateStructureBlockMode::Data,
            StructureBlockType::Load => UpdateStructureBlockMode::Load,
            _ => UpdateStructureBlockMode::Save,
        };
        send_java_structure_packet(
            session,
            packet.block_position,
            packet.settings.size,
            mode,
            action,
            &packet.settings,
            packet.bounding_box_visible,
            packet.name,
        );
        session.structure_block_cache().write().clear();
    }
}
