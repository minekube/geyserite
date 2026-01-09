//! Custom skull block type
//!
//! Ported from: org/geysermc/geyser/registry/type/CustomSkull.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/CustomSkull.java

use crate::block::custom::{
    BoxComponent, CustomBlockComponents, CustomBlockData,
    CustomBlockPermutation, CustomBlockState, Transformation,
};

/// Custom skull block data
///
/// Ported from: org/geysermc/geyser/registry/type/CustomSkull.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/CustomSkull.java
#[derive(Debug, Clone)]
pub struct CustomSkull {
    /// Skin hash for this skull
    pub skin_hash: String,
    /// Custom block data for rendering
    pub custom_block_data: CustomBlockData,
}

impl CustomSkull {
    /// Property name for bits A (0-6)
    pub const BITS_A_PROPERTY: &'static str = "geyser_skull:bits_a";
    /// Property name for bits B (0-2)
    pub const BITS_B_PROPERTY: &'static str = "geyser_skull:bits_b";

    /// Rotation values for skull orientations
    const ROTATIONS: [i32; 4] = [0, -90, 180, 90];

    /// Create a new custom skull
    pub fn new(skin_hash: impl Into<String>) -> Self {
        let skin_hash = skin_hash.into();

        // Build permutations
        let mut permutations = Vec::new();
        Self::add_default_permutation(&mut permutations);
        Self::add_floor_permutations(&mut permutations);
        Self::add_wall_permutations(&mut permutations);

        // Build custom block data
        let custom_block_data = CustomBlockData::builder()
            .name(format!("player_skull_{}", skin_hash))
            .int_property(Self::BITS_A_PROPERTY, (0..=6).collect())
            .int_property(Self::BITS_B_PROPERTY, (0..=2).collect())
            .permutations(permutations)
            .build()
            .expect("Failed to build custom skull block data");

        Self {
            skin_hash,
            custom_block_data,
        }
    }

    /// Get the block state for a wall-mounted skull
    ///
    /// # Arguments
    /// * `wall_direction` - Wall direction in degrees (0=South, 90=West, 180=North, 270=East)
    pub fn get_wall_block_state(&self, wall_direction: i32) -> CustomBlockState {
        let direction = match wall_direction {
            0 => 2,   // South
            90 => 3,  // West
            180 => 0, // North
            270 => 1, // East
            _ => panic!("Unknown skull wall direction: {}", wall_direction),
        };

        CustomBlockState::new(&self.custom_block_data.name)
            .with_int(Self::BITS_A_PROPERTY, direction + 1)
            .with_int(Self::BITS_B_PROPERTY, 0)
    }

    /// Get the block state for a floor skull
    ///
    /// # Arguments
    /// * `floor_rotation` - Floor rotation (0-15)
    pub fn get_floor_block_state(&self, floor_rotation: i32) -> CustomBlockState {
        CustomBlockState::new(&self.custom_block_data.name)
            .with_int(Self::BITS_A_PROPERTY, (5 + floor_rotation) % 7)
            .with_int(Self::BITS_B_PROPERTY, (5 + floor_rotation) / 7)
    }

    /// Add the default permutation (hand-held skull)
    fn add_default_permutation(permutations: &mut Vec<CustomBlockPermutation>) {
        let mut components = CustomBlockComponents::default();
        components.geometry = Some("geometry.geyser.player_skull_hand".to_string());
        components.transformation = Some(Transformation {
            rotation: (0, 180, 0),
            scale: (1.0, 1.0, 1.0),
            translation: (0.0, 0.0, 0.0),
        });

        let condition = format!(
            "query.block_property('{}') == 0 && query.block_property('{}') == 0",
            Self::BITS_A_PROPERTY,
            Self::BITS_B_PROPERTY
        );
        permutations.push(CustomBlockPermutation::new(components, condition));
    }

    /// Add floor permutations (16 rotations split across properties)
    fn add_floor_permutations(permutations: &mut Vec<CustomBlockPermutation>) {
        let quadrant_names = ["a", "b", "c", "d"];

        for quadrant in 0..4 {
            for i in 0..4 {
                let floor_rotation = 4 * quadrant + i;

                let mut components = CustomBlockComponents::default();
                components.selection_box = Some(Self::floor_box());
                components.collision_box = Some(Self::floor_box());
                components.geometry = Some(format!(
                    "geometry.geyser.player_skull_floor_{}",
                    quadrant_names[i]
                ));
                components.transformation = Some(Transformation {
                    rotation: (0, Self::ROTATIONS[quadrant], 0),
                    scale: (1.0, 1.0, 1.0),
                    translation: (0.0, 0.0, 0.0),
                });

                let bits_a = (5 + floor_rotation as i32) % 7;
                let bits_b = (5 + floor_rotation as i32) / 7;
                let condition = format!(
                    "query.block_property('{}') == {} && query.block_property('{}') == {}",
                    Self::BITS_A_PROPERTY,
                    bits_a,
                    Self::BITS_B_PROPERTY,
                    bits_b
                );
                permutations.push(CustomBlockPermutation::new(components, condition));
            }
        }
    }

    /// Add wall permutations (4 directions)
    fn add_wall_permutations(permutations: &mut Vec<CustomBlockPermutation>) {
        for i in 0..4 {
            let mut components = CustomBlockComponents::default();
            components.selection_box = Some(Self::wall_box());
            components.collision_box = Some(Self::wall_box());
            components.geometry = Some("geometry.geyser.player_skull_wall".to_string());
            components.transformation = Some(Transformation {
                rotation: (0, Self::ROTATIONS[i], 0),
                scale: (1.0, 1.0, 1.0),
                translation: (0.0, 0.0, 0.0),
            });

            let condition = format!(
                "query.block_property('{}') == {} && query.block_property('{}') == {}",
                Self::BITS_A_PROPERTY,
                i + 1,
                Self::BITS_B_PROPERTY,
                0
            );
            permutations.push(CustomBlockPermutation::new(components, condition));
        }
    }

    /// Floor skull bounding box
    fn floor_box() -> BoxComponent {
        BoxComponent::new(-4.0, 0.0, -4.0, 8.0, 8.0, 8.0)
    }

    /// Wall skull bounding box
    fn wall_box() -> BoxComponent {
        BoxComponent::new(-4.0, 4.0, 0.0, 8.0, 8.0, 8.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::custom::PropertyValue;

    #[test]
    fn test_custom_skull_creation() {
        let skull = CustomSkull::new("abc123");
        assert_eq!(skull.skin_hash, "abc123");
        assert_eq!(skull.custom_block_data.name, "player_skull_abc123");
    }

    #[test]
    fn test_wall_block_state() {
        let skull = CustomSkull::new("test");

        // South wall
        let state = skull.get_wall_block_state(0);
        assert_eq!(
            state.property(CustomSkull::BITS_A_PROPERTY),
            Some(&PropertyValue::Integer(3))
        );

        // North wall
        let state = skull.get_wall_block_state(180);
        assert_eq!(
            state.property(CustomSkull::BITS_A_PROPERTY),
            Some(&PropertyValue::Integer(1))
        );
    }

    #[test]
    fn test_floor_block_state() {
        let skull = CustomSkull::new("test");

        let state = skull.get_floor_block_state(0);
        assert_eq!(
            state.property(CustomSkull::BITS_A_PROPERTY),
            Some(&PropertyValue::Integer(5))
        );
    }
}
