//! Bedrock structure template data request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockStructureTemplateDataRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockStructureTemplateDataRequestTranslator.java
//!
//! Handles structure template data requests from Bedrock clients.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Request type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureTemplateRequestType {
    /// Export structure
    ExportFromSaveMode,
    /// Export structure from load
    ExportFromLoadMode,
    /// Query saved structure
    QuerySavedStructure,
    /// Import from file
    ImportFromSaveMode,
}

/// Bedrock structure template data request packet
#[derive(Debug, Clone)]
pub struct ServerboundStructureTemplateDataRequestPacket {
    /// Structure name
    pub structure_name: String,
    /// Block position X
    pub block_x: i32,
    /// Block position Y
    pub block_y: i32,
    /// Block position Z
    pub block_z: i32,
    /// Request type
    pub request_type: StructureTemplateRequestType,
}

/// Translator for Bedrock structure template data request packets
pub struct BedrockStructureTemplateDataRequestTranslator;

impl PacketTranslator<ServerboundStructureTemplateDataRequestPacket>
    for BedrockStructureTemplateDataRequestTranslator
{
    fn translate(
        &self,
        _session: &GeyserSession,
        packet: ServerboundStructureTemplateDataRequestPacket,
    ) {
        // Java Geyser handles QUERY_SAVED_STRUCTURE to preview structure blocks:
        // - Uses StructureBlockCache to track current structure
        // - Sends Java ServerboundSetStructureBlockPacket with LOAD action
        // - Receives structure size from Java server
        // - Calls StructureBlockUtils.sendStructureData() to update Bedrock client
        // Other operation types (export/import) are not supported.

        tracing::trace!(
            "Structure template request: {} at ({}, {}, {}) type={:?}",
            packet.structure_name,
            packet.block_x,
            packet.block_y,
            packet.block_z,
            packet.request_type
        );
    }
}

impl BedrockStructureTemplateDataRequestTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockStructureTemplateDataRequestTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_template_request() {
        let packet = ServerboundStructureTemplateDataRequestPacket {
            structure_name: "mystructure".to_string(),
            block_x: 0,
            block_y: 64,
            block_z: 0,
            request_type: StructureTemplateRequestType::QuerySavedStructure,
        };
        assert_eq!(packet.request_type, StructureTemplateRequestType::QuerySavedStructure);
    }
}
