//! Movement effect packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MovementEffectPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MovementEffectPacket.java
//!
//!
//! Applies movement effects like glide boost or dolphin boost to an entity.
//! Added in v748.

use crate::wire::prelude::*;

wire_enum! {
    pub enum MovementEffectType {
        Invalid = -1,
        GlideBoost = 0,
        DolphinBoost = 1,
        GeyserBoost = 2,
    }
}

/// Moves an entity the way a firework rocket or a dolphin does
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 318, internal = true)]
pub struct MovementEffectPacket {
    #[wire(VarUlong)]
    pub entity_runtime_id: u64,
    #[wire(VarInt)]
    pub effect_type: MovementEffectType,
    pub duration: i32,
    #[wire(VarUlong)]
    pub tick: u64,
}
