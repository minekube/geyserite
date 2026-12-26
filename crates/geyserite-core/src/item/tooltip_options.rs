//! Tooltip display options
//!
//! Ported from: org/geysermc/geyser/item/TooltipOptions.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/TooltipOptions.java

use std::collections::HashSet;

use geyserite_protocol_java::data::{DataComponentType, DataComponents};

/// Determines which components should be shown in item tooltips
pub trait TooltipOptions {
    fn show_in_tooltip(&self, component: DataComponentType) -> bool;
}

/// Show all components in tooltip
pub struct AllShown;

impl TooltipOptions for AllShown {
    /// Matches Java: `TooltipOptions.ALL_SHOWN = component -> true`.
    fn show_in_tooltip(&self, _component: DataComponentType) -> bool {
        true
    }
}

/// Hide all components in tooltip
pub struct AllHidden;

impl TooltipOptions for AllHidden {
    /// Matches Java: `TooltipOptions.ALL_HIDDEN = component -> false`.
    fn show_in_tooltip(&self, _: DataComponentType) -> bool {
        false
    }
}

/// Show components except those in the hidden set
pub struct CustomTooltip {
    hidden: HashSet<DataComponentType>,
}

impl TooltipOptions for CustomTooltip {
    fn show_in_tooltip(&self, component: DataComponentType) -> bool {
        !self.hidden.contains(&component)
    }
}

/// Create tooltip options from data components
pub fn from_components(components: &DataComponents) -> Box<dyn TooltipOptions> {
    // Check for TOOLTIP_DISPLAY component
    if let Some(display) = components.get_tooltip_display() {
        if display.hide_tooltip {
            return Box::new(AllHidden);
        } else if display.hidden_components.is_empty() {
            return Box::new(AllShown);
        } else {
            return Box::new(CustomTooltip {
                hidden: display.hidden_components.iter().copied().collect(),
            });
        }
    }
    Box::new(AllShown)
}

/// Check if tooltip should be hidden entirely
pub fn hide_tooltip(components: &DataComponents) -> bool {
    components
        .get_tooltip_display()
        .is_some_and(|display| display.hide_tooltip)
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_protocol_java::data::{DataComponentValue, TooltipDisplay};

    #[test]
    fn tooltip_display_matches_java_visibility_rules() {
        let empty = DataComponents::new();
        assert!(from_components(&empty).show_in_tooltip(DataComponentType::Unbreakable));
        assert!(!hide_tooltip(&empty));

        let mut hidden = DataComponents::new();
        hidden.put(
            DataComponentType::TooltipDisplay,
            DataComponentValue::TooltipDisplay(Box::new(TooltipDisplay {
                split_lines: true,
                hide_tooltip: false,
                hidden_components: vec![DataComponentType::Unbreakable],
            })),
        );
        let options = from_components(&hidden);
        assert!(!options.show_in_tooltip(DataComponentType::Unbreakable));
        assert!(options.show_in_tooltip(DataComponentType::Enchantments));

        let mut all_hidden = DataComponents::new();
        all_hidden.put(
            DataComponentType::TooltipDisplay,
            DataComponentValue::TooltipDisplay(Box::new(TooltipDisplay {
                split_lines: true,
                hide_tooltip: true,
                hidden_components: Vec::new(),
            })),
        );
        assert!(hide_tooltip(&all_hidden));
        assert!(!from_components(&all_hidden).show_in_tooltip(DataComponentType::Lore));
    }
}
