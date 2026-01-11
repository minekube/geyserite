//! Java block state trait
//!
//! Ported from: org/geysermc/geyser/api/block/custom/nonvanilla/JavaBlockState.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/nonvanilla/JavaBlockState.java

use super::JavaBoundingBox;

/// Represents a Java block state
///
/// Ported from: org/geysermc/geyser/api/block/custom/nonvanilla/JavaBlockState.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/nonvanilla/JavaBlockState.java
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

    /// Gets the pick item of the block state (deprecated, sent by Java server)
    #[deprecated]
    fn pick_item(&self) -> Option<&str>;

    /// Gets the piston behavior of the block state
    fn piston_behavior(&self) -> Option<&str>;

    /// Gets whether the block state has a block entity (deprecated, use piston_behavior instead)
    #[deprecated]
    fn has_block_entity(&self) -> bool;
}

/// Builder for JavaBlockState
pub trait JavaBlockStateBuilder {
    /// Set identifier
    fn identifier(&mut self, identifier: String) -> &mut Self;

    /// Set java id
    fn java_id(&mut self, java_id: i32) -> &mut Self;

    /// Set state group id
    fn state_group_id(&mut self, state_group_id: i32) -> &mut Self;

    /// Set block hardness
    fn block_hardness(&mut self, block_hardness: f32) -> &mut Self;

    /// Set waterlogged
    fn waterlogged(&mut self, waterlogged: bool) -> &mut Self;

    /// Set collision
    fn collision(&mut self, collision: Vec<JavaBoundingBox>) -> &mut Self;

    /// Set can break with hand
    fn can_break_with_hand(&mut self, can_break_with_hand: bool) -> &mut Self;

    /// Set pick item (deprecated)
    #[deprecated]
    fn pick_item(&mut self, pick_item: Option<String>) -> &mut Self;

    /// Set piston behavior
    fn piston_behavior(&mut self, piston_behavior: Option<String>) -> &mut Self;

    /// Set has block entity (deprecated, use piston_behavior instead)
    #[deprecated]
    fn has_block_entity(&mut self, has_block_entity: bool) -> &mut Self;

    /// Build the JavaBlockState
    fn build(&self) -> Box<dyn JavaBlockState>;
}
