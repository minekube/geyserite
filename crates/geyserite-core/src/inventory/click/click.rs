//! The clicks a Java client can make in an inventory.
//!
//! Ported from: org/geysermc/geyser/inventory/click/Click.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/click/Click.java

use geyserite_protocol_java::packets::serverbound::ContainerActionType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Left,
    LeftBundle,
    LeftBundleFromCursor,
    Right,
    RightBundle,
    LeftShift,
    DropOne,
    DropAll,
    LeftOutside,
    RightOutside,
    /// Swaps the slot with a hotbar slot (0-8)
    SwapToHotbar(u8),
}

impl Click {
    /// The slot Java reports for clicks outside of the window
    pub const OUTSIDE_SLOT: i32 = -999;

    /// The action type and its parameter as Java sends them.
    pub fn action(self) -> (ContainerActionType, u8) {
        match self {
            Self::Left | Self::LeftBundle | Self::LeftBundleFromCursor | Self::LeftOutside => {
                (ContainerActionType::ClickItem, 0)
            }
            Self::Right | Self::RightBundle | Self::RightOutside => {
                (ContainerActionType::ClickItem, 1)
            }
            Self::LeftShift => (ContainerActionType::ShiftClickItem, 0),
            Self::DropOne => (ContainerActionType::DropItem, 0),
            Self::DropAll => (ContainerActionType::DropItem, 1),
            Self::SwapToHotbar(slot) => (ContainerActionType::MoveToHotbarSlot, slot),
        }
    }

    /// The click for one of the hotbar keys.
    ///
    /// Ported from: `InventoryUtils.getClickForHotbarSwap`.
    pub fn for_hotbar_swap(slot: i32) -> Option<Self> {
        (0..9).contains(&slot).then_some(Self::SwapToHotbar(slot as u8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_carry_the_java_action_and_parameter() {
        for (click, expected) in [
            (Click::Left, (ContainerActionType::ClickItem, 0)),
            (Click::LeftBundle, (ContainerActionType::ClickItem, 0)),
            (Click::LeftOutside, (ContainerActionType::ClickItem, 0)),
            (Click::Right, (ContainerActionType::ClickItem, 1)),
            (Click::RightBundle, (ContainerActionType::ClickItem, 1)),
            (Click::RightOutside, (ContainerActionType::ClickItem, 1)),
            (Click::LeftShift, (ContainerActionType::ShiftClickItem, 0)),
            (Click::DropOne, (ContainerActionType::DropItem, 0)),
            (Click::DropAll, (ContainerActionType::DropItem, 1)),
            (Click::SwapToHotbar(8), (ContainerActionType::MoveToHotbarSlot, 8)),
        ] {
            assert_eq!(click.action(), expected, "{click:?}");
        }
    }

    #[test]
    fn only_hotbar_slots_have_a_swap_key() {
        assert_eq!(Click::for_hotbar_swap(0), Some(Click::SwapToHotbar(0)));
        assert_eq!(Click::for_hotbar_swap(8), Some(Click::SwapToHotbar(8)));
        assert_eq!(Click::for_hotbar_swap(9), None);
        assert_eq!(Click::for_hotbar_swap(-1), None);
    }
}
