//! Item tags
//!
//! Ported from: org/geysermc/geyser/session/cache/tags/ItemTag.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/tags/ItemTag.java
//!
//! Lists vanilla item tags used for item categorization. Full port of the target commit's
//! `ItemTag.java` (GeyserMC/Geyser@ee8e3d5c0, the 26.1 diamond merge) - unlike
//! `session::cache::tags::block_tag`, which was already a partial catalog before this sync and
//! is only synced incrementally here, this module had no existing Rust equivalent at all, so it
//! is ported in full rather than added as another partial catalog. Follows the same lightweight
//! string-based style as `block_tag` (not the `Tag<T>`/`JavaRegistryKey` machinery in `tag.rs`)
//! for consistency with its sibling file; wiring either catalog into live tag-cache lookups is a
//! separate task.

/// Item tag reference
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ItemTag {
    /// Tag name (e.g., "wool", "planks")
    pub name: String,
}

impl ItemTag {
    /// Create a new item tag
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    /// Get the full identifier (minecraft:name)
    pub fn identifier(&self) -> String {
        format!("minecraft:{}", self.name)
    }
}

impl ItemTag {
    pub fn wool() -> Self { Self::new("wool") }
    pub fn planks() -> Self { Self::new("planks") }
    pub fn stone_bricks() -> Self { Self::new("stone_bricks") }
    pub fn wooden_buttons() -> Self { Self::new("wooden_buttons") }
    pub fn wool_carpets() -> Self { Self::new("wool_carpets") }
    pub fn wooden_doors() -> Self { Self::new("wooden_doors") }
    pub fn wooden_stairs() -> Self { Self::new("wooden_stairs") }
    pub fn wooden_slabs() -> Self { Self::new("wooden_slabs") }
    pub fn wooden_fences() -> Self { Self::new("wooden_fences") }
    pub fn fence_gates() -> Self { Self::new("fence_gates") }
    pub fn wooden_pressure_plates() -> Self { Self::new("wooden_pressure_plates") }
    pub fn wooden_shelves() -> Self { Self::new("wooden_shelves") }
    pub fn saplings() -> Self { Self::new("saplings") }
    pub fn bamboo_blocks() -> Self { Self::new("bamboo_blocks") }
    pub fn oak_logs() -> Self { Self::new("oak_logs") }
    pub fn dark_oak_logs() -> Self { Self::new("dark_oak_logs") }
    pub fn pale_oak_logs() -> Self { Self::new("pale_oak_logs") }
    pub fn birch_logs() -> Self { Self::new("birch_logs") }
    pub fn acacia_logs() -> Self { Self::new("acacia_logs") }
    pub fn spruce_logs() -> Self { Self::new("spruce_logs") }
    pub fn mangrove_logs() -> Self { Self::new("mangrove_logs") }
    pub fn jungle_logs() -> Self { Self::new("jungle_logs") }
    pub fn cherry_logs() -> Self { Self::new("cherry_logs") }
    pub fn crimson_stems() -> Self { Self::new("crimson_stems") }
    pub fn warped_stems() -> Self { Self::new("warped_stems") }
    pub fn wart_blocks() -> Self { Self::new("wart_blocks") }
    pub fn logs_that_burn() -> Self { Self::new("logs_that_burn") }
    pub fn logs() -> Self { Self::new("logs") }
    pub fn sand() -> Self { Self::new("sand") }
    pub fn smelts_to_glass() -> Self { Self::new("smelts_to_glass") }
    pub fn walls() -> Self { Self::new("walls") }
    pub fn anvil() -> Self { Self::new("anvil") }
    pub fn rails() -> Self { Self::new("rails") }
    pub fn leaves() -> Self { Self::new("leaves") }
    pub fn wooden_trapdoors() -> Self { Self::new("wooden_trapdoors") }
    pub fn beds() -> Self { Self::new("beds") }
    pub fn soul_fire_base_blocks() -> Self { Self::new("soul_fire_base_blocks") }
    pub fn candles() -> Self { Self::new("candles") }
    pub fn dampens_vibrations() -> Self { Self::new("dampens_vibrations") }
    pub fn gold_ores() -> Self { Self::new("gold_ores") }
    pub fn iron_ores() -> Self { Self::new("iron_ores") }
    pub fn diamond_ores() -> Self { Self::new("diamond_ores") }
    pub fn redstone_ores() -> Self { Self::new("redstone_ores") }
    pub fn lapis_ores() -> Self { Self::new("lapis_ores") }
    pub fn coal_ores() -> Self { Self::new("coal_ores") }
    pub fn emerald_ores() -> Self { Self::new("emerald_ores") }
    pub fn copper_ores() -> Self { Self::new("copper_ores") }
    pub fn dirt() -> Self { Self::new("dirt") }
    pub fn mud() -> Self { Self::new("mud") }
    pub fn moss_blocks() -> Self { Self::new("moss_blocks") }
    pub fn terracotta() -> Self { Self::new("terracotta") }
    pub fn glazed_terracotta() -> Self { Self::new("glazed_terracotta") }
    pub fn concrete() -> Self { Self::new("concrete") }
    pub fn concrete_powders() -> Self { Self::new("concrete_powders") }
    pub fn completes_find_tree_tutorial() -> Self { Self::new("completes_find_tree_tutorial") }
    pub fn shulker_boxes() -> Self { Self::new("shulker_boxes") }
    pub fn copper() -> Self { Self::new("copper") }
    pub fn signs() -> Self { Self::new("signs") }
    pub fn hanging_signs() -> Self { Self::new("hanging_signs") }
    pub fn bee_food() -> Self { Self::new("bee_food") }
    pub fn sulfur_cube_archetype_bouncy() -> Self { Self::new("sulfur_cube_archetype/bouncy") }
    pub fn sulfur_cube_archetype_slow_bouncy() -> Self { Self::new("sulfur_cube_archetype/slow_bouncy") }
    pub fn sulfur_cube_archetype_regular() -> Self { Self::new("sulfur_cube_archetype/regular") }
    pub fn sulfur_cube_archetype_slow_flat() -> Self { Self::new("sulfur_cube_archetype/slow_flat") }
    pub fn sulfur_cube_archetype_fast_flat() -> Self { Self::new("sulfur_cube_archetype/fast_flat") }
    pub fn sulfur_cube_archetype_light() -> Self { Self::new("sulfur_cube_archetype/light") }
    pub fn sulfur_cube_archetype_fast_sliding() -> Self { Self::new("sulfur_cube_archetype/fast_sliding") }
    pub fn sulfur_cube_archetype_slow_sliding() -> Self { Self::new("sulfur_cube_archetype/slow_sliding") }
    pub fn sulfur_cube_archetype_sticky() -> Self { Self::new("sulfur_cube_archetype/sticky") }
    pub fn sulfur_cube_archetype_high_resistance() -> Self { Self::new("sulfur_cube_archetype/high_resistance") }
    pub fn sulfur_cube_archetype_explosive() -> Self { Self::new("sulfur_cube_archetype/explosive") }
    pub fn sulfur_cube_archetype_hot() -> Self { Self::new("sulfur_cube_archetype/hot") }
    pub fn sulfur_cube_swallowable() -> Self { Self::new("sulfur_cube_swallowable") }
    pub fn banners() -> Self { Self::new("banners") }
    pub fn piglin_repellents() -> Self { Self::new("piglin_repellents") }
    pub fn piglin_loved() -> Self { Self::new("piglin_loved") }
    pub fn ignored_by_piglin_babies() -> Self { Self::new("ignored_by_piglin_babies") }
    pub fn piglin_safe_armor() -> Self { Self::new("piglin_safe_armor") }
    pub fn duplicates_allays() -> Self { Self::new("duplicates_allays") }
    pub fn brewing_fuel() -> Self { Self::new("brewing_fuel") }
    pub fn eggs() -> Self { Self::new("eggs") }
    pub fn meat() -> Self { Self::new("meat") }
    pub fn sniffer_food() -> Self { Self::new("sniffer_food") }
    pub fn piglin_food() -> Self { Self::new("piglin_food") }
    pub fn fox_food() -> Self { Self::new("fox_food") }
    pub fn cow_food() -> Self { Self::new("cow_food") }
    pub fn goat_food() -> Self { Self::new("goat_food") }
    pub fn sheep_food() -> Self { Self::new("sheep_food") }
    pub fn wolf_food() -> Self { Self::new("wolf_food") }
    pub fn cat_food() -> Self { Self::new("cat_food") }
    pub fn horse_food() -> Self { Self::new("horse_food") }
    pub fn zombie_horse_food() -> Self { Self::new("zombie_horse_food") }
    pub fn horse_tempt_items() -> Self { Self::new("horse_tempt_items") }
    pub fn harnesses() -> Self { Self::new("harnesses") }
    pub fn happy_ghast_food() -> Self { Self::new("happy_ghast_food") }
    pub fn happy_ghast_tempt_items() -> Self { Self::new("happy_ghast_tempt_items") }
    pub fn camel_food() -> Self { Self::new("camel_food") }
    pub fn camel_husk_food() -> Self { Self::new("camel_husk_food") }
    pub fn armadillo_food() -> Self { Self::new("armadillo_food") }
    pub fn chicken_food() -> Self { Self::new("chicken_food") }
    pub fn frog_food() -> Self { Self::new("frog_food") }
    pub fn hoglin_food() -> Self { Self::new("hoglin_food") }
    pub fn llama_food() -> Self { Self::new("llama_food") }
    pub fn llama_tempt_items() -> Self { Self::new("llama_tempt_items") }
    pub fn ocelot_food() -> Self { Self::new("ocelot_food") }
    pub fn panda_food() -> Self { Self::new("panda_food") }
    pub fn panda_eats_from_ground() -> Self { Self::new("panda_eats_from_ground") }
    pub fn pig_food() -> Self { Self::new("pig_food") }
    pub fn rabbit_food() -> Self { Self::new("rabbit_food") }
    pub fn strider_food() -> Self { Self::new("strider_food") }
    pub fn strider_tempt_items() -> Self { Self::new("strider_tempt_items") }
    pub fn turtle_food() -> Self { Self::new("turtle_food") }
    pub fn parrot_food() -> Self { Self::new("parrot_food") }
    pub fn parrot_poisonous_food() -> Self { Self::new("parrot_poisonous_food") }
    pub fn axolotl_food() -> Self { Self::new("axolotl_food") }
    pub fn nautilus_bucket_food() -> Self { Self::new("nautilus_bucket_food") }
    pub fn nautilus_food() -> Self { Self::new("nautilus_food") }
    pub fn nautilus_taming_items() -> Self { Self::new("nautilus_taming_items") }
    pub fn sulfur_cube_food() -> Self { Self::new("sulfur_cube_food") }
    pub fn non_flammable_wood() -> Self { Self::new("non_flammable_wood") }
    pub fn boats() -> Self { Self::new("boats") }
    pub fn chest_boats() -> Self { Self::new("chest_boats") }
    pub fn fishes() -> Self { Self::new("fishes") }
    pub fn creeper_drop_music_discs() -> Self { Self::new("creeper_drop_music_discs") }
    pub fn coals() -> Self { Self::new("coals") }
    pub fn arrows() -> Self { Self::new("arrows") }
    pub fn lectern_books() -> Self { Self::new("lectern_books") }
    pub fn bookshelf_books() -> Self { Self::new("bookshelf_books") }
    pub fn beacon_payment_items() -> Self { Self::new("beacon_payment_items") }
    pub fn wooden_tool_materials() -> Self { Self::new("wooden_tool_materials") }
    pub fn stone_tool_materials() -> Self { Self::new("stone_tool_materials") }
    pub fn copper_tool_materials() -> Self { Self::new("copper_tool_materials") }
    pub fn iron_tool_materials() -> Self { Self::new("iron_tool_materials") }
    pub fn gold_tool_materials() -> Self { Self::new("gold_tool_materials") }
    pub fn diamond_tool_materials() -> Self { Self::new("diamond_tool_materials") }
    pub fn netherite_tool_materials() -> Self { Self::new("netherite_tool_materials") }
    pub fn repairs_leather_armor() -> Self { Self::new("repairs_leather_armor") }
    pub fn repairs_copper_armor() -> Self { Self::new("repairs_copper_armor") }
    pub fn repairs_chain_armor() -> Self { Self::new("repairs_chain_armor") }
    pub fn repairs_iron_armor() -> Self { Self::new("repairs_iron_armor") }
    pub fn repairs_gold_armor() -> Self { Self::new("repairs_gold_armor") }
    pub fn repairs_diamond_armor() -> Self { Self::new("repairs_diamond_armor") }
    pub fn repairs_netherite_armor() -> Self { Self::new("repairs_netherite_armor") }
    pub fn repairs_turtle_helmet() -> Self { Self::new("repairs_turtle_helmet") }
    pub fn repairs_wolf_armor() -> Self { Self::new("repairs_wolf_armor") }
    pub fn stone_crafting_materials() -> Self { Self::new("stone_crafting_materials") }
    pub fn freeze_immune_wearables() -> Self { Self::new("freeze_immune_wearables") }
    pub fn cluster_max_harvestables() -> Self { Self::new("cluster_max_harvestables") }
    pub fn compasses() -> Self { Self::new("compasses") }
    pub fn creeper_igniters() -> Self { Self::new("creeper_igniters") }
    pub fn noteblock_top_instruments() -> Self { Self::new("noteblock_top_instruments") }
    pub fn foot_armor() -> Self { Self::new("foot_armor") }
    pub fn leg_armor() -> Self { Self::new("leg_armor") }
    pub fn chest_armor() -> Self { Self::new("chest_armor") }
    pub fn head_armor() -> Self { Self::new("head_armor") }
    pub fn skulls() -> Self { Self::new("skulls") }
    pub fn trimmable_armor() -> Self { Self::new("trimmable_armor") }
    pub fn trim_materials() -> Self { Self::new("trim_materials") }
    pub fn decorated_pot_sherds() -> Self { Self::new("decorated_pot_sherds") }
    pub fn decorated_pot_ingredients() -> Self { Self::new("decorated_pot_ingredients") }
    pub fn swords() -> Self { Self::new("swords") }
    pub fn axes() -> Self { Self::new("axes") }
    pub fn hoes() -> Self { Self::new("hoes") }
    pub fn pickaxes() -> Self { Self::new("pickaxes") }
    pub fn shovels() -> Self { Self::new("shovels") }
    pub fn spears() -> Self { Self::new("spears") }
    pub fn breaks_decorated_pots() -> Self { Self::new("breaks_decorated_pots") }
    pub fn villager_plantable_seeds() -> Self { Self::new("villager_plantable_seeds") }
    pub fn villager_picks_up() -> Self { Self::new("villager_picks_up") }
    pub fn furnace_minecart_fuel() -> Self { Self::new("furnace_minecart_fuel") }
    pub fn bundles() -> Self { Self::new("bundles") }
    pub fn book_cloning_target() -> Self { Self::new("book_cloning_target") }
    pub fn dyes() -> Self { Self::new("dyes") }
    pub fn loom_dyes() -> Self { Self::new("loom_dyes") }
    pub fn loom_patterns() -> Self { Self::new("loom_patterns") }
    pub fn cauldron_can_remove_dye() -> Self { Self::new("cauldron_can_remove_dye") }
    pub fn cat_collar_dyes() -> Self { Self::new("cat_collar_dyes") }
    pub fn wolf_collar_dyes() -> Self { Self::new("wolf_collar_dyes") }
    pub fn skeleton_preferred_weapons() -> Self { Self::new("skeleton_preferred_weapons") }
    pub fn drowned_preferred_weapons() -> Self { Self::new("drowned_preferred_weapons") }
    pub fn piglin_preferred_weapons() -> Self { Self::new("piglin_preferred_weapons") }
    pub fn pillager_preferred_weapons() -> Self { Self::new("pillager_preferred_weapons") }
    pub fn wither_skeleton_disliked_weapons() -> Self { Self::new("wither_skeleton_disliked_weapons") }
    pub fn shearable_from_copper_golem() -> Self { Self::new("shearable_from_copper_golem") }
    pub fn metal_nuggets() -> Self { Self::new("metal_nuggets") }
    pub fn enchantable_foot_armor() -> Self { Self::new("enchantable/foot_armor") }
    pub fn enchantable_leg_armor() -> Self { Self::new("enchantable/leg_armor") }
    pub fn enchantable_chest_armor() -> Self { Self::new("enchantable/chest_armor") }
    pub fn enchantable_head_armor() -> Self { Self::new("enchantable/head_armor") }
    pub fn enchantable_armor() -> Self { Self::new("enchantable/armor") }
    pub fn enchantable_melee_weapon() -> Self { Self::new("enchantable/melee_weapon") }
    pub fn enchantable_sweeping() -> Self { Self::new("enchantable/sweeping") }
    pub fn enchantable_fire_aspect() -> Self { Self::new("enchantable/fire_aspect") }
    pub fn enchantable_sharp_weapon() -> Self { Self::new("enchantable/sharp_weapon") }
    pub fn enchantable_weapon() -> Self { Self::new("enchantable/weapon") }
    pub fn enchantable_mining() -> Self { Self::new("enchantable/mining") }
    pub fn enchantable_mining_loot() -> Self { Self::new("enchantable/mining_loot") }
    pub fn enchantable_fishing() -> Self { Self::new("enchantable/fishing") }
    pub fn enchantable_trident() -> Self { Self::new("enchantable/trident") }
    pub fn enchantable_lunge() -> Self { Self::new("enchantable/lunge") }
    pub fn enchantable_durability() -> Self { Self::new("enchantable/durability") }
    pub fn enchantable_bow() -> Self { Self::new("enchantable/bow") }
    pub fn enchantable_equippable() -> Self { Self::new("enchantable/equippable") }
    pub fn enchantable_crossbow() -> Self { Self::new("enchantable/crossbow") }
    pub fn enchantable_vanishing() -> Self { Self::new("enchantable/vanishing") }
    pub fn enchantable_mace() -> Self { Self::new("enchantable/mace") }
    pub fn map_invisibility_equipment() -> Self { Self::new("map_invisibility_equipment") }
    pub fn gaze_disguise_equipment() -> Self { Self::new("gaze_disguise_equipment") }
}

