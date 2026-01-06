//! Set display objective packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetDisplayObjectivePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetDisplayObjectivePacket.java
//!
//! Packet ID: 107
//! Added in v291
//!
//! Configures scoreboard objective display settings (position, name, sort order).

use bedrock_protocol_macros::BedrockPacket;

/// Packet ID: 107
///
/// Configures how a scoreboard objective is displayed.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SetDisplayObjectivePacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 107, internal = true)]
pub struct SetDisplayObjectivePacket {
    /// Display slot (e.g., "sidebar", "list", "belowname")
    pub display_slot: String,
    /// Unique objective identifier
    pub objective_id: String,
    /// Display name shown to players
    pub display_name: String,
    /// Criteria for the objective (e.g., "dummy")
    pub criteria: String,
    /// Sort order for entries (0 = ascending, 1 = descending)
    pub sort_order: i32,
}

impl SetDisplayObjectivePacket {
    /// Create a new set display objective packet
    pub fn new(
        display_slot: impl Into<String>,
        objective_id: impl Into<String>,
        display_name: impl Into<String>,
        criteria: impl Into<String>,
        sort_order: i32,
    ) -> Self {
        Self {
            display_slot: display_slot.into(),
            objective_id: objective_id.into(),
            display_name: display_name.into(),
            criteria: criteria.into(),
            sort_order,
        }
    }

    /// Create for sidebar display
    pub fn sidebar(objective_id: impl Into<String>, display_name: impl Into<String>) -> Self {
        Self::new("sidebar", objective_id, display_name, "dummy", 0)
    }

    /// Create for player list display
    pub fn list(objective_id: impl Into<String>, display_name: impl Into<String>) -> Self {
        Self::new("list", objective_id, display_name, "dummy", 0)
    }

    /// Create for below name display
    pub fn below_name(objective_id: impl Into<String>, display_name: impl Into<String>) -> Self {
        Self::new("belowname", objective_id, display_name, "dummy", 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn test_set_display_objective_roundtrip() {
        let original = SetDisplayObjectivePacket::sidebar("test_obj", "Test Objective");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetDisplayObjectivePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.display_slot, "sidebar");
        assert_eq!(decoded.objective_id, "test_obj");
        assert_eq!(decoded.display_name, "Test Objective");
        assert_eq!(decoded.criteria, "dummy");
        assert_eq!(decoded.sort_order, 0);
    }

    #[test]
    fn test_custom_objective() {
        let original = SetDisplayObjectivePacket::new(
            "belowname",
            "health",
            "Health",
            "health",
            1,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetDisplayObjectivePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.display_slot, "belowname");
        assert_eq!(decoded.objective_id, "health");
        assert_eq!(decoded.display_name, "Health");
        assert_eq!(decoded.criteria, "health");
        assert_eq!(decoded.sort_order, 1);
    }
}
