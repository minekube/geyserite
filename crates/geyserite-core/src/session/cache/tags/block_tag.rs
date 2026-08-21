//! Block tags
//!
//! Ported from: org/geysermc/geyser/session/cache/tags/BlockTag.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/tags/BlockTag.java
//!
//! Lists vanilla block tags used for block categorization.
//!
//! Scope note: this catalog is a curated subset of Java's full `BlockTag.java` (which lists
//! ~230+ constants), not a 1:1 port of every entry - that predates this file's most recent
//! sync and is a pre-existing gap unrelated to any specific commit. This sync (from
//! GeyserMC/Geyser@7ccf9d3a0..ee8e3d5c0, the 26.1 diamond merge) adds exactly the tag
//! identifiers that diff introduced, and confirms the tags that diff *removed* from Java were
//! never present here to begin with (see `test_removed_tags_were_never_present`). It does not
//! attempt to backfill the rest of the pre-existing gap - that's a separate, larger task.

/// Block tag reference
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BlockTag {
    /// Tag name (e.g., "wool", "planks")
    pub name: String,
}

impl BlockTag {
    /// Create a new block tag
    pub const fn new_static(_name: &'static str) -> Self {
        Self {
            name: String::new(), // Will be replaced at runtime
        }
    }

    /// Create a new block tag
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    /// Get the full identifier (minecraft:name)
    pub fn identifier(&self) -> String {
        format!("minecraft:{}", self.name)
    }
}

// Common block tags
impl BlockTag {
    pub fn wool() -> Self { Self::new("wool") }
    pub fn planks() -> Self { Self::new("planks") }
    pub fn stone_bricks() -> Self { Self::new("stone_bricks") }
    pub fn wooden_buttons() -> Self { Self::new("wooden_buttons") }
    pub fn stone_buttons() -> Self { Self::new("stone_buttons") }
    pub fn buttons() -> Self { Self::new("buttons") }
    pub fn wool_carpets() -> Self { Self::new("wool_carpets") }
    pub fn wooden_doors() -> Self { Self::new("wooden_doors") }
    pub fn wooden_stairs() -> Self { Self::new("wooden_stairs") }
    pub fn wooden_slabs() -> Self { Self::new("wooden_slabs") }
    pub fn wooden_fences() -> Self { Self::new("wooden_fences") }
    pub fn fence_gates() -> Self { Self::new("fence_gates") }
    pub fn doors() -> Self { Self::new("doors") }
    pub fn saplings() -> Self { Self::new("saplings") }
    pub fn logs() -> Self { Self::new("logs") }
    pub fn logs_that_burn() -> Self { Self::new("logs_that_burn") }
    pub fn sand() -> Self { Self::new("sand") }
    pub fn slabs() -> Self { Self::new("slabs") }
    pub fn walls() -> Self { Self::new("walls") }
    pub fn stairs() -> Self { Self::new("stairs") }
    pub fn anvil() -> Self { Self::new("anvil") }
    pub fn rails() -> Self { Self::new("rails") }
    pub fn leaves() -> Self { Self::new("leaves") }
    pub fn prevents_nearby_leaf_decay() -> Self { Self::new("prevents_nearby_leaf_decay") }
    pub fn trapdoors() -> Self { Self::new("trapdoors") }
    pub fn small_flowers() -> Self { Self::new("small_flowers") }
    pub fn flowers() -> Self { Self::new("flowers") }
    pub fn beds() -> Self { Self::new("beds") }
    pub fn fences() -> Self { Self::new("fences") }
    pub fn candles() -> Self { Self::new("candles") }
    pub fn gold_ores() -> Self { Self::new("gold_ores") }
    pub fn iron_ores() -> Self { Self::new("iron_ores") }
    pub fn diamond_ores() -> Self { Self::new("diamond_ores") }
    pub fn coal_ores() -> Self { Self::new("coal_ores") }
    pub fn copper_ores() -> Self { Self::new("copper_ores") }
    pub fn dirt() -> Self { Self::new("dirt") }
    pub fn mud() -> Self { Self::new("mud") }
    pub fn moss_blocks() -> Self { Self::new("moss_blocks") }
    pub fn grass_blocks() -> Self { Self::new("grass_blocks") }
    pub fn terracotta() -> Self { Self::new("terracotta") }
    pub fn shulker_boxes() -> Self { Self::new("shulker_boxes") }
    pub fn signs() -> Self { Self::new("signs") }
    pub fn all_signs() -> Self { Self::new("all_signs") }
    pub fn banners() -> Self { Self::new("banners") }
    pub fn flower_pots() -> Self { Self::new("flower_pots") }
    pub fn ice() -> Self { Self::new("ice") }
    pub fn valid_spawn() -> Self { Self::new("valid_spawn") }
    pub fn coral_blocks() -> Self { Self::new("coral_blocks") }
    pub fn dragon_immune() -> Self { Self::new("dragon_immune") }
    pub fn wither_immune() -> Self { Self::new("wither_immune") }
    pub fn beehives() -> Self { Self::new("beehives") }
    pub fn crops() -> Self { Self::new("crops") }
    pub fn fire() -> Self { Self::new("fire") }
    pub fn beacon_base_blocks() -> Self { Self::new("beacon_base_blocks") }
    pub fn climbable() -> Self { Self::new("climbable") }
    pub fn campfires() -> Self { Self::new("campfires") }
    pub fn snow() -> Self { Self::new("snow") }
    
