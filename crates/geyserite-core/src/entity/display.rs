//! Display entity implementations
//!
//! Ported from: org/geysermc/geyser/entity/type/DisplayBaseEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/DisplayBaseEntity.java
//!
//! Also includes:
//! - org/geysermc/geyser/entity/type/TextDisplayEntity.java
//!
//! Display entities in Java (TextDisplay, BlockDisplay, ItemDisplay) don't exist
//! natively in Bedrock. Geyser renders TextDisplay using an armor stand with
//! a nametag. BlockDisplay and ItemDisplay are not fully implemented.

use std::sync::atomic::{AtomicU32, Ordering};

use parking_lot::RwLock;

use crate::entity::base::{EntityBase, Vec3f};
use crate::session::GeyserSession;
use crate::translator::text::convert_message;

/// Height offset per line of text in a text display entity when rendered
/// as an armor stand nametag on Bedrock Edition.
///
/// This value was empirically adjusted to match Java Edition's multi-line text
/// centering behavior.
///
/// Updated in upstream c4d1fbf68 to 0.1414f
const LINE_HEIGHT_OFFSET: f32 = 0.1414;

/// Base display entity
///
/// Ported from: org/geysermc/geyser/entity/type/DisplayBaseEntity.java
pub struct DisplayBaseEntity {
    /// Base entity data
    pub base: EntityBase,
    /// Java entity ID
    pub java_id: i32,
    /// UUID
    pub uuid: uuid::Uuid,
    /// Base translation offset
    base_translation: RwLock<Option<(f32, f32, f32)>>,
}

impl DisplayBaseEntity {
    /// Create a new display base entity
    pub fn new(
        java_id: i32,
        bedrock_id: u64,
        uuid: uuid::Uuid,
        x: f64,
        y: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
    ) -> Self {
        let base = EntityBase::with_position(bedrock_id, Vec3f::new(x as f32, y as f32, z as f32));
        base.set_rotation(yaw, pitch, head_yaw);
        base.set_entity_id(java_id);
        base.set_uuid(uuid);

        Self {
            base,
            java_id,
            uuid,
            base_translation: RwLock::new(None),
        }
    }

    /// Set the translation offset
    ///
    /// Based on DisplayBaseEntity.setTranslation()
    pub fn set_translation(&self, x: f32, y: f32, z: f32) {
        *self.base_translation.write() = Some((x, y, z));
    }

    /// Get the base translation offset
    pub fn base_translation(&self) -> Option<(f32, f32, f32)> {
        *self.base_translation.read()
    }
}

impl std::fmt::Debug for DisplayBaseEntity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisplayBaseEntity")
            .field("java_id", &self.java_id)
            .field("bedrock_id", &self.base.geyser_id())
            .field("base_translation", &*self.base_translation.read())
            .finish()
    }
}

/// Text display entity
///
/// Ported from: org/geysermc/geyser/entity/type/TextDisplayEntity.java
///
/// In Java, TextDisplay entities show floating text. In Bedrock, we render
/// this using an armor stand with a visible nametag. The hitbox is removed
/// and scale is set to 0 to make the armor stand invisible.
pub struct TextDisplayEntity {
    /// Base display entity
    display_base: DisplayBaseEntity,
    /// Number of lines in the text
    line_count: AtomicU32,
    /// The rendered text
    text: RwLock<String>,
    /// Position offset from entity definition, applied at construction time.
    ///
    /// This offset is added to the Y coordinate when creating the entity
    /// (see constructor where `y + offset` is passed to DisplayBaseEntity).
    /// The field is stored for reference but the offset is already applied
    /// to the display_base position, similar to how Java applies the offset
    /// in the TextDisplayEntity constructor via `context.position().up(offset)`.
    offset: f32,
}

impl TextDisplayEntity {
    /// Create a new text display entity
    pub fn new(
        java_id: i32,
        bedrock_id: u64,
        uuid: uuid::Uuid,
        x: f64,
        y: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        offset: f32,
    ) -> Self {
        Self {
            display_base: DisplayBaseEntity::new(
                java_id,
                bedrock_id,
                uuid,
                x,
                y + offset as f64,
                z,
                yaw,
                pitch,
                head_yaw,
            ),
            line_count: AtomicU32::new(0),
            text: RwLock::new(String::new()),
            offset,
        }
    }

