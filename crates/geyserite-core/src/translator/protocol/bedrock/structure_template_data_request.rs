//! Shows the size of a structure while its structure block is open
//!
//! The client asks for it whenever the screen opens or the name of the structure changes. Java has
//! no such preview, but loading the structure makes the server send its size.
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockStructureTemplateDataRequestTranslator.java

use bedrock_protocol_rs::packet::StructureTemplateDataRequestPacket;
use bedrock_protocol_rs::types::{StructureTemplateRequestOperation, Vector3i};
use geyserite_protocol_java::packets::serverbound::{UpdateStructureBlockAction, UpdateStructureBlockMode};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::structure_block_utils::{
    calculate_offset, send_empty_structure_data, send_java_structure_packet, send_structure_data,
};

pub struct BedrockStructureTemplateDataRequestTranslator;

impl PacketTranslator<StructureTemplateDataRequestPacket> for BedrockStructureTemplateDataRequestTranslator {
    fn translate(&self, session: &GeyserSession, packet: StructureTemplateDataRequestPacket) {
        // Structures can't be exported or imported
        if packet.operation != StructureTemplateRequestOperation::QuerySavedStructure {
            send_empty_structure_data(session);
            return;
        }

        let settings = &packet.settings;
        let Vector3i { x, y, z } = settings.size;
        let current = session.structure_block_cache().read().current_structure_name().map(String::from);
        // Loading a structure whose size is known would place it
        if (x, y, z) != (0, 0, 0) && current.as_ref().is_none_or(|current| *current == packet.name) {
            if current.is_none() {
                let offset = calculate_offset(settings.rotation, settings.mirror, x, z);
                let mut cache = session.structure_block_cache().write();
                cache.set_bedrock_offset(Some(offset));
                cache.set_current_structure_name(Some(packet.name.clone()));
            }
            send_structure_data(session, (x, y, z), &packet.name);
            return;
        }

        // The block entity translator waits for the answer
        let position = packet.position;
        session
            .structure_block_cache()
            .write()
            .set_current_structure_block(Some((position.x, position.y, position.z)));
        send_java_structure_packet(
            session,
            position,
            UpdateStructureBlockMode::Load,
            UpdateStructureBlockAction::LoadStructure,
            settings,
            true,
            packet.name,
        );
    }
}
