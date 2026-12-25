//! Geyser Java block state implementation
//!
//! Ported from: org/geysermc/geyser/level/block/GeyserJavaBlockState.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserJavaBlockState.java

use geyserite_api::block::custom::nonvanilla::{JavaBlockState, JavaBoundingBox};

/// Geyser implementation of JavaBlockState
///
/// Ported from: org/geysermc/geyser/level/block/GeyserJavaBlockState.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserJavaBlockState.java
#[derive(Debug, Clone, PartialEq)]
pub struct GeyserJavaBlockState {
    identifier: String,
    java_id: i32,
    state_group_id: i32,
    block_hardness: f32,
    waterlogged: bool,
    collision: Vec<JavaBoundingBox>,
    can_break_with_hand: bool,
    piston_behavior: Option<String>,
}

impl GeyserJavaBlockState {
    /// Create a builder for GeyserJavaBlockState
    pub fn builder() -> Builder {
        Builder::new()
    }
}

impl JavaBlockState for GeyserJavaBlockState {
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

    /// Returns None - deprecated in Java Geyser, block picking handled elsewhere.
    fn pick_item(&self) -> Option<&str> {
        None
    }

    fn piston_behavior(&self) -> Option<&str> {
        self.piston_behavior.as_deref()
    }

    /// Matches Java: `GeyserJavaBlockState.hasBlockEntity()` is itself marked
    /// `@SuppressWarnings("removal")` and also unconditionally returns `false` - it's
    /// legacy/deprecated behavior kept for compatibility, not a real per-state field.
    /// (Java's `Builder.hasBlockEntity(boolean)` doesn't store a field either; it only
    /// has a side effect of defaulting `pistonBehavior` to `"BLOCK"` when unset.)
    fn has_block_entity(&self) -> bool {
        false
    }
}

/// Builder for GeyserJavaBlockState
pub struct Builder {
    identifier: Option<String>,
    java_id: i32,
    state_group_id: i32,
    block_hardness: f32,
    waterlogged: bool,
    collision: Vec<JavaBoundingBox>,
    can_break_with_hand: bool,
    piston_behavior: Option<String>,
}

impl Builder {
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            identifier: None,
            java_id: 0,
            state_group_id: 0,
            block_hardness: 0.0,
            waterlogged: false,
            collision: Vec::new(),
            can_break_with_hand: false,
            piston_behavior: None,
        }
    }

    /// Set identifier
    pub fn identifier(&mut self, identifier: String) -> &mut Self {
        self.identifier = Some(identifier);
        self
    }

    /// Set java id
    pub fn java_id(&mut self, java_id: i32) -> &mut Self {
        self.java_id = java_id;
        self
    }

    /// Set state group id
    pub fn state_group_id(&mut self, state_group_id: i32) -> &mut Self {
        self.state_group_id = state_group_id;
        self
    }

    /// Set block hardness
    pub fn block_hardness(&mut self, block_hardness: f32) -> &mut Self {
        self.block_hardness = block_hardness;
        self
    }

    /// Set waterlogged
    pub fn waterlogged(&mut self, waterlogged: bool) -> &mut Self {
        self.waterlogged = waterlogged;
        self
    }

    /// Set collision
    pub fn collision(&mut self, collision: Vec<JavaBoundingBox>) -> &mut Self {
        self.collision = collision;
        self
    }

    /// Set can break with hand
    pub fn can_break_with_hand(&mut self, can_break_with_hand: bool) -> &mut Self {
        self.can_break_with_hand = can_break_with_hand;
        self
    }

    /// Without an effect in Java too, the item is picked by the Java server
    #[deprecated]
    pub fn pick_item(&mut self, _pick_item: Option<String>) -> &mut Self {
        self
    }

    /// Set piston behavior
    pub fn piston_behavior(&mut self, piston_behavior: Option<String>) -> &mut Self {
        self.piston_behavior = piston_behavior;
        self
    }

    /// Set has block entity (deprecated)
    #[deprecated]
    pub fn has_block_entity(&mut self, has_block_entity: bool) -> &mut Self {
        // keep the current behavior
        if self.piston_behavior.is_none() && has_block_entity {
            self.piston_behavior = Some("BLOCK".to_string());
        }
        self
    }

    /// Build the JavaBlockState
    pub fn build(&self) -> Result<GeyserJavaBlockState, String> {
        let identifier = self.identifier.as_ref().ok_or("Identifier must be set")?.clone();

        Ok(GeyserJavaBlockState {
            identifier,
            java_id: self.java_id,
            state_group_id: self.state_group_id,
            block_hardness: self.block_hardness,
            waterlogged: self.waterlogged,
            collision: self.collision.clone(),
            can_break_with_hand: self.can_break_with_hand,
            piston_behavior: self.piston_behavior.clone(),
        })
    }
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}