    /// Get the base entity reference
    pub fn base(&self) -> &EntityBase {
        &self.display_base.base
    }

    /// Get the base display entity reference
    pub fn display_base(&self) -> &DisplayBaseEntity {
        &self.display_base
    }

    /// Calculate the Y offset based on line count
    ///
    /// In Java Edition, multi-line text displays are centered vertically.
    /// This value differs from the 0.1414f multiplier used in EntityUtils
    /// for text displays mounted on players, as this handles the base positioning
    /// rather than mount offset calculations.
    ///
    /// Updated in upstream c4d1fbf68 to return -0.6 + LINE_HEIGHT_OFFSET * lineCount
    pub fn calculate_line_offset(&self) -> f32 {
        let count = self.line_count.load(Ordering::Relaxed);
        if count == 0 {
            return 0.0;
        }
        -0.6 + LINE_HEIGHT_OFFSET * count as f32
    }

    /// Set the display text
    ///
    /// Based on TextDisplayEntity.setText()
    pub fn set_text(&self, session: &GeyserSession, text: &str) {
        // Convert the text for Bedrock display
        let converted = convert_message(text, &session.locale());
        *self.text.write() = converted.clone();

        // Calculate line count
        let previous_count = self.line_count.load(Ordering::Relaxed);
        let new_count = converted.lines().count() as u32;
        self.line_count.store(new_count, Ordering::Relaxed);

        // If line count changed, we need to update position
        if previous_count != new_count {
            // Position update would be handled by the caller
        }
    }

    /// Get the current text
    pub fn text(&self) -> String {
        self.text.read().clone()
    }

    /// Get the line count
    pub fn line_count(&self) -> u32 {
        self.line_count.load(Ordering::Relaxed)
    }

    /// Spawn the text display entity on Bedrock
    ///
    /// Sends an armor stand with specific metadata to display floating text.
    pub fn spawn(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::AddEntityPacket;
        use bedrock_protocol_rs::types::{EntityDataMap, EntityDataValue, EntityFlag};

        let pos = self.display_base.base.position();

        // Build metadata for the armor stand
        let mut metadata = EntityDataMap::default();
        // Nametag (the text display)
        // EntityDataTypes.NAME = 4
        metadata.set(4, EntityDataValue::String(self.text.read().clone()));
        // Scale to 0 to hide the armor stand model
        // EntityDataTypes.SCALE = 39
        metadata.set(39, EntityDataValue::Float(0.0));
        // Set ALWAYS_SHOW_NAME flag
        metadata.set_flag(EntityFlag::AlwaysShowName, true);

        let geyser_id = self.display_base.base.geyser_id();

        // Text displays use armor stands on Bedrock
        let mut packet = AddEntityPacket::new(
            geyser_id as i64,
            geyser_id,
            "minecraft:armor_stand",
        );
        packet.position = (
            pos.x,
            pos.y + self.calculate_line_offset(),
            pos.z,
        );
        packet.rotation = (
            self.display_base.base.pitch(),
            self.display_base.base.yaw(),
        );
        packet.head_rotation = self.display_base.base.head_yaw();
        packet.body_rotation = self.display_base.base.yaw();
        packet.metadata = metadata;

        session.send_packet(&packet);

        tracing::trace!(
            "Spawned text display entity {} at ({}, {}, {})",
            geyser_id,
            pos.x,
            pos.y,
            pos.z
        );
    }
}

impl std::fmt::Debug for TextDisplayEntity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextDisplayEntity")
            .field("display_base", &self.display_base)
            .field("line_count", &self.line_count.load(Ordering::Relaxed))
            .field("text", &*self.text.read())
            .finish()
    }
}

/// Interaction entity
///
/// Ported from: org/geysermc/geyser/entity/type/InteractionEntity.java
///
/// Interaction entities are invisible hitboxes that can be interacted with.
/// On Bedrock, we render them as invisible armor stands.
pub struct InteractionEntity {
    /// Base entity data
    pub base: EntityBase,
    /// Java entity ID
    pub java_id: i32,
    /// UUID
    pub uuid: uuid::Uuid,
    /// Entity width
    width: RwLock<f32>,
    /// Entity height
    height: RwLock<f32>,
    /// Whether to respond to interactions
    response: RwLock<bool>,
}

