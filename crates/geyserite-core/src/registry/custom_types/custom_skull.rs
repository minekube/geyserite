//! A player head that is a custom block for Bedrock instead of an entity
//!
//! Ported from: org/geysermc/geyser/registry/type/CustomSkull.java

use std::sync::Arc;

use geyserite_api::block::custom::component::{
    BoxComponent, GeometryComponent, TransformationComponent,
};
use geyserite_api::block::custom::CustomBlockPermutation;

use crate::level::block::{
    GeyserCustomBlockComponents, GeyserCustomBlockComponentsBuilder, GeyserCustomBlockData,
    GeyserMaterialInstance,
};

const BITS_A: &str = "geyser_skull:bits_a";
const BITS_B: &str = "geyser_skull:bits_b";

/// Where a head looks to, for the walls and for each quarter of the 16 directions on the floor
const ROTATIONS: [i32; 4] = [0, -90, 180, 90];

#[derive(Debug)]
pub struct CustomSkull {
    pub skin_hash: String,
    pub block: Arc<GeyserCustomBlockData>,
}

impl CustomSkull {
    pub fn new(skin_hash: &str) -> Result<Self, String> {
        let material = GeyserMaterialInstance::builder()
            .texture(Some(format!("geyser.{skin_hash}_player_skin")))
            .render_method(Some("alpha_test".to_string()))
            .face_dimming(true)
            .ambient_occlusion_exponent(1.0)?
            .build();
        let components = GeyserCustomBlockComponents::builder()
            .destructible_by_mining(1.5)?
            .material_instance("*".to_string(), material)
            .light_dampening(0)?
            .place_air(true)
            .build();

        let mut permutations = vec![permutation(0, 0, components_of("hand", 180)?)];
        for rotation in 0..16 {
            let quarter = ["a", "b", "c", "d"][rotation as usize % 4];
            let floor = components_of(&format!("floor_{quarter}"), ROTATIONS[rotation as usize / 4])?;
            let floor = with_box(floor, BoxComponent::new(-4.0, 0.0, -4.0, 8.0, 8.0, 8.0))?;
            let (a, b) = floor_bits(rotation);
            permutations.push(permutation(a, b, floor));
        }
        for (wall, rotation) in (1..).zip(ROTATIONS) {
            let wall_box = BoxComponent::new(-4.0, 4.0, 0.0, 8.0, 8.0, 8.0);
            let components = with_box(components_of("wall", rotation)?, wall_box)?;
            permutations.push(permutation(wall, 0, components));
        }

        let block = GeyserCustomBlockData::builder()
            .name(format!("player_skull_{skin_hash}"))
            .components(components)
            // Exactly 21 states
            .int_property(BITS_A.to_string(), (0..=6).collect())
            .int_property(BITS_B.to_string(), (0..=2).collect())
            .permutations(permutations)
            .build()?;
        Ok(Self { skin_hash: skin_hash.to_string(), block })
    }

    pub fn identifier(&self) -> &str {
        self.block.identifier()
    }

    /// Ported from: `CustomSkull.getWallBlockState`
    pub fn wall_state(&self, degrees: i32) -> String {
        let direction = match degrees {
            90 => 3,  // West
            180 => 0, // North
            270 => 1, // East
            _ => 2,   // South
        };
        state(direction + 1, 0)
    }

    /// Ported from: `CustomSkull.getFloorBlockState`
    pub fn floor_state(&self, rotation: i32) -> String {
        let (a, b) = floor_bits(rotation);
        state(a, b)
    }
}

fn floor_bits(rotation: i32) -> (i32, i32) {
    ((5 + rotation) % 7, (5 + rotation) / 7)
}

/// The properties as they are written in the keys of `BlockMappings.custom_states`
fn state(a: i32, b: i32) -> String {
    format!("{BITS_A}={a},{BITS_B}={b}")
}

fn components_of(model: &str, rotation: i32) -> Result<GeyserCustomBlockComponentsBuilder, String> {
    let geometry = GeometryComponent::new(format!("geometry.geyser.player_skull_{model}"), None);
    let transformation =
        TransformationComponent::new(0, rotation, 0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0);
    GeyserCustomBlockComponents::builder().geometry(geometry).transformation(transformation)
}

fn with_box(
    components: GeyserCustomBlockComponentsBuilder,
    shape: BoxComponent,
) -> Result<GeyserCustomBlockComponentsBuilder, String> {
    components.selection_box(shape.clone())?.collision_boxes(vec![shape])
}

fn permutation(
    a: i32,
    b: i32,
    components: GeyserCustomBlockComponentsBuilder,
) -> CustomBlockPermutation {
    let condition =
        format!("query.block_property('{BITS_A}') == {a} && query.block_property('{BITS_B}') == {b}");
    CustomBlockPermutation::new(Box::new(components.build()), condition)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_to_place_a_head_is_a_state_of_its_own() {
        let skull = CustomSkull::new("abc").unwrap();
        assert_eq!(skull.identifier(), "geyser_custom:player_skull_abc");

        let floor = (0..16).map(|rotation| skull.floor_state(rotation));
        let walls = [0, 90, 180, 270].map(|degrees| skull.wall_state(degrees));
        let states: std::collections::HashSet<_> = floor.chain(walls).collect();
        assert_eq!(states.len(), 20);
        // The last one is for the head in a hand
        assert_eq!(skull.block.permutations().len(), 21);
        assert!(!states.contains(&state(0, 0)));
    }

    #[test]
    fn a_head_at_a_wall_looks_away_from_it() {
        let skull = CustomSkull::new("abc").unwrap();
        assert_eq!(skull.wall_state(180), "geyser_skull:bits_a=1,geyser_skull:bits_b=0");
        assert_eq!(skull.wall_state(0), "geyser_skull:bits_a=3,geyser_skull:bits_b=0");
        assert_eq!(skull.floor_state(2), "geyser_skull:bits_a=0,geyser_skull:bits_b=1");
    }
}
