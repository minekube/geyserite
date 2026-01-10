//! Bedrock camera GUI elements
//!
//! Ported from: org/geysermc/geyser/api/bedrock/camera/GuiElement.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/GuiElement.java

/// Represents GUI elements on the player's HUD display.
///
/// These can be hidden using camera data functions and reset to their default visibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GuiElement {
    id: i32,
}

impl GuiElement {
    /// Paper doll (player character model)
    pub const PAPER_DOLL: Self = Self { id: 0 };

    /// Armor display
    pub const ARMOR: Self = Self { id: 1 };

    /// Tool tips display
    pub const TOOL_TIPS: Self = Self { id: 2 };

    /// Touch controls
    pub const TOUCH_CONTROLS: Self = Self { id: 3 };

    /// Crosshair
    pub const CROSSHAIR: Self = Self { id: 4 };

    /// Hotbar
    pub const HOTBAR: Self = Self { id: 5 };

    /// Health bar
    pub const HEALTH: Self = Self { id: 6 };

    /// Progress bar (e.g., experience bar)
    pub const PROGRESS_BAR: Self = Self { id: 7 };

    /// Food bar (hunger)
    pub const FOOD_BAR: Self = Self { id: 8 };

    /// Air bubbles bar (underwater)
    pub const AIR_BUBBLES_BAR: Self = Self { id: 9 };

    /// Vehicle health bar
    pub const VEHICLE_HEALTH: Self = Self { id: 10 };

    /// Status effects bar
    pub const EFFECTS_BAR: Self = Self { id: 11 };

    /// Item text popup (item name display)
    pub const ITEM_TEXT_POPUP: Self = Self { id: 12 };

    /// Get the internal ID of this GUI element.
    ///
    /// **Internal use only** - don't depend on these values being consistent.
    pub fn id(&self) -> i32 {
        self.id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gui_element_ids() {
        assert_eq!(GuiElement::PAPER_DOLL.id(), 0);
        assert_eq!(GuiElement::ARMOR.id(), 1);
        assert_eq!(GuiElement::TOOL_TIPS.id(), 2);
        assert_eq!(GuiElement::TOUCH_CONTROLS.id(), 3);
        assert_eq!(GuiElement::CROSSHAIR.id(), 4);
        assert_eq!(GuiElement::HOTBAR.id(), 5);
        assert_eq!(GuiElement::HEALTH.id(), 6);
        assert_eq!(GuiElement::PROGRESS_BAR.id(), 7);
        assert_eq!(GuiElement::FOOD_BAR.id(), 8);
        assert_eq!(GuiElement::AIR_BUBBLES_BAR.id(), 9);
        assert_eq!(GuiElement::VEHICLE_HEALTH.id(), 10);
        assert_eq!(GuiElement::EFFECTS_BAR.id(), 11);
        assert_eq!(GuiElement::ITEM_TEXT_POPUP.id(), 12);
    }

    #[test]
    fn test_gui_element_equality() {
        assert_eq!(GuiElement::CROSSHAIR, GuiElement::CROSSHAIR);
        assert_ne!(GuiElement::CROSSHAIR, GuiElement::HOTBAR);
    }
}
