//! Asks for the size of a saved structure
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockStructureTemplateDataRequestTranslator.java

use bedrock_protocol_rs::packet::StructureTemplateDataRequestPacket;
use bedrock_protocol_rs::types::{StructureTemplateRequestOperation, Vector3i};
use geyserite_protocol_java::packets::serverbound::{
    UpdateStructureBlockAction, UpdateStructureBlockMode,
};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::structure_block_utils::{
    calculate_offset, send_empty_structure_data, send_java_structure_packet, send_structure_data,
};

pub struct BedrockStructureTemplateDataRequestTranslator;

impl PacketTranslator<StructureTemplateDataRequestPacket>
    for BedrockStructureTemplateDataRequestTranslator
{
    fn translate(&self, session: &GeyserSession, packet: StructureTemplateDataRequestPacket) {
        if packet.operation != StructureTemplateRequestOperation::QuerySavedStructure {
            // We do not support exporting/importing structures
            send_empty_structure_data(session);
            return;
        }

        // If we send a load packet to the Java server when the structure size is known, it would
        // place the structure.
        let settings = packet.settings;
        let size = settings.size;
        if size != Vector3i::zero() {
            let mut cache = session.structure_block_cache().write();
            let current = cache.current_structure_name().map(str::to_string);
            if current.is_none() {
                // Opening a structure block that has a size, but wasn't saved by us yet
                let offset = calculate_offset(settings.rotation, settings.mirror, size.x, size.z);
                cache.set_bedrock_offset(Some(offset));
                cache.set_current_structure_name(Some(packet.name.clone()));
            }
            drop(cache);
            // An update of the same structure doesn't bother us
            if current.is_none_or(|current| current == packet.name) {
                send_structure_data(session, size, &packet.name);
                return;
            }
        }

        // Request a "structure load" from the Java server, so it sends us the structure's size.
        // The translator of the block entity data waits for it.
        let position = packet.position;
        session
            .structure_block_cache()
            .write()
            .set_current_structure_block(Some((position.x, position.y, position.z)));
        send_java_structure_packet(
            session,
            position,
            Vector3i::zero(),
            UpdateStructureBlockMode::Load,
            UpdateStructureBlockAction::LoadStructure,
            &settings,
            true,
            packet.name,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::protocol::java::block_entity_data::handle_structure_block;
    use crate::util::nbt_map::Compound;
    use bedrock_protocol_rs::packet::StructureTemplateDataResponsePacket;
    use bedrock_protocol_rs::types::StructureMirror;
    use geyserite_protocol_java::packets::serverbound::ServerboundSetStructureBlockPacket;
    use nbtx::Value;

    fn request(name: &str, size: Vector3i) -> StructureTemplateDataRequestPacket {
        let mut packet = StructureTemplateDataRequestPacket {
            name: name.to_string(),
            position: Vector3i::new(1, 2, 3),
            operation: StructureTemplateRequestOperation::QuerySavedStructure,
            ..Default::default()
        };
        packet.settings.size = size;
        packet.settings.mirror = StructureMirror::X;
        packet
    }

    fn size_of(packet: &StructureTemplateDataResponsePacket) -> Value {
        let tag: Value = nbtx::from_net_bytes(&mut packet.tag.as_slice()).unwrap();
        tag.as_compound().unwrap()["size"].clone()
    }

    #[tokio::test]
    async fn the_server_tells_the_size_of_an_unknown_structure() {
        let session = GeyserSession::for_test().await;
        session.set_game_mode(1);
        let translate = |packet| {
            BedrockStructureTemplateDataRequestTranslator.translate(&session, packet);
            session.take_sent::<StructureTemplateDataResponsePacket>()
        };

        assert!(translate(request("house", Vector3i::zero())).is_empty());
        let sent = std::mem::take(&mut *session.sent_java_packets.lock());
        assert_eq!(sent[0].0, ServerboundSetStructureBlockPacket::PACKET_ID);

        // The server answers with the block entity
        let nbt = Compound::from([
            ("mode".to_string(), Value::String("LOAD".to_string())),
            ("name".to_string(), Value::String("house".to_string())),
            ("mirror".to_string(), Value::String("FRONT_BACK".to_string())),
            ("sizeX".to_string(), Value::Int(5)),
            ("sizeY".to_string(), Value::Int(6)),
            ("sizeZ".to_string(), Value::Int(-7)),
        ]);
        handle_structure_block(&session, (1, 2, 3), &nbt);
        let sent = session.take_sent::<StructureTemplateDataResponsePacket>();
        let size = Value::List(vec![Value::Int(5), Value::Int(6), Value::Int(7)]);
        assert_eq!((sent[0].name.as_str(), size_of(&sent[0])), ("house", size));
        let offset = session.structure_block_cache().read().bedrock_offset();
        assert_eq!(offset, Some((-4, 0, 0)));

        // Now the size is known, and another load would place the structure
        assert_eq!(translate(request("house", Vector3i::new(5, 6, 7))).len(), 1);
        assert!(session.sent_java_packets.lock().is_empty());
        // Another structure has another size
        assert!(translate(request("tower", Vector3i::new(5, 6, 7))).is_empty());
        assert_eq!(session.sent_java_packets.lock().len(), 1);
    }

    #[tokio::test]
    async fn structures_can_not_be_exported() {
        let session = GeyserSession::for_test().await;
        let mut packet = request("house", Vector3i::zero());
        packet.operation = StructureTemplateRequestOperation::ExportFromSavedMode;
        BedrockStructureTemplateDataRequestTranslator.translate(&session, packet);
        assert!(!session.take_sent::<StructureTemplateDataResponsePacket>()[0].save);
        assert!(session.sent_java_packets.lock().is_empty());
    }
}