    // Mineable tags
    pub fn mineable_axe() -> Self { Self::new("mineable/axe") }
    pub fn mineable_hoe() -> Self { Self::new("mineable/hoe") }
    pub fn mineable_pickaxe() -> Self { Self::new("mineable/pickaxe") }
    pub fn mineable_shovel() -> Self { Self::new("mineable/shovel") }
    
    // Tool requirement tags
    pub fn needs_diamond_tool() -> Self { Self::new("needs_diamond_tool") }
    pub fn needs_iron_tool() -> Self { Self::new("needs_iron_tool") }
    pub fn needs_stone_tool() -> Self { Self::new("needs_stone_tool") }
    
    // Spawnable on tags
    pub fn animals_spawnable_on() -> Self { Self::new("animals_spawnable_on") }
    pub fn foxes_spawnable_on() -> Self { Self::new("foxes_spawnable_on") }
    pub fn wolves_spawnable_on() -> Self { Self::new("wolves_spawnable_on") }
    
    // Misc
    pub fn replaceable() -> Self { Self::new("replaceable") }
    pub fn air() -> Self { Self::new("air") }
    pub fn dampens_vibrations() -> Self { Self::new("dampens_vibrations") }
    pub fn soul_fire_base_blocks() -> Self { Self::new("soul_fire_base_blocks") }
    pub fn piglin_repellents() -> Self { Self::new("piglin_repellents") }
    pub fn hoglin_repellents() -> Self { Self::new("hoglin_repellents") }
    pub fn strider_warm_blocks() -> Self { Self::new("strider_warm_blocks") }
    pub fn fall_damage_resetting() -> Self { Self::new("fall_damage_resetting") }
    pub fn enchantment_power_provider() -> Self { Self::new("enchantment_power_provider") }

