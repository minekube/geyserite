//! Animate entity packet for custom entity animations
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AnimateEntityPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AnimateEntityPacket.java
//!
//! Packet ID: 158
//! Used to trigger custom entity animations from resource packs.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 158
///
/// Used to trigger an entity animation on specified runtime IDs.
/// This allows playing custom animations defined in resource packs.
///
/// ## Version History
/// - v419: Base format
/// - v465: Added stop_expression_version field
///
/// ## Example Usage
/// ```ignore
/// let packet = AnimateEntityPacket::offhand_swing(entity_id);
/// ```
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/AnimateEntityPacket.java
#[derive(Debug, Clone, Default)]
pub struct AnimateEntityPacket {
    /// Name of the animation to play (e.g., "animation.player.attack.rotations.offhand")
    pub animation: String,

    /// The entity state to move to when the animation finishes
    pub next_state: String,

    /// Molang expression to check if the animation needs to stop
    pub stop_expression: String,

    /// The molang stop expression version
    /// @since v465
    pub stop_expression_version: i32,

    /// Name of the animation controller to use
    pub controller: String,

    /// Time taken to blend out of the animation
    pub blend_out_time: f32,

    /// Runtime entity IDs to run the animation on
    pub runtime_entity_ids: Vec<u64>,
}

impl BedrockPacket for AnimateEntityPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::AnimateEntity
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for AnimateEntityPacket {
    fn packet_id() -> u32 {
        158
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_string(&self.animation);
        buf.write_string(&self.next_state);
        buf.write_string(&self.stop_expression);

        // v465+: stop_expression_version field
        if version >= 465 {
            buf.put_i32_le(self.stop_expression_version);
        }

        buf.write_string(&self.controller);
        buf.write_float_le(self.blend_out_time);

        // Write runtime entity IDs
        buf.write_unsigned_var_int(self.runtime_entity_ids.len() as u32);
        for &id in &self.runtime_entity_ids {
            buf.write_unsigned_var_long(id);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let animation = buf.read_string()?;
        let next_state = buf.read_string()?;
        let stop_expression = buf.read_string()?;

        // v465+: stop_expression_version field
        let stop_expression_version = if version >= 465 {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_i32_le()
        } else {
            0
        };

        let controller = buf.read_string()?;
        let blend_out_time = buf.read_float_le()?;

        // Read runtime entity IDs
        let count = buf.read_unsigned_var_int()? as usize;
        let mut runtime_entity_ids = Vec::with_capacity(count);
        for _ in 0..count {
            runtime_entity_ids.push(buf.read_unsigned_var_long()?);
        }

        Ok(Self {
            animation,
            next_state,
            stop_expression,
            stop_expression_version,
            controller,
            blend_out_time,
            runtime_entity_ids,
        })
    }
}

impl AnimateEntityPacket {
    /// Create a new AnimateEntityPacket
    pub fn new(
        animation: impl Into<String>,
        next_state: impl Into<String>,
        stop_expression: impl Into<String>,
        controller: impl Into<String>,
        blend_out_time: f32,
        runtime_entity_ids: Vec<u64>,
    ) -> Self {
        Self {
            animation: animation.into(),
            next_state: next_state.into(),
            stop_expression: stop_expression.into(),
            stop_expression_version: 0,
            controller: controller.into(),
            blend_out_time,
            runtime_entity_ids,
        }
    }

    /// Create an offhand swing animation packet
    ///
    /// Used when the player swings their offhand. This animation is part
    /// of the GeyserOptionalPack resource pack.
    pub fn offhand_swing(runtime_entity_id: u64) -> Self {
        Self {
            animation: "animation.player.attack.rotations.offhand".to_string(),
            next_state: "default".to_string(),
            stop_expression: "query.any_animation_finished".to_string(),
            stop_expression_version: 0,
            controller: "__runtime_controller".to_string(),
            blend_out_time: 0.0,
            runtime_entity_ids: vec![runtime_entity_id],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v419() {
        let original = AnimateEntityPacket::offhand_swing(12345);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AnimateEntityPacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.animation, "animation.player.attack.rotations.offhand");
        assert_eq!(decoded.next_state, "default");
        assert_eq!(decoded.stop_expression, "query.any_animation_finished");
        assert_eq!(decoded.controller, "__runtime_controller");
        assert_eq!(decoded.runtime_entity_ids, vec![12345]);
    }

    #[test]
    fn test_roundtrip_v465() {
        let mut original = AnimateEntityPacket::offhand_swing(12345);
        original.stop_expression_version = 17039360; // Molang version

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 465).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AnimateEntityPacket::deserialize(&mut read_buf, 465).unwrap();

        assert_eq!(decoded.stop_expression_version, 17039360);
    }

    #[test]
    fn test_multiple_entities() {
        let packet = AnimateEntityPacket::new(
            "animation.test",
            "default",
            "query.any_animation_finished",
            "__runtime_controller",
            0.5,
            vec![1, 2, 3, 4, 5],
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 465).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AnimateEntityPacket::deserialize(&mut read_buf, 465).unwrap();

        assert_eq!(decoded.runtime_entity_ids.len(), 5);
        assert_eq!(decoded.runtime_entity_ids, vec![1, 2, 3, 4, 5]);
    }
}
