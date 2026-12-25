//! What clients of Bedrock 26.10 and 26.20 get instead of newer content
//!
//! Ported from: org/geysermc/geyser/registry/populator/conversion/ChaosCubedConverter.java
//!
//! Geyser dropped these versions, so the file is no longer in its main branch.

use super::ConversionHelper;

pub(super) fn helper(parent: &'static ConversionHelper) -> ConversionHelper {
    let mut helper = ConversionHelper::with_parent(parent);
    let families =
        [("sulfur", "yellow", "bamboo", "end_stone"), ("cinnabar", "red", "mangrove", "red_nether")];
    for (stone, color, wood, bricks) in families {
        for block in [stone.to_string(), format!("polished_{stone}"), format!("{stone}_brick")] {
            let full = if block.ends_with("_brick") { format!("{block}s") } else { block.clone() };
            helper.block(&full, &format!("{color}_concrete"));
            helper.block(&format!("{block}_slab"), &format!("{wood}_slab"));
            helper.block_only(&format!("{block}_double_slab"), &format!("{wood}_double_slab"));
            helper.block(&format!("{block}_stairs"), &format!("{wood}_stairs"));
            helper.block(&format!("{block}_wall"), &format!("{bricks}_brick_wall"));
        }
        helper.block(&format!("chiseled_{stone}"), &format!("{color}_concrete"));
    }
    helper.block_without_states("potent_sulfur", "yellow_concrete");
    helper.block("sulfur_spike", "pointed_dripstone");
    helper.item("sulfur_cube_bucket", "pufferfish_bucket");
    helper.item("sulfur_cube_spawn_egg", "slime_spawn_egg");
    helper.item("music_disc_bounce", "music_disc_blocks");
    helper
}
