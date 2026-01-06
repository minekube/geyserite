//! Set HUD packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetHudPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetHudPacket.java
//!
//! Packet ID: 308
//! Added in v649
//!
//! Controls visibility of HUD elements. Wire format changes in v786.

use std::collections::HashSet;
use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// HUD element types
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/HudElement.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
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
    /// Added in v671
    EffectsBar = 11,
    /// Added in v671
    ItemTextPopup = 12,
}

impl HudElement {
    fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::PaperDoll),
            1 => Some(Self::Armor),
            2 => Some(Self::ToolTips),
            3 => Some(Self::TouchControls),
            4 => Some(Self::Crosshair),
            5 => Some(Self::Hotbar),
            6 => Some(Self::Health),
            7 => Some(Self::ProgressBar),
            8 => Some(Self::FoodBar),
            9 => Some(Self::AirBubblesBar),
            10 => Some(Self::VehicleHealth),
            11 => Some(Self::EffectsBar),
            12 => Some(Self::ItemTextPopup),
            _ => None,
        }
    }
}

/// HUD visibility action
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/HudVisibility.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum HudVisibility {
    /// Hide the specified HUD elements
    #[default]
    Hide = 0,
    /// Reset/show the specified HUD elements
    Reset = 1,
}

impl HudVisibility {
    fn from_id(id: i32) -> Self {
        match id {
            0 => Self::Hide,
            1 => Self::Reset,
            _ => Self::Hide,
        }
    }
}

/// Packet ID: 308
///
/// Controls visibility of HUD elements.
/// Added in v649. Wire format changed in v786.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SetHudPacket.java
#[derive(Debug, Clone, Default)]
pub struct SetHudPacket {
    /// Set of HUD elements to affect
    pub elements: HashSet<HudElement>,
    /// Visibility action to apply
    pub visibility: HudVisibility,
}

impl SetHudPacket {
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a packet to hide specific elements
    pub fn hide(elements: impl IntoIterator<Item = HudElement>) -> Self {
        Self {
            elements: elements.into_iter().collect(),
            visibility: HudVisibility::Hide,
        }
    }

    /// Create a packet to reset/show specific elements
    pub fn reset(elements: impl IntoIterator<Item = HudElement>) -> Self {
        Self {
            elements: elements.into_iter().collect(),
            visibility: HudVisibility::Reset,
        }
    }

    /// Create a packet to hide all HUD elements
    pub fn hide_all() -> Self {
        Self::hide([
            HudElement::PaperDoll,
            HudElement::Armor,
            HudElement::ToolTips,
            HudElement::TouchControls,
            HudElement::Crosshair,
            HudElement::Hotbar,
            HudElement::Health,
            HudElement::ProgressBar,
            HudElement::FoodBar,
            HudElement::AirBubblesBar,
            HudElement::VehicleHealth,
            HudElement::EffectsBar,
            HudElement::ItemTextPopup,
        ])
    }
}

impl VersionedPacket for SetHudPacket {
    fn packet_id() -> u32 {
        308
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Write array of elements
        buf.write_unsigned_var_int(self.elements.len() as u32);
        for element in &self.elements {
            if version >= 786 {
                // v786+: VarInt (signed)
                buf.write_var_int(*element as i32);
            } else {
                // v649-v785: VarUInt (unsigned)
                buf.write_unsigned_var_int(*element as u32);
            }
        }

        // Write visibility
        if version >= 786 {
            // v786+: VarInt
            buf.write_var_int(self.visibility as i32);
        } else {
            // v649-v785: u8
            buf.put_u8(self.visibility as u8);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let count = buf.read_unsigned_var_int()? as usize;
        let mut elements = HashSet::with_capacity(count);

        for _ in 0..count {
            let element_id = if version >= 786 {
                // v786+: VarInt (signed)
                buf.read_var_int()?
            } else {
                // v649-v785: VarUInt (unsigned)
                buf.read_unsigned_var_int()? as i32
            };

            if let Some(element) = HudElement::from_id(element_id) {
                elements.insert(element);
            }
        }

        let visibility = if version >= 786 {
            // v786+: VarInt
            HudVisibility::from_id(buf.read_var_int()?)
        } else {
            // v649-v785: u8
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            HudVisibility::from_id(buf.get_u8() as i32)
        };

        Ok(Self {
            elements,
            visibility,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_hud_hide_v649() {
        let original = SetHudPacket::hide([HudElement::Crosshair, HudElement::Hotbar]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 649).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetHudPacket::deserialize(&mut read_buf, 649).unwrap();

        assert_eq!(decoded.elements.len(), 2);
        assert!(decoded.elements.contains(&HudElement::Crosshair));
        assert!(decoded.elements.contains(&HudElement::Hotbar));
        assert_eq!(decoded.visibility, HudVisibility::Hide);
    }

    #[test]
    fn test_set_hud_reset_v786() {
        let original = SetHudPacket::reset([HudElement::Health, HudElement::FoodBar]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 786).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetHudPacket::deserialize(&mut read_buf, 786).unwrap();

        assert_eq!(decoded.elements.len(), 2);
        assert!(decoded.elements.contains(&HudElement::Health));
        assert!(decoded.elements.contains(&HudElement::FoodBar));
        assert_eq!(decoded.visibility, HudVisibility::Reset);
    }

    #[test]
    fn test_empty_elements() {
        let original = SetHudPacket::new();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 649).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetHudPacket::deserialize(&mut read_buf, 649).unwrap();

        assert!(decoded.elements.is_empty());
    }
}
