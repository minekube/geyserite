//! Set HUD packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetHudPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetHudPacket.java
//!
//! Added in v649
//!
//! Controls visibility of HUD elements. Wire format changes in v786.

use crate::wire::prelude::*;

wire_enum! {
    pub enum HudElement {
        PaperDoll = 0,
        Armor = 1,
        ToolTips = 2,
        TouchControls = 3,
        Crosshair = 4,
        Hotbar = 5,
        Health = 6,
        ProgressBar = 7,
        FoodBar = 8,
        AirBubblesBar = 9,
        VehicleHealth = 10,
        EffectsBar = 11,
        ItemTextPopup = 12,
    }
}

wire_enum! {
    pub enum HudVisibility {
        Hide = 0,
        Reset = 1,
    }
}

/// Hides parts of the HUD, or shows them again
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 308, internal = true)]
pub struct SetHudPacket {
    #[wire(List<VarInt>)]
    pub elements: Vec<HudElement>,
    #[wire(VarInt)]
    pub visibility: HudVisibility,
}
