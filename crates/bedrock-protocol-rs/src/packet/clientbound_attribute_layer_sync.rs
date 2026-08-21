//! Attribute-layer environment synchronization.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundAttributeLayerSyncPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundAttributeLayerSyncPacket.java

use std::any::Any;

use bytes::{Buf, BufMut, Bytes, BytesMut};

use super::{BedrockPacket, BedrockPacketType, CameraEase, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

#[derive(Debug, Clone, PartialEq)]
pub enum AttributeLayerSyncPayload {
    UpdateAttributeLayers(Vec<AttributeLayerData>),
    UpdateAttributeLayerSettings(UpdateAttributeLayerSettingsData),
    UpdateEnvironmentAttributes(UpdateEnvironmentAttributesData),
    RemoveEnvironmentAttributes(RemoveEnvironmentAttributesData),
}

#[derive(Debug, Clone, PartialEq)]
pub struct AttributeLayerData {
    pub layer_name: String,
    /// Added in v1001.
    pub noise_name: Option<String>,
    pub dimension: i32,
    pub settings: AttributeLayerSettings,
    pub attributes: Vec<EnvironmentAttributeData>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AttributeLayerSettings {
    pub priority: i32,
    pub weight: AttributeLayerWeight,
    pub enabled: bool,
    pub transitions_paused: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AttributeLayerWeight {
    Float(f32),
    /// Deprecated and rejected by the v975+ serializer.
    String(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct UpdateAttributeLayerSettingsData {
    pub layer_name: String,
    pub dimension: i32,
    pub settings: AttributeLayerSettings,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UpdateEnvironmentAttributesData {
    pub layer_name: String,
    pub dimension: i32,
    pub attributes: Vec<EnvironmentAttributeData>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveEnvironmentAttributesData {
    pub layer_name: String,
    pub dimension: i32,
    pub attributes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvironmentAttributeData {
    pub attribute_name: String,
    pub from: Option<LayerAttributeData>,
    pub attribute: LayerAttributeData,
    pub to: Option<LayerAttributeData>,
    pub current_transition_ticks: i32,
    pub total_transition_ticks: i32,
    pub easing: CameraEase,
    /// Added in v1001.
    pub local_transition_ticks: i32,
    /// Added in v1001.
    pub noise_transition: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LayerAttributeData {
    Bool(BoolAttributeData),
    Float(FloatAttributeData),
    Color(ColorAttributeData),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoolAttributeData {
    pub value: bool,
    pub operation: BoolAttributeOperation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoolAttributeOperation {
    Override,
    AlphaBlend,
    And,
    Nand,
    Or,
    Nor,
    Xor,
    Xnor,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FloatAttributeData {
    pub value: f32,
    pub operation: FloatAttributeOperation,
    pub constraint_min: Option<f32>,
    pub constraint_max: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatAttributeOperation {
    Override,
    AlphaBlend,
    Add,
    Subtract,
    Multiply,
    Minimum,
    Maximum,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColorAttributeData {
    pub value: Color255Rgba,
    pub operation: ColorAttributeOperation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Color255Rgba {
    String(String),
    Array([i32; 4]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorAttributeOperation {
    Override,
    AlphaBlend,
    Add,
    Subtract,
    Multiply,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClientboundAttributeLayerSyncPacket {
    pub data: Option<AttributeLayerSyncPayload>,
}

impl BedrockPacket for ClientboundAttributeLayerSyncPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ClientboundAttributeLayerSync
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for ClientboundAttributeLayerSyncPacket {
    fn packet_id() -> u32 {
        345
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        let data = self.data.as_ref().ok_or_else(|| {
            ProtocolError::SerializeError("attribute layer sync payload is missing".into())
        })?;
        match data {
            AttributeLayerSyncPayload::UpdateAttributeLayers(layers) => {
                buf.write_unsigned_var_int(0);
                write_array(buf, layers, |buf, layer| write_layer(buf, layer, version))?;
            }
            AttributeLayerSyncPayload::UpdateAttributeLayerSettings(data) => {
                buf.write_unsigned_var_int(1);
                buf.write_string(&data.layer_name);
                buf.write_var_int(data.dimension);
                write_settings(buf, &data.settings, version)?;
            }
            AttributeLayerSyncPayload::UpdateEnvironmentAttributes(data) => {
                buf.write_unsigned_var_int(2);
                buf.write_string(&data.layer_name);
                buf.write_var_int(data.dimension);
                write_array(buf, &data.attributes, |buf, attribute| {
                    write_environment_attribute(buf, attribute, version)
                })?;
            }
            AttributeLayerSyncPayload::RemoveEnvironmentAttributes(data) => {
                buf.write_unsigned_var_int(3);
                buf.write_string(&data.layer_name);
                buf.write_var_int(data.dimension);
                write_array(buf, &data.attributes, |buf, attribute| {
                    buf.write_string(attribute);
                    Ok(())
                })?;
            }
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let data = match buf.read_unsigned_var_int()? {
            0 => AttributeLayerSyncPayload::UpdateAttributeLayers(read_array(buf, 512, |buf| {
                read_layer(buf, version)
            })?),
            1 => AttributeLayerSyncPayload::UpdateAttributeLayerSettings(
                UpdateAttributeLayerSettingsData {
                    layer_name: read_limited_string(buf, 128)?,
                    dimension: buf.read_var_int()?,
                    settings: read_settings(buf, version)?,
                },
            ),
            2 => AttributeLayerSyncPayload::UpdateEnvironmentAttributes(
                UpdateEnvironmentAttributesData {
                    layer_name: read_limited_string(buf, 128)?,
                    dimension: buf.read_var_int()?,
                    attributes: read_array(buf, 1024, |buf| {
                        read_environment_attribute(buf, version)
                    })?,
                },
            ),
            3 => AttributeLayerSyncPayload::RemoveEnvironmentAttributes(
                RemoveEnvironmentAttributesData {
                    layer_name: read_limited_string(buf, 128)?,
                    dimension: buf.read_var_int()?,
                    attributes: read_array(buf, 1024, |buf| buf.read_string())?,
                },
            ),
            value => return Err(ProtocolError::InvalidEnumValue(value as i32)),
        };
        Ok(Self { data: Some(data) })
    }
}

fn write_layer(
    buf: &mut BytesMut,
    layer: &AttributeLayerData,
    version: i32,
) -> Result<(), ProtocolError> {
    buf.write_string(&layer.layer_name);
    if version >= 1001 {
        write_optional(buf, layer.noise_name.as_ref(), |buf, noise| {
            buf.write_string(noise);
            Ok(())
        })?;
    }
    buf.write_var_int(layer.dimension);
    write_settings(buf, &layer.settings, version)?;
    write_array(buf, &layer.attributes, |buf, attribute| {
        write_environment_attribute(buf, attribute, version)
    })
}

fn read_layer(buf: &mut Bytes, version: i32) -> Result<AttributeLayerData, ProtocolError> {
    let layer_name = read_limited_string(buf, 128)?;
    let noise_name = if version >= 1001 {
        read_optional(buf, |buf| buf.read_string())?
    } else {
        None
    };
    let dimension = buf.read_var_int()?;
    let settings = read_settings(buf, version)?;
    let attributes = read_array(buf, 1024, |buf| {
        read_environment_attribute(buf, version)
    })?;
    Ok(AttributeLayerData {
        layer_name,
        noise_name,
        dimension,
        settings,
        attributes,
    })
}

fn write_settings(
    buf: &mut BytesMut,
    settings: &AttributeLayerSettings,
    version: i32,
) -> Result<(), ProtocolError> {
    buf.put_i32_le(settings.priority);
    match (&settings.weight, version >= 975) {
        (AttributeLayerWeight::Float(value), true) => buf.put_f32_le(*value),
        (AttributeLayerWeight::String(_), true) => {
            return Err(ProtocolError::SerializeError(
                "v975 attribute layer weight must be a float".into(),
            ));
        }
        (AttributeLayerWeight::Float(value), false) => {
            buf.write_unsigned_var_int(0);
            buf.put_f32_le(*value);
        }
        (AttributeLayerWeight::String(value), false) => {
            buf.write_unsigned_var_int(1);
            buf.write_string(value);
        }
    }
    buf.write_bool(settings.enabled);
    buf.write_bool(settings.transitions_paused);
    Ok(())
}

fn read_settings(
    buf: &mut Bytes,
    version: i32,
) -> Result<AttributeLayerSettings, ProtocolError> {
    let priority = read_i32(buf)?;
    let weight = if version >= 975 {
        AttributeLayerWeight::Float(read_f32(buf)?)
    } else {
        match buf.read_unsigned_var_int()? {
            0 => AttributeLayerWeight::Float(read_f32(buf)?),
            1 => AttributeLayerWeight::String(buf.read_string()?),
            value => return Err(ProtocolError::InvalidEnumValue(value as i32)),
        }
    };
    Ok(AttributeLayerSettings {
        priority,
        weight,
        enabled: buf.read_bool()?,
        transitions_paused: buf.read_bool()?,
    })
}

fn write_environment_attribute(
    buf: &mut BytesMut,
    environment: &EnvironmentAttributeData,
    version: i32,
) -> Result<(), ProtocolError> {
    buf.write_string(&environment.attribute_name);
    write_optional(buf, environment.from.as_ref(), write_attribute)?;
    write_attribute(buf, &environment.attribute)?;
    write_optional(buf, environment.to.as_ref(), write_attribute)?;
    buf.put_i32_le(environment.current_transition_ticks);
    buf.put_i32_le(environment.total_transition_ticks);
    buf.write_string(environment.easing.serialize_name());
    if version >= 1001 {
        buf.put_i32_le(environment.local_transition_ticks);
        buf.write_bool(environment.noise_transition);
    }
    Ok(())
}

fn read_environment_attribute(
    buf: &mut Bytes,
    version: i32,
) -> Result<EnvironmentAttributeData, ProtocolError> {
    let attribute_name = read_limited_string(buf, 128)?;
    let from = read_optional(buf, read_attribute)?;
    let attribute = read_attribute(buf)?;
    let to = read_optional(buf, read_attribute)?;
    let current_transition_ticks = read_i32(buf)?;
    let total_transition_ticks = read_i32(buf)?;
    let easing_name = buf.read_string()?;
    let easing = CameraEase::from_serialize_name(&easing_name).ok_or_else(|| {
        ProtocolError::DeserializeError(format!("unknown camera easing {easing_name:?}"))
    })?;
    let (local_transition_ticks, noise_transition) = if version >= 1001 {
        (read_i32(buf)?, buf.read_bool()?)
    } else {
        (0, false)
    };
    Ok(EnvironmentAttributeData {
        attribute_name,
        from,
        attribute,
        to,
        current_transition_ticks,
        total_transition_ticks,
        easing,
        local_transition_ticks,
        noise_transition,
    })
}

fn write_attribute(
    buf: &mut BytesMut,
    attribute: &LayerAttributeData,
) -> Result<(), ProtocolError> {
    match attribute {
        LayerAttributeData::Bool(attribute) => {
            buf.write_unsigned_var_int(0);
            buf.write_bool(attribute.value);
            buf.write_string(bool_operation_name(attribute.operation));
        }
        LayerAttributeData::Float(attribute) => {
            buf.write_unsigned_var_int(1);
            buf.put_f32_le(attribute.value);
            buf.write_string(float_operation_name(attribute.operation));
            write_optional(buf, attribute.constraint_min.as_ref(), |buf, value| {
                buf.put_f32_le(*value);
                Ok(())
            })?;
            write_optional(buf, attribute.constraint_max.as_ref(), |buf, value| {
                buf.put_f32_le(*value);
                Ok(())
            })?;
        }
        LayerAttributeData::Color(attribute) => {
            buf.write_unsigned_var_int(2);
            match &attribute.value {
                Color255Rgba::String(value) => {
                    buf.write_unsigned_var_int(0);
                    buf.write_string(value);
                }
                Color255Rgba::Array(values) => {
                    buf.write_unsigned_var_int(1);
                    for value in values {
                        buf.put_i32_le(*value);
                    }
                }
            }
            buf.write_string(color_operation_name(attribute.operation));
        }
    }
    Ok(())
}

fn read_attribute(buf: &mut Bytes) -> Result<LayerAttributeData, ProtocolError> {
    match buf.read_unsigned_var_int()? {
        0 => Ok(LayerAttributeData::Bool(BoolAttributeData {
            value: buf.read_bool()?,
            operation: parse_bool_operation(&buf.read_string()?)?,
        })),
        1 => Ok(LayerAttributeData::Float(FloatAttributeData {
            value: read_f32(buf)?,
            operation: parse_float_operation(&buf.read_string()?)?,
            constraint_min: read_optional(buf, read_f32)?,
            constraint_max: read_optional(buf, read_f32)?,
        })),
        2 => {
            let value = match buf.read_unsigned_var_int()? {
                0 => Color255Rgba::String(buf.read_string()?),
                1 => Color255Rgba::Array([
                    read_i32(buf)?,
                    read_i32(buf)?,
                    read_i32(buf)?,
                    read_i32(buf)?,
                ]),
                value => return Err(ProtocolError::InvalidEnumValue(value as i32)),
            };
            Ok(LayerAttributeData::Color(ColorAttributeData {
                value,
                operation: parse_color_operation(&buf.read_string()?)?,
            }))
        }
        value => Err(ProtocolError::InvalidEnumValue(value as i32)),
    }
}

fn write_optional<T>(
    buf: &mut BytesMut,
    value: Option<&T>,
    mut write: impl FnMut(&mut BytesMut, &T) -> Result<(), ProtocolError>,
) -> Result<(), ProtocolError> {
    buf.write_bool(value.is_some());
    if let Some(value) = value {
        write(buf, value)?;
    }
    Ok(())
}

fn read_optional<T>(
    buf: &mut Bytes,
    read: impl FnOnce(&mut Bytes) -> Result<T, ProtocolError>,
) -> Result<Option<T>, ProtocolError> {
    if buf.read_bool()? {
        Ok(Some(read(buf)?))
    } else {
        Ok(None)
    }
}

fn write_array<T>(
    buf: &mut BytesMut,
    values: &[T],
    mut write: impl FnMut(&mut BytesMut, &T) -> Result<(), ProtocolError>,
) -> Result<(), ProtocolError> {
    buf.write_unsigned_var_int(values.len() as u32);
    for value in values {
        write(buf, value)?;
    }
    Ok(())
}

fn read_array<T>(
    buf: &mut Bytes,
    max: usize,
    mut read: impl FnMut(&mut Bytes) -> Result<T, ProtocolError>,
) -> Result<Vec<T>, ProtocolError> {
    let len = buf.read_unsigned_var_int()? as usize;
    if len > max {
        return Err(ProtocolError::DeserializeError(format!(
            "attribute layer array contains {len} entries, maximum is {max}"
        )));
    }
    let mut values = Vec::with_capacity(len);
    for _ in 0..len {
        values.push(read(buf)?);
    }
    Ok(values)
}

fn read_limited_string(buf: &mut Bytes, max: usize) -> Result<String, ProtocolError> {
    let value = buf.read_string()?;
    if value.len() > max {
        return Err(ProtocolError::DeserializeError(format!(
            "attribute layer string is {} bytes, maximum is {max}",
            value.len()
        )));
    }
    Ok(value)
}

fn read_i32(buf: &mut Bytes) -> Result<i32, ProtocolError> {
    if buf.remaining() < 4 {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_i32_le())
}

fn read_f32(buf: &mut Bytes) -> Result<f32, ProtocolError> {
    if buf.remaining() < 4 {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_f32_le())
}

fn bool_operation_name(operation: BoolAttributeOperation) -> &'static str {
    match operation {
        BoolAttributeOperation::Override => "override",
        BoolAttributeOperation::AlphaBlend => "alpha_blend",
        BoolAttributeOperation::And => "and",
        BoolAttributeOperation::Nand => "nand",
        BoolAttributeOperation::Or => "or",
        BoolAttributeOperation::Nor => "nor",
        BoolAttributeOperation::Xor => "xor",
        BoolAttributeOperation::Xnor => "xnor",
    }
}

fn parse_bool_operation(value: &str) -> Result<BoolAttributeOperation, ProtocolError> {
    match value {
        "override" => Ok(BoolAttributeOperation::Override),
        "alpha_blend" => Ok(BoolAttributeOperation::AlphaBlend),
        "and" => Ok(BoolAttributeOperation::And),
        "nand" => Ok(BoolAttributeOperation::Nand),
        "or" => Ok(BoolAttributeOperation::Or),
        "nor" => Ok(BoolAttributeOperation::Nor),
        "xor" => Ok(BoolAttributeOperation::Xor),
        "xnor" => Ok(BoolAttributeOperation::Xnor),
        _ => Err(ProtocolError::DeserializeError(format!(
            "unknown boolean attribute operation {value:?}"
        ))),
    }
}

fn float_operation_name(operation: FloatAttributeOperation) -> &'static str {
    match operation {
        FloatAttributeOperation::Override => "override",
        FloatAttributeOperation::AlphaBlend => "alpha_blend",
        FloatAttributeOperation::Add => "add",
        FloatAttributeOperation::Subtract => "subtract",
        FloatAttributeOperation::Multiply => "multiply",
        FloatAttributeOperation::Minimum => "minimum",
        FloatAttributeOperation::Maximum => "maximum",
    }
}

fn parse_float_operation(value: &str) -> Result<FloatAttributeOperation, ProtocolError> {
    match value {
        "override" => Ok(FloatAttributeOperation::Override),
        "alpha_blend" => Ok(FloatAttributeOperation::AlphaBlend),
        "add" => Ok(FloatAttributeOperation::Add),
        "subtract" => Ok(FloatAttributeOperation::Subtract),
        "multiply" => Ok(FloatAttributeOperation::Multiply),
        "minimum" => Ok(FloatAttributeOperation::Minimum),
        "maximum" => Ok(FloatAttributeOperation::Maximum),
        _ => Err(ProtocolError::DeserializeError(format!(
            "unknown float attribute operation {value:?}"
        ))),
    }
}

fn color_operation_name(operation: ColorAttributeOperation) -> &'static str {
    match operation {
        ColorAttributeOperation::Override => "override",
        ColorAttributeOperation::AlphaBlend => "alpha_blend",
        ColorAttributeOperation::Add => "add",
        ColorAttributeOperation::Subtract => "subtract",
        ColorAttributeOperation::Multiply => "multiply",
    }
}

fn parse_color_operation(value: &str) -> Result<ColorAttributeOperation, ProtocolError> {
    match value {
        "override" => Ok(ColorAttributeOperation::Override),
        "alpha_blend" => Ok(ColorAttributeOperation::AlphaBlend),
        "add" => Ok(ColorAttributeOperation::Add),
        "subtract" => Ok(ColorAttributeOperation::Subtract),
        "multiply" => Ok(ColorAttributeOperation::Multiply),
        _ => Err(ProtocolError::DeserializeError(format!(
            "unknown color attribute operation {value:?}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn environment() -> EnvironmentAttributeData {
        EnvironmentAttributeData {
            attribute_name: "fog_color".into(),
            from: Some(LayerAttributeData::Bool(BoolAttributeData {
                value: true,
                operation: BoolAttributeOperation::And,
            })),
            attribute: LayerAttributeData::Float(FloatAttributeData {
                value: 0.75,
                operation: FloatAttributeOperation::Maximum,
                constraint_min: Some(0.0),
                constraint_max: Some(1.0),
            }),
            to: Some(LayerAttributeData::Color(ColorAttributeData {
                value: Color255Rgba::Array([1, 2, 3, 255]),
                operation: ColorAttributeOperation::AlphaBlend,
            })),
            current_transition_ticks: 4,
            total_transition_ticks: 5,
            easing: CameraEase::EaseInOutSine,
            local_transition_ticks: 6,
            noise_transition: true,
        }
    }

    fn packet(weight: AttributeLayerWeight) -> ClientboundAttributeLayerSyncPacket {
        ClientboundAttributeLayerSyncPacket {
            data: Some(AttributeLayerSyncPayload::UpdateAttributeLayers(vec![
                AttributeLayerData {
                    layer_name: "overworld".into(),
                    noise_name: Some("temperature".into()),
                    dimension: -1,
                    settings: AttributeLayerSettings {
                        priority: 2,
                        weight,
                        enabled: true,
                        transitions_paused: false,
                    },
                    attributes: vec![environment()],
                },
            ])),
        }
    }

    #[test]
    fn v944_supports_tagged_string_weights() {
        let packet = packet(AttributeLayerWeight::String("half".into()));
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 944).unwrap();
        let decoded = ClientboundAttributeLayerSyncPacket::deserialize(
            &mut bytes.freeze(),
            944,
        )
        .unwrap();
        let Some(AttributeLayerSyncPayload::UpdateAttributeLayers(layers)) = decoded.data else {
            panic!("wrong payload");
        };
        assert_eq!(layers[0].noise_name, None);
        assert_eq!(layers[0].settings.weight, AttributeLayerWeight::String("half".into()));
        assert_eq!(layers[0].attributes[0].local_transition_ticks, 0);
    }

    #[test]
    fn v975_uses_untagged_float_weight() {
        let packet = packet(AttributeLayerWeight::Float(0.5));
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 975).unwrap();
        let decoded = ClientboundAttributeLayerSyncPacket::deserialize(
            &mut bytes.freeze(),
            975,
        )
        .unwrap();
        let Some(AttributeLayerSyncPayload::UpdateAttributeLayers(layers)) = decoded.data else {
            panic!("wrong payload");
        };
        assert_eq!(layers[0].settings.weight, AttributeLayerWeight::Float(0.5));
    }

    #[test]
    fn v1001_adds_noise_and_local_transition_fields() {
        let packet = packet(AttributeLayerWeight::Float(0.5));
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 1001).unwrap();
        let decoded = ClientboundAttributeLayerSyncPacket::deserialize(
            &mut bytes.freeze(),
            1001,
        )
        .unwrap();
        assert_eq!(decoded, packet);
    }
}
