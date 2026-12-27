//! The player changes a setting of a resource pack
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundPackSettingChangePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerboundPackSettingChangePacket.java

use crate::types::ProtocolError;
use crate::wire::prelude::*;

#[derive(Debug, Clone, PartialEq, Wire)]
#[tag(VarUint)]
pub enum PackSettingValue {
    #[id(0)]
    Float(f32),
    #[id(1)]
    Boolean(bool),
    #[id(2)]
    String(String),
    /// Since 2193
    #[id(3)]
    Strings(Vec<String>),
}

impl Default for PackSettingValue {
    fn default() -> Self {
        Self::Boolean(false)
    }
}

/// At most 128 bytes since 2193
struct SettingName;
impl crate::wire::Codec<String> for SettingName {
    fn write(name: &String, buf: &mut bytes::BytesMut, version: i32) -> Result<(), ProtocolError> {
        name.write(buf, version)
    }
    fn read(buf: &mut bytes::Bytes, version: i32) -> Result<String, ProtocolError> {
        if version >= 2193 {
            crate::wire::MaxString::<128>::read(buf, version)
        } else {
            String::read(buf, version)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 329, internal = true)]
pub struct ServerboundPackSettingChangePacket {
    pub pack_id: uuid::Uuid,
    #[wire(SettingName)]
    pub pack_setting_name: String,
    pub pack_setting_value: PackSettingValue,
}
