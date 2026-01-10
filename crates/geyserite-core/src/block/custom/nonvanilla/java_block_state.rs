//! Java block state for custom non-vanilla blocks
//!
//! Ported from: org/geysermc/geyser/api/block/custom/nonvanilla/JavaBlockState.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/nonvanilla/JavaBlockState.java

use super::JavaBoundingBox;

/// Represents a Java Edition block state for custom non-vanilla blocks
pub trait JavaBlockState: Send + Sync {
    /// Gets the identifier of the block state
    fn identifier(&self) -> &str;

    /// Gets the Java ID of the block state
    fn java_id(&self) -> i32;

    /// Gets the state group ID of the block state
    fn state_group_id(&self) -> i32;

    /// Gets the block hardness of the block state
    fn block_hardness(&self) -> f32;

    /// Gets whether the block state is waterlogged
    fn waterlogged(&self) -> bool;

    /// Gets the collision of the block state
    fn collision(&self) -> &[JavaBoundingBox];

    /// Gets whether the block state can be broken with hand
    fn can_break_with_hand(&self) -> bool;

    /// Gets the pick item of the block state
    ///
    /// # Deprecated
    /// The pick item is sent by the Java server
    #[deprecated(note = "The pick item is sent by the Java server")]
    fn pick_item(&self) -> Option<&str>;

    /// Gets the piston behavior of the block state
    fn piston_behavior(&self) -> Option<&str>;

    /// Gets whether the block state has a block entity
    ///
    /// # Deprecated
    /// Does not have an effect. If you were using this to set piston behavior,
    /// use `piston_behavior()` instead.
    #[deprecated(
        note = "Does not have an effect. Use piston_behavior() instead for piston behavior"
    )]
    fn has_block_entity(&self) -> bool;
}

/// Builder for constructing JavaBlockState instances
pub struct JavaBlockStateBuilder {
    identifier: String,
    java_id: i32,
    state_group_id: i32,
    block_hardness: f32,
    waterlogged: bool,
    collision: Vec<JavaBoundingBox>,
    can_break_with_hand: bool,
    pick_item: Option<String>,
    piston_behavior: Option<String>,
    has_block_entity: bool,
}

impl Default for JavaBlockStateBuilder {
    fn default() -> Self {
        Self {
            identifier: String::new(),
            java_id: 0,
            state_group_id: 0,
            block_hardness: 0.0,
            waterlogged: false,
            collision: Vec::new(),
            can_break_with_hand: false,
            pick_item: None,
            piston_behavior: None,
            has_block_entity: false,
        }
    }
}

impl JavaBlockStateBuilder {
    /// Creates a new builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the identifier
    pub fn identifier(mut self, identifier: impl Into<String>) -> Self {
        self.identifier = identifier.into();
        self
    }

    /// Sets the Java ID
    pub fn java_id(mut self, java_id: i32) -> Self {
        self.java_id = java_id;
        self
    }

    /// Sets the state group ID
    pub fn state_group_id(mut self, state_group_id: i32) -> Self {
        self.state_group_id = state_group_id;
        self
    }

    /// Sets the block hardness
    pub fn block_hardness(mut self, block_hardness: f32) -> Self {
        self.block_hardness = block_hardness;
        self
    }

    /// Sets whether the block is waterlogged
    pub fn waterlogged(mut self, waterlogged: bool) -> Self {
        self.waterlogged = waterlogged;
        self
    }

    /// Sets the collision boxes
    pub fn collision(mut self, collision: Vec<JavaBoundingBox>) -> Self {
        self.collision = collision;
        self
    }

    /// Sets whether the block can be broken with hand
    pub fn can_break_with_hand(mut self, can_break_with_hand: bool) -> Self {
        self.can_break_with_hand = can_break_with_hand;
        self
    }

    /// Sets the pick item
    ///
    /// # Deprecated
    /// The pick item is sent by the Java server
    #[deprecated(note = "The pick item is sent by the Java server")]
    #[allow(deprecated)]
    pub fn pick_item(mut self, pick_item: Option<String>) -> Self {
        self.pick_item = pick_item;
        self
    }

    /// Sets the piston behavior
    pub fn piston_behavior(mut self, piston_behavior: Option<String>) -> Self {
        self.piston_behavior = piston_behavior;
        self
    }

