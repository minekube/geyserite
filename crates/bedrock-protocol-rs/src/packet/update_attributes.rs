//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateAttributesPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateAttributesPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum AttributeOperation {
        Addition = 0,
        MultiplyBase = 1,
        MultiplyTotal = 2,
        Cap = 3,
        Invalid = 4,
    }
}

#[derive(Wire, Debug, Clone, Default, PartialEq)]
pub struct AttributeModifierData {
    pub id: String,
    pub name: String,
    pub amount: f32,
    #[wire(I32Le)]
    pub operation: AttributeOperation,
    #[wire(I32Le)]
    pub operand: i32,
    pub serializable: bool,
}

#[derive(Wire, Debug, Clone, Default, PartialEq)]
pub struct AttributeData {
    pub minimum: f32,
    pub maximum: f32,
    pub value: f32,
    pub default_minimum: f32,
    pub default_maximum: f32,
    pub default_value: f32,
    pub name: String,
    pub modifiers: Vec<AttributeModifierData>,
}

impl AttributeData {
    /// The defaults for the minimum and the maximum are the minimum and the maximum
    pub fn new(name: impl Into<String>, minimum: f32, maximum: f32, value: f32, default_value: f32) -> Self {
        Self {
            minimum,
            maximum,
            value,
            default_minimum: minimum,
            default_maximum: maximum,
            default_value,
            name: name.into(),
            modifiers: Vec::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn full(
        name: impl Into<String>,
        minimum: f32,
        maximum: f32,
        value: f32,
        default_minimum: f32,
        default_maximum: f32,
        default_value: f32,
        modifiers: Vec<AttributeModifierData>,
    ) -> Self {
        Self { minimum, maximum, value, default_minimum, default_maximum, default_value, name: name.into(), modifiers }
    }
}

/// Sets the health, the speed and the other attributes of an entity
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 29, internal = true)]
pub struct UpdateAttributesPacket {
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
    pub attributes: Vec<AttributeData>,
    #[wire(VarUlong)]
    pub tick: u64,
}

impl UpdateAttributesPacket {
    pub fn new(runtime_entity_id: u64) -> Self {
        Self { runtime_entity_id, ..Self::default() }
    }

    pub fn add_attribute(mut self, attribute: AttributeData) -> Self {
        self.attributes.push(attribute);
        self
    }

    pub fn with_tick(mut self, tick: u64) -> Self {
        self.tick = tick;
        self
    }
}
