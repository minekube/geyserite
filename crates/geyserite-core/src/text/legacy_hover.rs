//! Dummy legacy hover event serializer
//!
//! Ported from: org/geysermc/geyser/text/DummyLegacyHoverEventSerializer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/text/DummyLegacyHoverEventSerializer.java

use uuid::Uuid;

/// A dummy hover event that represents a shown entity
#[derive(Debug, Clone)]
pub struct ShowEntity {
    /// Entity type key
    pub entity_type: String,
    /// Entity UUID
    pub uuid: Uuid,
}

/// A dummy hover event that represents a shown item
#[derive(Debug, Clone)]
pub struct ShowItem {
    /// Item type key
    pub item_type: String,
    /// Item count
    pub count: i32,
}

/// Dummy legacy hover event serializer
///
/// Ported from: org/geysermc/geyser/text/DummyLegacyHoverEventSerializer.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/text/DummyLegacyHoverEventSerializer.java
///
/// This provides dummy implementations for legacy hover event serialization,
/// which is needed for older protocol compatibility but the actual values
/// are not used by Bedrock clients.
#[derive(Debug, Clone)]
pub struct DummyLegacyHoverEventSerializer {
    /// Dummy show entity value
    pub dummy_show_entity: ShowEntity,
    /// Dummy show item value
    pub dummy_show_item: ShowItem,
}

impl Default for DummyLegacyHoverEventSerializer {
    fn default() -> Self {
        Self::new()
    }
}

impl DummyLegacyHoverEventSerializer {
    /// Create a new dummy legacy hover event serializer
    pub fn new() -> Self {
        // Generate a deterministic UUID from a string (matching Java's UUID.nameUUIDFromBytes)
        // Uses MD5-based UUID v3 with DNS namespace (like Java)
        let uuid = Uuid::new_v3(
            &Uuid::NAMESPACE_DNS,
            b"entitiesareprettyneat",
        );

        Self {
            dummy_show_entity: ShowEntity {
                entity_type: "geysermc:dummyshowitem".to_string(),
                uuid,
            },
            dummy_show_item: ShowItem {
                item_type: "geysermc:dummyshowentity".to_string(),
                count: 0,
            },
        }
    }

    /// Deserialize a show item hover event.
    ///
    /// The input parameter is intentionally unused - this dummy serializer
    /// always returns a fixed dummy value for legacy protocol compatibility.
    pub fn deserialize_show_item(&self, _: &str) -> ShowItem {
        self.dummy_show_item.clone()
    }

    /// Deserialize a show entity hover event.
    ///
    /// The input parameter is intentionally unused - this dummy serializer
    /// always returns a fixed dummy value for legacy protocol compatibility.
    pub fn deserialize_show_entity(&self, _: &str) -> ShowEntity {
        self.dummy_show_entity.clone()
    }

    /// Serialize a show item hover event.
    ///
    /// The input parameter is intentionally unused - this dummy serializer
    /// always returns an empty string for legacy protocol compatibility.
    pub fn serialize_show_item(&self, _: &ShowItem) -> String {
        String::new()
    }

    /// Serialize a show entity hover event.
    ///
    /// The input parameter is intentionally unused - this dummy serializer
    /// always returns an empty string for legacy protocol compatibility.
    pub fn serialize_show_entity(&self, _: &ShowEntity) -> String {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dummy_serializer() {
        let serializer = DummyLegacyHoverEventSerializer::new();

        // Deserialize always returns dummy values
        let item = serializer.deserialize_show_item("anything");
        assert_eq!(item.count, 0);

        let entity = serializer.deserialize_show_entity("anything");
        assert_eq!(entity.entity_type, "geysermc:dummyshowitem");

        // Serialize always returns empty
        assert!(serializer.serialize_show_item(&item).is_empty());
        assert!(serializer.serialize_show_entity(&entity).is_empty());
    }

    #[test]
    fn test_deterministic_uuid() {
        let s1 = DummyLegacyHoverEventSerializer::new();
        let s2 = DummyLegacyHoverEventSerializer::new();

        // UUID should be the same across instances
        assert_eq!(s1.dummy_show_entity.uuid, s2.dummy_show_entity.uuid);
    }
}
