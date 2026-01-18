//! Block tags
//!
//! Ported from: org/geysermc/geyser/session/cache/tags/BlockTag.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/tags/BlockTag.java
//!
//! Lists vanilla block tags used for block categorization.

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
}

/// List of all standard block tag names
pub const ALL_BLOCK_TAGS: &[&str] = &[
    "wool", "planks", "stone_bricks", "wooden_buttons", "stone_buttons",
    "buttons", "wool_carpets", "wooden_doors", "wooden_stairs", "wooden_slabs",
    "wooden_fences", "fence_gates", "doors", "saplings", "logs", "logs_that_burn",
    "sand", "slabs", "walls", "stairs", "anvil", "rails", "leaves", "trapdoors",
    "small_flowers", "flowers", "beds", "fences", "candles", "gold_ores",
    "iron_ores", "diamond_ores", "coal_ores", "copper_ores", "dirt", "terracotta",
    "shulker_boxes", "signs", "all_signs", "banners", "flower_pots", "ice",
    "valid_spawn", "coral_blocks", "dragon_immune", "wither_immune", "beehives",
    "crops", "fire", "beacon_base_blocks", "climbable", "campfires", "snow",
    "mineable/axe", "mineable/hoe", "mineable/pickaxe", "mineable/shovel",
    "needs_diamond_tool", "needs_iron_tool", "needs_stone_tool",
    "animals_spawnable_on", "foxes_spawnable_on", "wolves_spawnable_on",
    "replaceable", "air", "dampens_vibrations", "soul_fire_base_blocks",
    "piglin_repellents", "hoglin_repellents", "strider_warm_blocks",
    "fall_damage_resetting", "enchantment_power_provider",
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
}