    // Substrate / placement-support tags
    // Added in GeyserMC/Geyser@7ccf9d3a0..ee8e3d5c0 (26.1 diamond merge). Java's diff also
    // removed a handful of older tags this port never had (`bamboo_plantable_on`,
    // `mushroom_grow_block`, `small_dripleaf_placeable`, `big_dripleaf_placeable`,
    // `dry_vegetation_may_place_on`, `snow_layer_cannot_survive_on`,
    // `snow_layer_can_survive_on`) - those are no-ops here since this catalog never listed them.
    pub fn substrate_overworld() -> Self { Self::new("substrate_overworld") }
    pub fn beneath_tree_podzol_replaceable() -> Self { Self::new("beneath_tree_podzol_replaceable") }
    pub fn beneath_bamboo_podzol_replaceable() -> Self { Self::new("beneath_bamboo_podzol_replaceable") }
    pub fn cannot_replace_below_tree_trunk() -> Self { Self::new("cannot_replace_below_tree_trunk") }
    /// Blocks that a Java sulfur spike may replace while growing.
    ///
    /// Matches `BlockTag.SULFUR_SPIKE_REPLACEABLE_BLOCKS` added for Minecraft Java 26.2.
    pub fn sulfur_spike_replaceable_blocks() -> Self { Self::new("sulfur_spike_replaceable_blocks") }
    pub fn ice_spike_replaceable() -> Self { Self::new("ice_spike_replaceable") }
    pub fn forest_rock_can_place_on() -> Self { Self::new("forest_rock_can_place_on") }
    pub fn huge_brown_mushroom_can_place_on() -> Self { Self::new("huge_brown_mushroom_can_place_on") }
    pub fn huge_red_mushroom_can_place_on() -> Self { Self::new("huge_red_mushroom_can_place_on") }
    pub fn enables_bubble_column_drag_down() -> Self { Self::new("enables_bubble_column_drag_down") }
    pub fn enables_bubble_column_push_up() -> Self { Self::new("enables_bubble_column_push_up") }
    pub fn supports_vegetation() -> Self { Self::new("supports_vegetation") }
    pub fn supports_dry_vegetation() -> Self { Self::new("supports_dry_vegetation") }
    pub fn supports_crops() -> Self { Self::new("supports_crops") }
    pub fn supports_stem_crops() -> Self { Self::new("supports_stem_crops") }
    pub fn supports_stem_fruit() -> Self { Self::new("supports_stem_fruit") }
    pub fn supports_pumpkin_stem() -> Self { Self::new("supports_pumpkin_stem") }
    pub fn supports_melon_stem() -> Self { Self::new("supports_melon_stem") }
    pub fn supports_pumpkin_stem_fruit() -> Self { Self::new("supports_pumpkin_stem_fruit") }
    pub fn supports_melon_stem_fruit() -> Self { Self::new("supports_melon_stem_fruit") }
    pub fn supports_sugar_cane() -> Self { Self::new("supports_sugar_cane") }
    pub fn supports_sugar_cane_adjacently() -> Self { Self::new("supports_sugar_cane_adjacently") }
    pub fn supports_bamboo() -> Self { Self::new("supports_bamboo") }
    pub fn supports_small_dripleaf() -> Self { Self::new("supports_small_dripleaf") }
    pub fn supports_big_dripleaf() -> Self { Self::new("supports_big_dripleaf") }
    pub fn supports_cactus() -> Self { Self::new("supports_cactus") }
    pub fn supports_chorus_plant() -> Self { Self::new("supports_chorus_plant") }
    pub fn supports_chorus_flower() -> Self { Self::new("supports_chorus_flower") }
    pub fn supports_nether_sprouts() -> Self { Self::new("supports_nether_sprouts") }
    pub fn supports_azalea() -> Self { Self::new("supports_azalea") }
    pub fn supports_warped_fungus() -> Self { Self::new("supports_warped_fungus") }
    pub fn supports_crimson_fungus() -> Self { Self::new("supports_crimson_fungus") }
    pub fn supports_mangrove_propagule() -> Self { Self::new("supports_mangrove_propagule") }
    pub fn supports_hanging_mangrove_propagule() -> Self { Self::new("supports_hanging_mangrove_propagule") }
    pub fn supports_nether_wart() -> Self { Self::new("supports_nether_wart") }
    pub fn supports_crimson_roots() -> Self { Self::new("supports_crimson_roots") }
    pub fn supports_warped_roots() -> Self { Self::new("supports_warped_roots") }
    pub fn supports_wither_rose() -> Self { Self::new("supports_wither_rose") }
    pub fn supports_cocoa() -> Self { Self::new("supports_cocoa") }
    pub fn supports_lily_pad() -> Self { Self::new("supports_lily_pad") }
    pub fn supports_frogspawn() -> Self { Self::new("supports_frogspawn") }
    pub fn support_override_cactus_flower() -> Self { Self::new("support_override_cactus_flower") }
    pub fn support_override_snow_layer() -> Self { Self::new("support_override_snow_layer") }
    pub fn cannot_support_snow_layer() -> Self { Self::new("cannot_support_snow_layer") }
    pub fn cannot_support_seagrass() -> Self { Self::new("cannot_support_seagrass") }
    pub fn cannot_support_kelp() -> Self { Self::new("cannot_support_kelp") }
    pub fn overrides_mushroom_light_requirement() -> Self { Self::new("overrides_mushroom_light_requirement") }
    pub fn grows_crops() -> Self { Self::new("grows_crops") }
}

