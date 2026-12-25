//! What clients of Bedrock 26.50 and older get instead of newer content
//!
//! Ported from: org/geysermc/geyser/registry/populator/conversion/Bedrock26_50.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/conversion/Bedrock26_50.java

use super::{ConversionHelper, StateChange};

pub(super) fn helper(parent: &'static ConversionHelper) -> ConversionHelper {
    let mut helper = ConversionHelper::with_parent(parent);
    helper.block("ice_crystal", "small_amethyst_bud");
    helper.states.push(StateChange {
        applies_to: |block| block == "minecraft:icicle",
        new_name: Some("minecraft:pointed_dripstone"),
        removed: &["attached_bit"],
    });
    helper.item("frostbite_spawn_egg", "zombie_spawn_egg");
    helper.item("icicle", "pointed_dripstone");

    helper.removed_states(
        |block| block == "minecraft:fire",
        &[
            "minecraft:connection_north",
            "minecraft:connection_east",
            "minecraft:connection_south",
            "minecraft:connection_west",
            "minecraft:connection_up",
        ],
    );
    helper.removed_states(
        |block| block == "minecraft:chorus_plant",
        &[
            "minecraft:connection_north",
            "minecraft:connection_east",
            "minecraft:connection_south",
            "minecraft:connection_west",
            "minecraft:connection_up",
            "minecraft:connection_down",
        ],
    );
    helper.removed_states(
        |block| block == "minecraft:redstone_wire",
        &["redstone_north", "redstone_east", "redstone_south", "redstone_west"],
    );
    helper
}
