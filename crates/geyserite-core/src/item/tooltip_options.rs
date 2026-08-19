//! Tooltip display options
//!
//! Ported from: org/geysermc/geyser/item/TooltipOptions.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/TooltipOptions.java

use std::collections::HashSet;

/// Data component type identifier
///
/// Identifies a specific data component type in the Minecraft data component system.
/// Used for tooltip visibility checks and component lookups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DataComponentType;

/// Container for item data components
///
/// Holds the data components associated with an item stack. Components control
/// various item behaviors and display properties including tooltip visibility.
pub struct DataComponents;

impl DataComponents {
    /// Returns None - integration with geyserite_protocol_java data components pending.
    pub fn tooltip_display(&self) -> Option<&TooltipDisplay> {
        None
    }
}

/// Tooltip display component
pub struct TooltipDisplay {
    pub hide_tooltip: bool,
    pub hidden_components: HashSet<DataComponentType>,
}

/// Determines which components should be shown in item tooltips
pub trait TooltipOptions {
    fn show_in_tooltip(&self, component: &DataComponentType) -> bool;
}

/// Show all components in tooltip
pub struct AllShown;

impl TooltipOptions for AllShown {
    /// Matches Java: `TooltipOptions.ALL_SHOWN = component -> true`.
    fn show_in_tooltip(&self, _component: &DataComponentType) -> bool {
        true
    }
}

/// Hide all components in tooltip
pub struct AllHidden;

impl TooltipOptions for AllHidden {
    /// Matches Java: `TooltipOptions.ALL_HIDDEN = component -> false`.
    fn show_in_tooltip(&self, _: &DataComponentType) -> bool {
        false
    }
}

/// Show components except those in the hidden set
pub struct CustomTooltip {
    hidden: HashSet<DataComponentType>,
}

impl TooltipOptions for CustomTooltip {
    fn show_in_tooltip(&self, component: &DataComponentType) -> bool {
        !self.hidden.contains(component)
    }
}

/// Create tooltip options from data components
pub fn from_components(components: &DataComponents) -> Box<dyn TooltipOptions> {
    // Check for TOOLTIP_DISPLAY component
    if let Some(display) = components.tooltip_display() {
        if display.hide_tooltip {
            return Box::new(AllHidden);
        } else if display.hidden_components.is_empty() {
            return Box::new(AllShown);
        } else {
            return Box::new(CustomTooltip {
                hidden: display.hidden_components.clone(),
            });
        }
    }
    Box::new(AllShown)
}

/// Check if tooltip should be hidden entirely
pub fn hide_tooltip(components: &DataComponents) -> bool {
    if let Some(display) = components.tooltip_display() {
        display.hide_tooltip
    } else {
        false
    }
}