    /// Sets whether the block has a block entity
    ///
    /// # Deprecated
    /// Does not have an effect. Use `piston_behavior()` instead for piston behavior.
    #[deprecated(
        note = "Does not have an effect. Use piston_behavior() instead for piston behavior"
    )]
    #[allow(deprecated)]
    pub fn has_block_entity(mut self, has_block_entity: bool) -> Self {
        self.has_block_entity = has_block_entity;
        self
    }

    /// Builds the JavaBlockState
    pub fn build(self) -> JavaBlockStateImpl {
        JavaBlockStateImpl {
            identifier: self.identifier,
            java_id: self.java_id,
            state_group_id: self.state_group_id,
            block_hardness: self.block_hardness,
            waterlogged: self.waterlogged,
            collision: self.collision,
            can_break_with_hand: self.can_break_with_hand,
            pick_item: self.pick_item,
            piston_behavior: self.piston_behavior,
            has_block_entity: self.has_block_entity,
        }
    }
}

/// Implementation of JavaBlockState
#[derive(Debug, Clone)]
pub struct JavaBlockStateImpl {
    identifier: String,
    java_id: i32,
    state_group_id: i32,
    block_hardness: f32,
    waterlogged: bool,
    collision: Vec<JavaBoundingBox>,
    can_break_with_hand: bool,
    pick_item: Option<String>,
    piston_behavior: Option<String>,
    has_block_entity: bool,
}

impl JavaBlockState for JavaBlockStateImpl {
    fn identifier(&self) -> &str {
        &self.identifier
    }

    fn java_id(&self) -> i32 {
        self.java_id
    }

    fn state_group_id(&self) -> i32 {
        self.state_group_id
    }

    fn block_hardness(&self) -> f32 {
        self.block_hardness
    }

    fn waterlogged(&self) -> bool {
        self.waterlogged
    }

    fn collision(&self) -> &[JavaBoundingBox] {
        &self.collision
    }

    fn can_break_with_hand(&self) -> bool {
        self.can_break_with_hand
    }

    #[allow(deprecated)]
    fn pick_item(&self) -> Option<&str> {
        self.pick_item.as_deref()
    }

    fn piston_behavior(&self) -> Option<&str> {
        self.piston_behavior.as_deref()
    }

    #[allow(deprecated)]
    fn has_block_entity(&self) -> bool {
        self.has_block_entity
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builder() {
        let state = JavaBlockStateBuilder::new()
            .identifier("minecraft:stone")
            .java_id(1)
            .state_group_id(1)
            .block_hardness(1.5)
            .waterlogged(false)
            .collision(vec![JavaBoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)])
            .can_break_with_hand(false)
            .piston_behavior(Some("normal".to_string()))
            .build();

        assert_eq!(state.identifier(), "minecraft:stone");
        assert_eq!(state.java_id(), 1);
        assert_eq!(state.state_group_id(), 1);
        assert_eq!(state.block_hardness(), 1.5);
        assert!(!state.waterlogged());
        assert_eq!(state.collision().len(), 1);
        assert!(!state.can_break_with_hand());
        assert_eq!(state.piston_behavior(), Some("normal"));
    }

    #[test]
    fn test_waterlogged_block() {
        let state = JavaBlockStateBuilder::new()
            .identifier("minecraft:kelp")
            .java_id(100)
            .state_group_id(100)
            .waterlogged(true)
            .build();

        assert!(state.waterlogged());
    }

    #[test]
    fn test_breakable_with_hand() {
        let state = JavaBlockStateBuilder::new()
            .identifier("minecraft:dirt")
            .java_id(10)
            .state_group_id(10)
            .can_break_with_hand(true)
            .build();

        assert!(state.can_break_with_hand());
    }

    #[test]
    fn test_collision_boxes() {
        let boxes = vec![
            JavaBoundingBox::new(0.0, 0.0, 0.0, 0.5, 0.5, 0.5),
            JavaBoundingBox::new(0.5, 0.5, 0.5, 0.5, 0.5, 0.5),
        ];

        let state = JavaBlockStateBuilder::new()
            .identifier("minecraft:fence")
            .java_id(200)
            .state_group_id(200)
            .collision(boxes.clone())
            .build();

        assert_eq!(state.collision().len(), 2);
    }
}