/// List of all standard block tag names
pub const ALL_BLOCK_TAGS: &[&str] = &[
    "wool", "planks", "stone_bricks", "wooden_buttons", "stone_buttons",
    "buttons", "wool_carpets", "wooden_doors", "wooden_stairs", "wooden_slabs",
    "wooden_fences", "fence_gates", "doors", "saplings", "logs", "logs_that_burn",
    "sand", "slabs", "walls", "stairs", "anvil", "rails", "leaves", "prevents_nearby_leaf_decay",
    "trapdoors",
    "small_flowers", "flowers", "beds", "fences", "candles", "gold_ores",
    "iron_ores", "diamond_ores", "coal_ores", "copper_ores", "dirt", "mud", "moss_blocks",
    "grass_blocks", "terracotta",
    "shulker_boxes", "signs", "all_signs", "banners", "flower_pots", "ice",
    "valid_spawn", "coral_blocks", "dragon_immune", "wither_immune", "beehives",
    "crops", "fire", "beacon_base_blocks", "climbable", "campfires", "snow",
    "mineable/axe", "mineable/hoe", "mineable/pickaxe", "mineable/shovel",
    "needs_diamond_tool", "needs_iron_tool", "needs_stone_tool",
    "animals_spawnable_on", "foxes_spawnable_on", "wolves_spawnable_on",
    "replaceable", "air", "dampens_vibrations", "soul_fire_base_blocks",
    "piglin_repellents", "hoglin_repellents", "strider_warm_blocks",
    "fall_damage_resetting", "enchantment_power_provider",
    // Substrate / placement-support tags added in the 26.1 diamond merge
    "substrate_overworld", "beneath_tree_podzol_replaceable", "beneath_bamboo_podzol_replaceable",
    "cannot_replace_below_tree_trunk", "sulfur_spike_replaceable_blocks", "ice_spike_replaceable", "forest_rock_can_place_on",
    "huge_brown_mushroom_can_place_on", "huge_red_mushroom_can_place_on",
    "enables_bubble_column_drag_down", "enables_bubble_column_push_up", "supports_vegetation",
    "supports_dry_vegetation", "supports_crops", "supports_stem_crops", "supports_stem_fruit",
    "supports_pumpkin_stem", "supports_melon_stem", "supports_pumpkin_stem_fruit",
    "supports_melon_stem_fruit", "supports_sugar_cane", "supports_sugar_cane_adjacently",
    "supports_bamboo", "supports_small_dripleaf", "supports_big_dripleaf", "supports_cactus",
    "supports_chorus_plant", "supports_chorus_flower", "supports_nether_sprouts",
    "supports_azalea", "supports_warped_fungus", "supports_crimson_fungus",
    "supports_mangrove_propagule", "supports_hanging_mangrove_propagule", "supports_nether_wart",
    "supports_crimson_roots", "supports_warped_roots", "supports_wither_rose", "supports_cocoa",
    "supports_lily_pad", "supports_frogspawn", "support_override_cactus_flower",
    "support_override_snow_layer", "cannot_support_snow_layer", "cannot_support_seagrass",
    "cannot_support_kelp", "overrides_mushroom_light_requirement", "grows_crops",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_block_tag() {
        let tag = BlockTag::wool();
        assert_eq!(tag.name, "wool");
        assert_eq!(tag.identifier(), "minecraft:wool");
    }

    #[test]
    fn test_mineable_tag() {
        let tag = BlockTag::mineable_pickaxe();
        assert_eq!(tag.name, "mineable/pickaxe");
    }

    #[test]
    fn test_all_tags_list() {
        assert!(ALL_BLOCK_TAGS.contains(&"wool"));
        assert!(ALL_BLOCK_TAGS.contains(&"mineable/axe"));
    }

    /// New tag identifiers introduced by GeyserMC/Geyser@7ccf9d3a0..ee8e3d5c0's `BlockTag.java`
    /// diff (the 26.1 diamond merge).
    #[test]
    fn test_26_1_diamond_merge_tags() {
        assert_eq!(BlockTag::prevents_nearby_leaf_decay().identifier(), "minecraft:prevents_nearby_leaf_decay");
        assert_eq!(BlockTag::mud().identifier(), "minecraft:mud");
        assert_eq!(BlockTag::moss_blocks().identifier(), "minecraft:moss_blocks");
        assert_eq!(BlockTag::grass_blocks().identifier(), "minecraft:grass_blocks");
        assert_eq!(BlockTag::substrate_overworld().identifier(), "minecraft:substrate_overworld");
        assert_eq!(BlockTag::grows_crops().identifier(), "minecraft:grows_crops");
        assert_eq!(BlockTag::supports_lily_pad().identifier(), "minecraft:supports_lily_pad");

        for name in [
            "prevents_nearby_leaf_decay", "mud", "moss_blocks", "grass_blocks",
            "substrate_overworld", "beneath_tree_podzol_replaceable",
            "beneath_bamboo_podzol_replaceable", "cannot_replace_below_tree_trunk",
            "ice_spike_replaceable", "forest_rock_can_place_on",
            "huge_brown_mushroom_can_place_on", "huge_red_mushroom_can_place_on",
            "enables_bubble_column_drag_down", "enables_bubble_column_push_up",
            "supports_vegetation", "supports_dry_vegetation", "supports_crops",
            "supports_stem_crops", "supports_stem_fruit", "supports_pumpkin_stem",
            "supports_melon_stem", "supports_pumpkin_stem_fruit", "supports_melon_stem_fruit",
            "supports_sugar_cane", "supports_sugar_cane_adjacently", "supports_bamboo",
            "supports_small_dripleaf", "supports_big_dripleaf", "supports_cactus",
            "supports_chorus_plant", "supports_chorus_flower", "supports_nether_sprouts",
            "supports_azalea", "supports_warped_fungus", "supports_crimson_fungus",
            "supports_mangrove_propagule", "supports_hanging_mangrove_propagule",
            "supports_nether_wart", "supports_crimson_roots", "supports_warped_roots",
            "supports_wither_rose", "supports_cocoa", "supports_lily_pad", "supports_frogspawn",
            "support_override_cactus_flower", "support_override_snow_layer",
            "cannot_support_snow_layer", "cannot_support_seagrass", "cannot_support_kelp",
            "overrides_mushroom_light_requirement", "grows_crops",
        ] {
            assert!(ALL_BLOCK_TAGS.contains(&name), "missing tag: {name}");
        }
    }

    /// `BlockTag.SULFUR_SPIKE_REPLACEABLE_BLOCKS`, introduced by the 26.2 Chaos Cubed merge,
    /// must be addressable by the tag cache when the Java server supplies its entries.
    #[test]
    fn test_26_2_sulfur_spike_replaceable_blocks_tag() {
        let tag = BlockTag::sulfur_spike_replaceable_blocks();
        assert_eq!(tag.identifier(), "minecraft:sulfur_spike_replaceable_blocks");
        assert!(ALL_BLOCK_TAGS.contains(&"sulfur_spike_replaceable_blocks"));
    }

    /// Tags removed by the same Java diff that this port never had in its (pre-existing, partial)
    /// catalog - confirms removing them from Java is a no-op here, not a regression.
    #[test]
    fn test_removed_tags_were_never_present() {
        for name in [
            "bamboo_plantable_on", "mushroom_grow_block", "small_dripleaf_placeable",
            "big_dripleaf_placeable", "dry_vegetation_may_place_on",
            "snow_layer_cannot_survive_on", "snow_layer_can_survive_on",
        ] {
            assert!(!ALL_BLOCK_TAGS.contains(&name), "unexpectedly present: {name}");
        }
    }
}
