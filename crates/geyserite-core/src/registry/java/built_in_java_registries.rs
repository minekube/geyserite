//! The registries that are the same on every server
//!
//! Ported from: org/geysermc/geyser/registry/java/BuiltInJavaRegistries.java

use std::sync::LazyLock;

use geyserite_protocol_java::data::EntityType;

use super::{JavaRegistry, Keys, RegistryUnit};
use crate::level::block::JavaBlock;
use crate::level::game_rule::GameRule;
use crate::registry::populator::item_id_order::JAVA_ITEM_ID_ORDER;
use crate::registry::r#type::NonVanillaItem;

/// With the blocks of mods, so it may only be used once they are known
pub(super) static BLOCK: LazyLock<JavaRegistry<&'static JavaBlock>> = LazyLock::new(|| {
    // All tests share the registry, so it has to know their blocks no matter which one is first
    #[cfg(test)]
    crate::level::block::java_block::register_mod_blocks();
    let mut blocks: JavaRegistry<_> =
        JavaBlock::all().iter().map(|block| (block.identifier(), block)).collect();
    for (id, block) in JavaBlock::non_vanilla() {
        blocks.insert(id, block.identifier(), block);
    }
    blocks
});

/// With the items of mods, so it may only be used once they are known
pub(super) static ITEM: LazyLock<JavaRegistry<RegistryUnit>> = LazyLock::new(|| {
    let mut items: JavaRegistry<_> =
        JAVA_ITEM_ID_ORDER.iter().map(|item| (*item, RegistryUnit)).collect();
    for item in NonVanillaItem::all() {
        items.insert(item.java_id, item.identifier.clone(), RegistryUnit);
    }
    items
});

pub(super) static ENTITY_TYPE: LazyLock<JavaRegistry<EntityType>> =
    LazyLock::new(|| (0..).map_while(EntityType::from_id).map(|entity| (entity.name(), entity)).collect());

pub(super) static GAME_RULE: LazyLock<JavaRegistry<&'static GameRule>> =
    LazyLock::new(|| GameRule::all().iter().map(|rule| (rule.name, rule)).collect());

pub struct BuiltInJavaRegistries;

impl BuiltInJavaRegistries {
    /// Fills the registries once the blocks and items of mods are known, so that the first player
    /// doesn't have to wait for it
    ///
    /// Ported from: `BuiltInJavaRegistries.freeze`
    pub fn freeze() {
        LazyLock::force(&BLOCK);
        LazyLock::force(&ITEM);
        LazyLock::force(&ENTITY_TYPE);
        LazyLock::force(&GAME_RULE);
    }

    pub(super) fn keys(registry: &str) -> Option<&'static Keys> {
        Some(match registry {
            "minecraft:block" => &BLOCK,
            "minecraft:item" => &ITEM,
            "minecraft:entity_type" => &ENTITY_TYPE,
            "minecraft:game_rule" => &GAME_RULE,
            _ => return None,
        })
    }
}
