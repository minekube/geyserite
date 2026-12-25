//! Player armor damage packet
//!
//! Sends armor damage values to the client.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerArmorDamagePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerArmorDamagePacket.java
//!
//! Serializers: v407, v712 (added BODY), v844 (changed format)

use crate::wire::prelude::*;

wire_enum! {
    pub enum PlayerArmorDamageFlag {
        Helmet = 0,
        Chestplate = 1,
        Leggings = 2,
        Boots = 3,
        Body = 4,
    }
}

/// Damages the armor that the player wears
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 149, internal = true)]
pub struct PlayerArmorDamagePacket {
    pub damage: Vec<ArmorDamage>,
}

#[derive(Wire, Debug, Clone, Copy, Default, PartialEq)]
pub struct ArmorDamage {
    #[wire(VarInt)]
    pub flag: PlayerArmorDamageFlag,
    pub damage: i16,
}
