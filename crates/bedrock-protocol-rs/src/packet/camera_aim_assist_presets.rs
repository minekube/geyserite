//! What the aim assist of the camera helps with
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraAimAssistPresetsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CameraAimAssistPresetsPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum CameraAimAssistOperation {
        Set = 0,
        AddToExisting = 1,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraAimAssistPriority {
    pub name: String,
    #[wire(I32Le)]
    pub priority: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraAimAssistItemSettings {
    pub item_id: String,
    pub category: String,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraAimAssistCategory {
    pub name: String,
    pub entity_priorities: Vec<CameraAimAssistPriority>,
    pub block_priorities: Vec<CameraAimAssistPriority>,
    pub block_tag_priorities: Vec<CameraAimAssistPriority>,
    pub entity_type_families_priorities: Vec<CameraAimAssistPriority>,
    #[wire(Opt<I32Le>)]
    pub entity_default_priorities: Option<i32>,
    #[wire(Opt<I32Le>)]
    pub block_default_priorities: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraAimAssistPresetDefinition {
    pub identifier: String,
    pub block_exclusion_list: Vec<String>,
    pub entity_exclusion_list: Vec<String>,
    pub block_tag_exclusion_list: Vec<String>,
    pub entity_type_families_exclusion_list: Vec<String>,
    pub liquid_targeting_list: Vec<String>,
    pub item_settings: Vec<CameraAimAssistItemSettings>,
    pub default_item_settings: Option<String>,
    pub hand_settings: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 320, internal = true)]
pub struct CameraAimAssistPresetsPacket {
    pub category_definitions: Vec<CameraAimAssistCategory>,
    pub presets: Vec<CameraAimAssistPresetDefinition>,
    #[wire(U8)]
    pub operation: CameraAimAssistOperation,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn has_the_bytes_of_cloudburst() {
        let packet = CameraAimAssistPresetsPacket {
            category_definitions: vec![CameraAimAssistCategory {
                name: "c".into(),
                entity_type_families_priorities: vec![CameraAimAssistPriority { name: "f".into(), priority: 2 }],
                block_default_priorities: Some(3),
                ..Default::default()
            }],
            presets: vec![CameraAimAssistPresetDefinition {
                identifier: "p".into(),
                entity_type_families_exclusion_list: vec!["x".into()],
                hand_settings: Some("h".into()),
                ..Default::default()
            }],
            operation: CameraAimAssistOperation::AddToExisting,
        };
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2169).unwrap();
        assert_eq!(
            &buf[..],
            [
                &[1, 1, b'c', 0, 0, 0, 1, 1, b'f', 2, 0, 0, 0, 0, 1, 3, 0, 0, 0][..],
                &[1, 1, b'p', 0, 0, 0, 1, 1, b'x', 0, 0, 0, 1, 1, b'h', 1],
            ]
            .concat()
        );
        assert_eq!(CameraAimAssistPresetsPacket::deserialize(&mut buf.freeze(), 2169).unwrap(), packet);
    }
}
