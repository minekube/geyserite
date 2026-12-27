//! The height and the generator of the dimensions, sent before the client joins the world
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/DimensionDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/DimensionDataPacket.java

use bytes::{Bytes, BytesMut};

use crate::types::ProtocolResult;
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DimensionDefinition {
    pub id: String,
    pub maximum_height: i32,
    pub minimum_height: i32,
    pub generator_type: i32,
    /// Since 975
    pub dimension_type: i32,
    /// The resource pack that defines the dimension, since 2168
    pub pack_id: uuid::Uuid,
    /// Since 2193
    pub default_biome: String,
    // Since 2225
    pub cloud_height: i32,
    pub render_clouds: bool,
}

impl Wire for DimensionDefinition {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        self.id.write(buf, version)?;
        if version >= 2193 {
            self.minimum_height.write(buf, version)?;
            self.maximum_height.wrapping_sub(self.minimum_height).write(buf, version)?;
        } else {
            self.maximum_height.write(buf, version)?;
            self.minimum_height.write(buf, version)?;
        }
        self.generator_type.write(buf, version)?;
        if version >= 975 {
            self.dimension_type.write(buf, version)?;
        }
        if version >= 2168 {
            self.pack_id.write(buf, version)?;
        }
        if version >= 2193 {
            self.default_biome.write(buf, version)?;
        }
        if version >= 2225 {
            self.cloud_height.write(buf, version)?;
            self.render_clouds.write(buf, version)?;
        }
        Ok(())
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let id = Wire::read(buf, version)?;
        let (first, second) = (i32::read(buf, version)?, i32::read(buf, version)?);
        let (maximum_height, minimum_height) =
            if version >= 2193 { (first.wrapping_add(second), first) } else { (first, second) };
        let mut definition = Self {
            id,
            maximum_height,
            minimum_height,
            generator_type: Wire::read(buf, version)?,
            ..Default::default()
        };
        if version >= 975 {
            definition.dimension_type = Wire::read(buf, version)?;
        }
        if version >= 2168 {
            definition.pack_id = Wire::read(buf, version)?;
        }
        if version >= 2193 {
            definition.default_biome = Wire::read(buf, version)?;
        }
        if version >= 2225 {
            definition.cloud_height = Wire::read(buf, version)?;
            definition.render_clouds = Wire::read(buf, version)?;
        }
        Ok(definition)
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 180, internal = true)]
pub struct DimensionDataPacket {
    pub definitions: Vec<DimensionDefinition>,
}
