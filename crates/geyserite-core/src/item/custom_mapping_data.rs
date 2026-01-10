//! Custom item mapping data
//!
//! Ported from: org/geysermc/geyser/item/GeyserCustomMappingData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/GeyserCustomMappingData.java

use bedrock_protocol_rs::packet::ItemDefinition;

/// Data for custom item mappings
#[derive(Debug, Clone)]
pub struct GeyserCustomMappingData {
    /// The Bedrock item definition
    pub item_definition: ItemDefinition,
    /// String identifier
    pub string_id: String,
    /// Integer identifier
    pub integer_id: i32,
}

impl GeyserCustomMappingData {
    /// Create new custom mapping data
    pub fn new(item_definition: ItemDefinition, string_id: String, integer_id: i32) -> Self {
        Self {
            item_definition,
            string_id,
            integer_id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_custom_mapping_data_creation() {
        use bedrock_protocol_rs::packet::ItemVersion;

        let item_def = ItemDefinition {
            identifier: "test:item".to_string(),
            runtime_id: 100,
            version: ItemVersion::Legacy,
            component_based: false,
            component_data: Vec::new(),
        };

        let data = GeyserCustomMappingData::new(item_def, "custom_item".to_string(), 42);

        assert_eq!(data.string_id, "custom_item");
        assert_eq!(data.integer_id, 42);
    }
}