impl InteractionEntity {
    /// Create a new interaction entity
    pub fn new(
        java_id: i32,
        bedrock_id: u64,
        uuid: uuid::Uuid,
        x: f64,
        y: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
    ) -> Self {
        let base = EntityBase::with_position(bedrock_id, Vec3f::new(x as f32, y as f32, z as f32));
        base.set_rotation(yaw, pitch, head_yaw);
        base.set_entity_id(java_id);
        base.set_uuid(uuid);

        Self {
            base,
            java_id,
            uuid,
            width: RwLock::new(1.0),
            height: RwLock::new(1.0),
            response: RwLock::new(false),
        }
    }

    /// Set the width
    pub fn set_width(&self, width: f32) {
        *self.width.write() = width;
    }

    /// Set the height
    pub fn set_height(&self, height: f32) {
        *self.height.write() = height;
    }

    /// Set whether to respond to interactions
    pub fn set_response(&self, response: bool) {
        *self.response.write() = response;
    }

    /// Get the width
    pub fn width(&self) -> f32 {
        *self.width.read()
    }

    /// Get the height
    pub fn height(&self) -> f32 {
        *self.height.read()
    }

    /// Get whether to respond to interactions
    pub fn response(&self) -> bool {
        *self.response.read()
    }
}

impl std::fmt::Debug for InteractionEntity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InteractionEntity")
            .field("java_id", &self.java_id)
            .field("bedrock_id", &self.base.geyser_id())
            .field("width", &*self.width.read())
            .field("height", &*self.height.read())
            .field("response", &*self.response.read())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_display_base_entity_creation() {
        let entity = DisplayBaseEntity::new(
            1,
            100,
            uuid::Uuid::new_v4(),
            10.0,
            64.0,
            -20.0,
            45.0,
            0.0,
            45.0,
        );

        assert_eq!(entity.java_id, 1);
        assert_eq!(entity.base.geyser_id(), 100);
        assert!(entity.base_translation().is_none());
    }

    #[test]
    fn test_display_base_translation() {
        let entity = DisplayBaseEntity::new(
            1,
            100,
            uuid::Uuid::new_v4(),
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        );

        entity.set_translation(1.0, 2.0, 3.0);
        let translation = entity.base_translation();
        assert!(translation.is_some());
        let (x, y, z) = translation.unwrap();
        assert!((x - 1.0).abs() < 0.001);
        assert!((y - 2.0).abs() < 0.001);
        assert!((z - 3.0).abs() < 0.001);
    }

    #[test]
    fn test_text_display_entity_creation() {
        let entity = TextDisplayEntity::new(
            1,
            100,
            uuid::Uuid::new_v4(),
            10.0,
            64.0,
            -20.0,
            45.0,
            0.0,
            45.0,
            -0.5, // offset
        );

        assert_eq!(entity.display_base.java_id, 1);
        assert_eq!(entity.line_count(), 0);
    }

    #[test]
    fn test_text_display_line_offset() {
        let entity = TextDisplayEntity::new(
            1,
            100,
            uuid::Uuid::new_v4(),
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        );

        // Initially no lines
        assert!((entity.calculate_line_offset() - 0.0).abs() < 0.001);

        // Simulate setting line count
        // Per upstream c4d1fbf68, formula is now -0.6 + LINE_HEIGHT_OFFSET * lineCount
        entity.line_count.store(3, Ordering::Relaxed);
        let expected = -0.6 + LINE_HEIGHT_OFFSET * 3.0;
        assert!((entity.calculate_line_offset() - expected).abs() < 0.001);
    }

    #[test]
    fn test_interaction_entity_creation() {
        let entity = InteractionEntity::new(
            1,
            100,
            uuid::Uuid::new_v4(),
            10.0,
            64.0,
            -20.0,
            45.0,
            0.0,
            45.0,
        );

        assert_eq!(entity.java_id, 1);
        assert!((entity.width() - 1.0).abs() < 0.001);
        assert!((entity.height() - 1.0).abs() < 0.001);
        assert!(!entity.response());
    }

    #[test]
    fn test_interaction_entity_properties() {
        let entity = InteractionEntity::new(
            1,
            100,
            uuid::Uuid::new_v4(),
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        );

        entity.set_width(2.5);
        entity.set_height(3.0);
        entity.set_response(true);

        assert!((entity.width() - 2.5).abs() < 0.001);
        assert!((entity.height() - 3.0).abs() < 0.001);
        assert!(entity.response());
    }
}
