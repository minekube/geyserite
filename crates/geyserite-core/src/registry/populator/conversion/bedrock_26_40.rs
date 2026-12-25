//! What clients of Bedrock 26.40 and older get instead of newer content
//!
//! Ported from: org/geysermc/geyser/registry/populator/conversion/Bedrock26_40.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/conversion/Bedrock26_40.java

use super::{ConversionHelper, COLORS};

/// The stairs and slabs that replace the ones of concrete and wool, by color
const MATERIALS: [&str; 16] = [
    "smooth_quartz", "red_sandstone", "polished_granite", "prismarine_brick", "bamboo",
    "prismarine_brick", "granite", "andesite", "polished_andesite", "warped", "purpur",
    "prismarine", "cinnabar", "dark_prismarine", "crimson", "blackstone",
];

const BLOCKS: &[(&str, &str)] = &[
    ("poplar_sapling", "pale_oak_sapling"),
    ("orange_poplar_leaves", "acacia_leaves"),
    ("red_poplar_leaves", "mangrove_leaves"),
    ("yellow_poplar_leaves", "azalea_leaves"),
    ("poplar_log", "pale_oak_log"),
    ("stripped_poplar_log", "stripped_pale_oak_log"),
    ("poplar_wood", "pale_oak_wood"),
    ("stripped_poplar_wood", "stripped_pale_oak_wood"),
    ("poplar_planks", "pale_oak_planks"),
    ("poplar_stairs", "pale_oak_stairs"),
    ("poplar_slab", "pale_oak_slab"),
    ("poplar_wall_sign", "pale_oak_wall_sign"),
    ("poplar_hanging_sign", "pale_oak_hanging_sign"),
    ("poplar_wall_hanging_sign", "pale_oak_wall_hanging_sign"),
    ("poplar_button", "pale_oak_button"),
    ("poplar_pressure_plate", "pale_oak_pressure_plate"),
    ("poplar_door", "pale_oak_door"),
    ("poplar_fence", "pale_oak_fence"),
    ("poplar_fence_gate", "pale_oak_fence_gate"),
    ("poplar_trapdoor", "pale_oak_trapdoor"),
    ("poplar_shelf", "pale_oak_shelf"),
    ("red_shrub", "bush"),
];

pub(super) fn helper(parent: &'static ConversionHelper) -> ConversionHelper {
    let mut helper = ConversionHelper::with_parent(parent);
    for (color, material) in COLORS.into_iter().zip(MATERIALS) {
        for base in ["concrete", "wool"] {
            let stairs = format!("{color}_{base}_stairs");
            let fallback = format!("{material}_stairs");
            // Bedrock <3
            let bedrock_fallback = match material {
                "prismarine_brick" => "prismarine_bricks_stairs",
                _ => &fallback,
            };
            helper.renamed_block((&stairs, bedrock_fallback), (&stairs, &fallback));
            helper.block(&format!("{color}_{base}_slab"), &format!("{material}_slab"));
            helper.block_only(
                &format!("{color}_{base}_double_slab"),
                &format!("{material}_double_slab"),
            );
        }
        helper.item(&format!("{color}_cushion"), &format!("{color}_carpet"));
    }

    helper.renamed_block(
        ("poplar_standing_sign", "pale_oak_standing_sign"),
        ("poplar_sign", "pale_oak_sign"),
    );
    for (new, fallback) in BLOCKS {
        helper.block(new, fallback);
    }
    helper.block_only("poplar_double_slab", "pale_oak_double_slab");
    helper.item("poplar_boat", "pale_oak_boat");
    helper.item("poplar_chest_boat", "pale_oak_chest_boat");
    helper.block_without_states("shelf_mushroom", "oak_planks");
    helper.block_without_states("straw_bed", "yellow_carpet");

    helper.removed_states(|block| block.contains("_stairs"), &["minecraft:corner"]);
    helper.removed_states(
        |block| {
            (block.contains("_fence") && !block.contains("_fence_gate"))
                || block.contains("glass_pane")
                || block.contains("_bars")
                || block == "minecraft:trip_wire"
        },
        &[
            "minecraft:connection_north",
            "minecraft:connection_east",
            "minecraft:connection_south",
            "minecraft:connection_west",
        ],
    );
    helper
}
