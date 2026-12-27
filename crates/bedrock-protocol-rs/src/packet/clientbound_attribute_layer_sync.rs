//! Changes the look of the world: fog, sky, light, sounds
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundAttributeLayerSyncPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundAttributeLayerSyncPacket.java

use bytes::{Bytes, BytesMut};

use super::CameraEase;
use crate::types::{ProtocolError, ProtocolResult};
use crate::wire::prelude::*;
use crate::wire::{Codec, MaxString, Named};

#[derive(Debug, Clone, PartialEq, Wire)]
#[tag(VarUint)]
pub enum AttributeLayerSyncPayload {
    #[id(0)]
    UpdateAttributeLayers(#[wire(List<Own, 512>)] Vec<AttributeLayerData>),
    #[id(1)]
    UpdateAttributeLayerSettings {
        #[wire(MaxString<128>)]
        layer_name: String,
        dimension: i32,
        settings: AttributeLayerSettings,
    },
    #[id(2)]
    UpdateEnvironmentAttributes {
        #[wire(MaxString<128>)]
        layer_name: String,
        dimension: i32,
        #[wire(List<Own, 1024>)]
        attributes: Vec<EnvironmentAttributeData>,
    },
    #[id(3)]
    RemoveEnvironmentAttributes {
        #[wire(MaxString<128>)]
        layer_name: String,
        dimension: i32,
        #[wire(List<Own, 1024>)]
        attributes: Vec<String>,
    },
}

impl Default for AttributeLayerSyncPayload {
    fn default() -> Self {
        Self::UpdateAttributeLayers(Vec::new())
    }
}

#[derive(Debug, Clone, PartialEq, Wire)]
pub struct AttributeLayerData {
    #[wire(MaxString<128>)]
    pub layer_name: String,
    #[since(1001)]
    #[until(2225)]
    pub noise_name: Option<String>,
    pub dimension: i32,
    pub settings: AttributeLayerSettings,
    #[wire(List<Own, 1024>)]
    pub attributes: Vec<EnvironmentAttributeData>,
}

#[derive(Debug, Clone, PartialEq, Wire)]
pub struct AttributeLayerSettings {
    #[wire(I32Le)]
    pub priority: i32,
    #[wire(Weight)]
    pub weight: AttributeLayerWeight,
    pub enabled: bool,
    pub transitions_paused: bool,
}

#[derive(Debug, Clone, PartialEq, Wire)]
#[tag(VarUint)]
pub enum AttributeLayerWeight {
    #[id(0)]
    Float(f32),
    /// Until 974
    #[id(1)]
    String(String),
}

/// Since 975 only a number
struct Weight;
impl Codec<AttributeLayerWeight> for Weight {
    fn write(weight: &AttributeLayerWeight, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        match weight {
            _ if version < 975 => weight.write(buf, version),
            AttributeLayerWeight::Float(weight) => weight.write(buf, version),
            AttributeLayerWeight::String(_) => {
                Err(ProtocolError::SerializeError("the weight of a layer is a number".into()))
            }
        }
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<AttributeLayerWeight> {
        if version < 975 {
            Wire::read(buf, version)
        } else {
            f32::read(buf, version).map(AttributeLayerWeight::Float)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnvironmentAttributeData {
    pub attribute_name: String,
    pub from: Option<LayerAttributeData>,
    /// Missing in a transition since 2225
    pub attribute: Option<LayerAttributeData>,
    pub to: Option<LayerAttributeData>,
    pub current_transition_ticks: i32,
    pub total_transition_ticks: i32,
    pub easing: CameraEase,
    /// Since 2225
    pub clock_name: String,
    // Since 1001
    pub local_transition_ticks: i32,
    pub noise_transition: bool,
    /// Since 2225
    pub noise_name: String,
    /// Since 2193
    pub noise_alignment: NoiseAlignment,
}

wire_enum! {
    pub enum NoiseAlignmentType { MinLocalTransitionEnd = 0, }
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct NoiseAlignment {
    #[wire(U8)]
    pub alignment_type: NoiseAlignmentType,
    #[wire(VarUint)]
    pub value: i32,
}

#[derive(Wire)]
struct Transition {
    from: LayerAttributeData,
    to: LayerAttributeData,
    #[wire(VarUint)]
    total_ticks: i32,
    #[wire(VarUint)]
    current_ticks: i32,
    #[wire(VarInt)]
    easing: CameraEase,
    clock_name: String,
}

#[derive(Wire)]
struct Noise {
    #[wire(VarUint)]
    local_ticks: i32,
    name: String,
    alignment: NoiseAlignment,
}

/// Since 2225 an attribute has only the fields that its kind needs
#[derive(Wire)]
#[tag(VarUint)]
enum AttributeKind {
    #[id(0)]
    Constant(LayerAttributeData),
    #[id(1)]
    Transition(Transition),
    #[id(2)]
    NoiseTransition(Transition, Noise),
}

#[derive(Wire)]
struct AttributeBeforeV2225 {
    from: Option<LayerAttributeData>,
    #[wire(OptSince<2225>)]
    attribute: Option<LayerAttributeData>,
    to: Option<LayerAttributeData>,
    #[wire(I32Le)]
    current_ticks: i32,
    #[wire(I32Le)]
    total_ticks: i32,
    #[wire(Name)]
    easing: CameraEase,
    #[since(1001)]
    #[wire(I32Le)]
    local_ticks: i32,
    #[since(1001)]
    noise_transition: bool,
    #[since(2193)]
    noise_alignment: NoiseAlignment,
}

impl Wire for EnvironmentAttributeData {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        let data = self.clone();
        self.attribute_name.write(buf, version)?;
        if version < 2225 {
            return AttributeBeforeV2225 {
                from: data.from,
                attribute: data.attribute,
                to: data.to,
                current_ticks: data.current_transition_ticks,
                total_ticks: data.total_transition_ticks,
                easing: data.easing,
                local_ticks: data.local_transition_ticks,
                noise_transition: data.noise_transition,
                noise_alignment: data.noise_alignment,
            }
            .write(buf, version);
        }
        let transition = data.from.zip(data.to).map(|(from, to)| Transition {
            from,
            to,
            total_ticks: data.total_transition_ticks,
            current_ticks: data.current_transition_ticks,
            easing: data.easing,
            clock_name: data.clock_name,
        });
        let noise =
            Noise { local_ticks: data.local_transition_ticks, name: data.noise_name, alignment: data.noise_alignment };
        let kind = match (transition, data.attribute) {
            (Some(transition), _) if data.noise_transition => AttributeKind::NoiseTransition(transition, noise),
            (Some(transition), _) => AttributeKind::Transition(transition),
            (None, Some(attribute)) if !data.noise_transition => AttributeKind::Constant(attribute),
            _ => return Err(ProtocolError::SerializeError(format!("{} has no value", self.attribute_name))),
        };
        kind.write(buf, version)
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let attribute_name = MaxString::<128>::read(buf, version)?;
        if version < 2225 {
            let data = AttributeBeforeV2225::read(buf, version)?;
            return Ok(Self {
                attribute_name,
                from: data.from,
                attribute: data.attribute,
                to: data.to,
                current_transition_ticks: data.current_ticks,
                total_transition_ticks: data.total_ticks,
                easing: data.easing,
                local_transition_ticks: data.local_ticks,
                noise_transition: data.noise_transition,
                noise_alignment: data.noise_alignment,
                ..Default::default()
            });
        }
        let (transition, noise) = match AttributeKind::read(buf, version)? {
            AttributeKind::Constant(attribute) => {
                return Ok(Self { attribute_name, attribute: Some(attribute), ..Default::default() })
            }
            AttributeKind::Transition(transition) => (transition, None),
            AttributeKind::NoiseTransition(transition, noise) => (transition, Some(noise)),
        };
        let mut data = Self {
            attribute_name,
            from: Some(transition.from),
            to: Some(transition.to),
            current_transition_ticks: transition.current_ticks,
            total_transition_ticks: transition.total_ticks,
            easing: transition.easing,
            clock_name: transition.clock_name,
            ..Default::default()
        };
        if let Some(noise) = noise {
            data.noise_transition = true;
            data.local_transition_ticks = noise.local_ticks;
            data.noise_name = noise.name;
            data.noise_alignment = noise.alignment;
        }
        Ok(data)
    }
}

#[derive(Debug, Clone, PartialEq, Wire)]
#[tag(VarUint)]
pub enum LayerAttributeData {
    #[id(0)]
    Bool {
        value: bool,
        #[wire(Name)]
        operation: BoolAttributeOperation,
    },
    #[id(1)]
    Float {
        value: f32,
        #[wire(Name)]
        operation: FloatAttributeOperation,
        constraint_min: Option<f32>,
        constraint_max: Option<f32>,
    },
    #[id(2)]
    Color {
        value: Color255Rgba,
        #[wire(Name)]
        operation: ColorAttributeOperation,
    },
    /// Since 2259
    #[id(3)]
    String {
        value: String,
        #[wire(Name)]
        operation: StringAttributeOperation,
    },
}

#[derive(Debug, Clone, PartialEq, Wire)]
#[tag(VarUint)]
pub enum Color255Rgba {
    #[id(0)]
    String(String),
    #[id(1)]
    Numbers(#[wire(I32Le)] i32, #[wire(I32Le)] i32, #[wire(I32Le)] i32, #[wire(I32Le)] i32),
}

wire_enum! {
    pub enum BoolAttributeOperation {
        Override = 0,
        AlphaBlend = 1,
        And = 2,
        Nand = 3,
        Or = 4,
        Nor = 5,
        Xor = 6,
        Xnor = 7,
    }
}
impl Named for BoolAttributeOperation {
    const NAMES: &'static [&'static str] = &["override", "alpha_blend", "and", "nand", "or", "nor", "xor", "xnor"];
}

wire_enum! {
    pub enum FloatAttributeOperation {
        Override = 0,
        AlphaBlend = 1,
        Add = 2,
        Subtract = 3,
        Multiply = 4,
        Minimum = 5,
        Maximum = 6,
    }
}
impl Named for FloatAttributeOperation {
    const NAMES: &'static [&'static str] =
        &["override", "alpha_blend", "add", "subtract", "multiply", "minimum", "maximum"];
}

wire_enum! {
    pub enum ColorAttributeOperation {
        Override = 0,
        AlphaBlend = 1,
        Add = 2,
        Subtract = 3,
        Multiply = 4,
    }
}
impl Named for ColorAttributeOperation {
    const NAMES: &'static [&'static str] = &["override", "alpha_blend", "add", "subtract", "multiply"];
}

wire_enum! {
    pub enum StringAttributeOperation { Override = 0, }
}
impl Named for StringAttributeOperation {
    const NAMES: &'static [&'static str] = &["override"];
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 345, internal = true)]
pub struct ClientboundAttributeLayerSyncPacket {
    pub data: AttributeLayerSyncPayload,
}