/// List of all standard item tag names
pub const ALL_ITEM_TAGS: &[&str] = &[
    "wool", "planks", "stone_bricks", "wooden_buttons",
    "wool_carpets", "wooden_doors", "wooden_stairs", "wooden_slabs", "wooden_fences",
    "fence_gates", "wooden_pressure_plates", "wooden_shelves", "saplings",
    "bamboo_blocks", "oak_logs", "dark_oak_logs", "pale_oak_logs", "birch_logs", "acacia_logs",
    "spruce_logs", "mangrove_logs", "jungle_logs", "cherry_logs", "crimson_stems",
    "warped_stems", "wart_blocks", "logs_that_burn", "logs", "sand", "smelts_to_glass",
    "walls", "anvil", "rails", "leaves", "wooden_trapdoors", "beds", "soul_fire_base_blocks", "candles",
    "dampens_vibrations", "gold_ores", "iron_ores", "diamond_ores", "redstone_ores",
    "lapis_ores", "coal_ores", "emerald_ores", "copper_ores", "dirt", "mud", "moss_blocks",
    "terracotta", "glazed_terracotta", "concrete", "concrete_powders", "completes_find_tree_tutorial", "shulker_boxes",
    "copper", "signs", "hanging_signs", "bee_food",
    "sulfur_cube_archetype/bouncy", "sulfur_cube_archetype/slow_bouncy", "sulfur_cube_archetype/regular",
    "sulfur_cube_archetype/slow_flat", "sulfur_cube_archetype/fast_flat", "sulfur_cube_archetype/light",
    "sulfur_cube_archetype/fast_sliding", "sulfur_cube_archetype/slow_sliding", "sulfur_cube_archetype/sticky",
    "sulfur_cube_archetype/high_resistance", "sulfur_cube_archetype/explosive", "sulfur_cube_archetype/hot",
    "sulfur_cube_swallowable", "banners", "piglin_repellents", "piglin_loved",
    "ignored_by_piglin_babies", "piglin_safe_armor", "duplicates_allays", "brewing_fuel", "eggs",
    "meat", "sniffer_food", "piglin_food", "fox_food", "cow_food", "goat_food", "sheep_food",
    "wolf_food", "cat_food", "horse_food", "zombie_horse_food", "horse_tempt_items", "harnesses",
    "happy_ghast_food", "happy_ghast_tempt_items", "camel_food", "camel_husk_food",
    "armadillo_food", "chicken_food", "frog_food", "hoglin_food", "llama_food",
    "llama_tempt_items", "ocelot_food", "panda_food", "panda_eats_from_ground", "pig_food",
    "rabbit_food", "strider_food", "strider_tempt_items", "turtle_food", "parrot_food",
    "parrot_poisonous_food", "axolotl_food", "nautilus_bucket_food", "nautilus_food",
    "nautilus_taming_items", "sulfur_cube_food", "non_flammable_wood", "boats", "chest_boats", "fishes",
    "creeper_drop_music_discs", "coals", "arrows", "lectern_books", "bookshelf_books",
    "beacon_payment_items", "wooden_tool_materials", "stone_tool_materials",
    "copper_tool_materials", "iron_tool_materials", "gold_tool_materials",
    "diamond_tool_materials", "netherite_tool_materials", "repairs_leather_armor",
    "repairs_copper_armor", "repairs_chain_armor", "repairs_iron_armor", "repairs_gold_armor",
    "repairs_diamond_armor", "repairs_netherite_armor", "repairs_turtle_helmet",
    "repairs_wolf_armor", "stone_crafting_materials", "freeze_immune_wearables",
    "cluster_max_harvestables", "compasses", "creeper_igniters", "noteblock_top_instruments",
    "foot_armor", "leg_armor", "chest_armor", "head_armor", "skulls", "trimmable_armor",
    "trim_materials", "decorated_pot_sherds", "decorated_pot_ingredients", "swords", "axes",
    "hoes", "pickaxes", "shovels", "spears", "breaks_decorated_pots", "villager_plantable_seeds",
    "villager_picks_up", "furnace_minecart_fuel", "bundles", "book_cloning_target", "dyes",
    "loom_dyes", "loom_patterns", "cauldron_can_remove_dye", "cat_collar_dyes",
    "wolf_collar_dyes", "skeleton_preferred_weapons", "drowned_preferred_weapons",
    "piglin_preferred_weapons", "pillager_preferred_weapons",
    "wither_skeleton_disliked_weapons", "shearable_from_copper_golem", "metal_nuggets",
    "enchantable/foot_armor", "enchantable/leg_armor", "enchantable/chest_armor",
    "enchantable/head_armor", "enchantable/armor", "enchantable/melee_weapon",
    "enchantable/sweeping", "enchantable/fire_aspect", "enchantable/sharp_weapon",
    "enchantable/weapon", "enchantable/mining", "enchantable/mining_loot",
    "enchantable/fishing", "enchantable/trident", "enchantable/lunge", "enchantable/durability",
    "enchantable/bow", "enchantable/equippable", "enchantable/crossbow",
    "enchantable/vanishing", "enchantable/mace", "map_invisibility_equipment",
    "gaze_disguise_equipment",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_item_tag() {
        let tag = ItemTag::wool();
        assert_eq!(tag.name, "wool");
        assert_eq!(tag.identifier(), "minecraft:wool");
    }

    #[test]
    fn test_enchantable_tag_uses_slash_namespace() {
        let tag = ItemTag::enchantable_mace();
        assert_eq!(tag.name, "enchantable/mace");
        assert_eq!(tag.identifier(), "minecraft:enchantable/mace");
    }

    /// Tags added in GeyserMC/Geyser@7ccf9d3a0..ee8e3d5c0's `ItemTag.java` diff (26.1 diamond
    /// merge): `mud`/`moss_blocks`, the dye-related tags, and `metal_nuggets`.
    #[test]
    fn test_26_1_diamond_merge_tags() {
        assert_eq!(ItemTag::mud().identifier(), "minecraft:mud");
        assert_eq!(ItemTag::moss_blocks().identifier(), "minecraft:moss_blocks");
        assert_eq!(ItemTag::dyes().identifier(), "minecraft:dyes");
        assert_eq!(ItemTag::loom_dyes().identifier(), "minecraft:loom_dyes");
        assert_eq!(ItemTag::loom_patterns().identifier(), "minecraft:loom_patterns");
        assert_eq!(ItemTag::cauldron_can_remove_dye().identifier(), "minecraft:cauldron_can_remove_dye");
        assert_eq!(ItemTag::cat_collar_dyes().identifier(), "minecraft:cat_collar_dyes");
        assert_eq!(ItemTag::wolf_collar_dyes().identifier(), "minecraft:wolf_collar_dyes");
        assert_eq!(ItemTag::metal_nuggets().identifier(), "minecraft:metal_nuggets");
    }

    /// Sulfur Cube tags and the new generic building-material tags from the 26.2 diamond merge.
    #[test]
    fn test_26_2_sulfur_cube_tags() {
        assert_eq!(ItemTag::sulfur_cube_archetype_hot().identifier(), "minecraft:sulfur_cube_archetype/hot");
        assert_eq!(ItemTag::sulfur_cube_swallowable().identifier(), "minecraft:sulfur_cube_swallowable");
        assert_eq!(ItemTag::sulfur_cube_food().identifier(), "minecraft:sulfur_cube_food");
        assert_eq!(ItemTag::concrete_powders().identifier(), "minecraft:concrete_powders");
    }

    /// `DYEABLE` was removed by the same Java diff (replaced by the more granular `dyes` /
    /// `loom_dyes` / collar-dye tags above); confirms it's gone from the catalog.
    #[test]
    fn test_dyeable_tag_removed() {
        assert!(!ALL_ITEM_TAGS.contains(&"dyeable"));
    }

    #[test]
    fn test_all_tags_list_matches_accessors() {
        // Matches the number of `= create(...)` constants in Java's ItemTag.java at
        // GeyserMC/Geyser@fac896ef3.
        assert_eq!(ALL_ITEM_TAGS.len(), 208);
        assert!(ALL_ITEM_TAGS.contains(&"wool"));
        assert!(ALL_ITEM_TAGS.contains(&"enchantable/mace"));
        // No duplicate identifiers.
        let mut sorted: Vec<&&str> = ALL_ITEM_TAGS.iter().collect();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), ALL_ITEM_TAGS.len());
    }
}
