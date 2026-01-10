//! Non-vanilla item registration result
//!
//! Ported from: org/geysermc/geyser/registry/type/NonVanillaItemRegistration.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/NonVanillaItemRegistration.java

use crate::item::types::Item;
use crate::registry::ItemMapping;

/// The return data of a successful registration of a custom item
#[derive(Debug, Clone)]
pub struct NonVanillaItemRegistration {
    /// The registered Java item
    pub java_item: Item,
    /// The item mapping
    pub mapping: ItemMapping,
}

impl NonVanillaItemRegistration {
    /// Create a new non-vanilla item registration
    pub fn new(java_item: Item, mapping: ItemMapping) -> Self {
        Self {
            java_item,
            mapping,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::types::ItemBuilder;

    #[test]
    fn test_non_vanilla_item_registration() {
        let item = Item::with_builder("custom:item", ItemBuilder::new());
        let mapping = ItemMapping {
            java_id: 1,
            bedrock_runtime_id: 100,
            bedrock_identifier: "bedrock:item".to_string(),
            java_identifier: "custom:item".to_string(),
            stack_size: 64,
            is_block: false,
            default_block_state_id: 0,
        };

        let registration = NonVanillaItemRegistration::new(item.clone(), mapping.clone());

        assert_eq!(registration.java_item.java_identifier, "custom:item");
        assert_eq!(registration.mapping.bedrock_identifier, "bedrock:item");
    }
}
