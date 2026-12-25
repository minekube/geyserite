//! What clients of Bedrock 26.60 and older get instead of newer content
//!
//! Ported from: org/geysermc/geyser/registry/populator/conversion/Bedrock26_60.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/conversion/Bedrock26_60.java

use super::ConversionHelper;
use crate::entity::JavaEntityType;

const BLOCKS: &[(&str, &str)] = &[
    ("brittle_ice", "frosted_ice"),
    ("packed_ice_bricks", "prismarine_bricks"),
    ("packed_ice_brick_slab", "prismarine_brick_slab"),
    ("packed_ice_brick_wall", "prismarine_wall"),
    ("chiseled_packed_ice", "packed_ice"),
    ("snow_bricks", "quartz_bricks"),
    ("snow_brick_slab", "quartz_slab"),
    ("snow_brick_stairs", "quartz_stairs"),
    ("snow_brick_wall", "diorite_wall"),
    ("calcite_slab", "diorite_slab"),
    ("calcite_stairs", "diorite_stairs"),
    ("calcite_pillar", "quartz_pillar"),
    ("calcite_wall", "diorite_wall"),
    ("polished_calcite", "polished_diorite"),
    ("polished_calcite_slab", "polished_diorite_slab"),
    ("polished_calcite_stairs", "polished_diorite_stairs"),
    ("polished_calcite_wall", "diorite_wall"),
    ("polished_calcite_bricks", "quartz_bricks"),
    ("polished_calcite_brick_slab", "quartz_slab"),
    ("polished_calcite_brick_stairs", "quartz_stairs"),
    ("polished_calcite_brick_wall", "diorite_wall"),
    ("chiseled_soulshale", "warped_planks"),
];

const DOUBLE_SLABS: &[(&str, &str)] = &[
    ("packed_ice_brick_double_slab", "prismarine_brick_double_slab"),
    ("snow_brick_double_slab", "quartz_double_slab"),
    ("calcite_double_slab", "diorite_double_slab"),
    ("polished_calcite_double_slab", "polished_diorite_double_slab"),
    ("polished_calcite_brick_double_slab", "quartz_double_slab"),
];

pub(super) fn helper() -> ConversionHelper {
    let mut helper = ConversionHelper::default();
    for (new, fallback) in BLOCKS {
        helper.block(new, fallback);
    }
    helper.renamed_block(
        ("packed_ice_brick_stairs", "prismarine_bricks_stairs"),
        ("packed_ice_brick_stairs", "prismarine_brick_stairs"),
    );
    for (new, fallback) in DOUBLE_SLABS {
        helper.block_only(new, fallback);
    }
    helper.item("music_disc_flurry", "music_disc_wait");
    helper.item("ice_ball", "snowball");

    helper.removed_states(
        |block| matches!(block, "minecraft:unpowered_repeater" | "minecraft:powered_repeater"),
        &["locked"],
    );
    helper.removed_states(|block| block == "minecraft:scaffolding", &["bottom"]);

    helper.entity(JavaEntityType::Frostbite, JavaEntityType::Zombie);
    helper.entity(JavaEntityType::IceBall, JavaEntityType::Snowball);
    helper
}
