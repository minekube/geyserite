//! What clients of older Bedrock versions get instead of blocks, items and entities that are too
//! new for them
//!
//! Ported from: org/geysermc/geyser/registry/populator/conversion/BlockRemapper.java
//! Ported from: org/geysermc/geyser/registry/populator/conversion/ConversionHelper.java
//! Ported from: org/geysermc/geyser/registry/populator/conversion/ConversionHelpers.java
//! Ported from: org/geysermc/geyser/registry/populator/conversion/ItemRemapper.java
//! Ported from: org/geysermc/geyser/registry/populator/conversion/JavaItemRemapper.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/populator/conversion
//!
//! The helper of a version starts with what the helper of the next newer version, its parent,
//! returns.

mod bedrock_26_0;
mod bedrock_26_20;
mod bedrock_26_40;
mod bedrock_26_50;
mod bedrock_26_60;

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::entity::JavaEntityType;
use crate::level::block::JavaBlock;
use crate::registry::BedrockBlockState;

/// The colors in the order of Java
const COLORS: [&str; 16] = [
    "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray",
    "cyan", "purple", "blue", "brown", "green", "red", "black",
];

#[derive(Default)]
pub struct ConversionHelper {
    parent: Option<&'static ConversionHelper>,
    blocks: HashMap<String, Replacement>,
    /// Changes to the states, in the order in which they are applied
    states: Vec<StateChange>,
    /// Java identifiers
    items: HashMap<String, String>,
    entities: Vec<(JavaEntityType, JavaEntityType)>,
}

struct Replacement {
    name: String,
    keeps_states: bool,
}

struct StateChange {
    applies_to: fn(&str) -> bool,
    new_name: Option<&'static str>,
    removed: &'static [&'static str],
}

impl ConversionHelper {
    /// The helper for the newest palette at or below the protocol version, `None` if the version
    /// has everything
    ///
    /// Ported from: `ConversionHelpers.getForProtocolVersion`
    pub fn for_protocol_version(version: i32) -> Option<&'static ConversionHelper> {
        static TWENTY_SIX_SIXTY: LazyLock<ConversionHelper> = LazyLock::new(bedrock_26_60::helper);
        static TWENTY_SIX_FIFTY: LazyLock<ConversionHelper> =
            LazyLock::new(|| bedrock_26_50::helper(&TWENTY_SIX_SIXTY));
        static TWENTY_SIX_FORTY: LazyLock<ConversionHelper> =
            LazyLock::new(|| bedrock_26_40::helper(&TWENTY_SIX_FIFTY));
        // Geyser no longer supports the versions below. 26.30 needs the same as 26.40.
        static TWENTY_SIX_TWENTY: LazyLock<ConversionHelper> =
            LazyLock::new(|| bedrock_26_20::helper(&TWENTY_SIX_FORTY));
        static TWENTY_SIX_ZERO: LazyLock<ConversionHelper> =
            LazyLock::new(|| bedrock_26_0::helper(&TWENTY_SIX_TWENTY));

        Some(match version {
            2259.. => return None,
            2225.. => &TWENTY_SIX_SIXTY,
            2193.. => &TWENTY_SIX_FIFTY,
            1001.. => &TWENTY_SIX_FORTY,
            944.. => &TWENTY_SIX_TWENTY,
            _ => &TWENTY_SIX_ZERO,
        })
    }

    fn with_parent(parent: &'static ConversionHelper) -> Self {
        Self { parent: Some(parent), ..Default::default() }
    }

    /// Ported from: `ConversionHelper.remapBlock`
    pub fn remap_block(&self, state: BedrockBlockState) -> BedrockBlockState {
        let mut state = match self.parent {
            Some(parent) => parent.remap_block(state),
            None => state,
        };
        if let Some(replacement) = self.blocks.get(&state.identifier) {
            state.identifier.clone_from(&replacement.name);
            if !replacement.keeps_states {
                state.states.clear();
            }
        }
        // A change of the name doesn't affect which of the changes apply
        let changes: Vec<_> =
            self.states.iter().filter(|change| (change.applies_to)(&state.identifier)).collect();
        for change in changes {
            if let Some(name) = change.new_name {
                state.identifier = name.to_string();
            }
            for property in change.removed {
                state.states.remove(*property);
            }
        }
        state
    }

    /// The Java identifier of the item that replaces the one with this Java identifier
    ///
    /// Ported from: `ConversionHelper.remapItem`
    pub fn remap_item<'a>(&'a self, identifier: &'a str) -> &'a str {
        let identifier = self.parent.map_or(identifier, |parent| parent.remap_item(identifier));
        self.items.get(identifier).map_or(identifier, String::as_str)
    }

    /// Whether the client doesn't have the item with this Java identifier
    ///
    /// Ported from: `ConversionHelper.isJavaOnly`
    pub fn is_java_only(&self, identifier: &str) -> bool {
        self.items.contains_key(identifier)
            || self.parent.is_some_and(|parent| parent.is_java_only(identifier))
    }

    /// Ported from: `ConversionHelper.remapEntity`
    pub fn remap_entity(&self, entity: JavaEntityType) -> JavaEntityType {
        match self.entities.iter().find(|(new, _)| *new == entity) {
            Some((_, replacement)) => *replacement,
            None => self.parent.map_or(entity, |parent| parent.remap_entity(entity)),
        }
    }

    /// The block and its item. Both have the same fallback.
    fn block(&mut self, new: &str, fallback: &str) {
        self.block_only(new, fallback);
        self.item_of_block(new, fallback);
    }

    /// Like [`Self::block`], but the fallback has other states or none
    fn block_without_states(&mut self, new: &str, fallback: &str) {
        self.block(new, fallback);
        self.blocks.get_mut(&namespaced(new)).expect("just added").keeps_states = false;
    }

    /// For blocks that Bedrock calls differently from the item in Java
    fn renamed_block(&mut self, (new, fallback): (&str, &str), item: (&str, &str)) {
        self.block_only(new, fallback);
        self.item(item.0, item.1);
    }

    fn block_only(&mut self, new: &str, fallback: &str) {
        let replacement = Replacement { name: namespaced(fallback), keeps_states: true };
        let old = self.blocks.insert(namespaced(new), replacement);
        assert!(old.is_none(), "duplicate fallback for {new}");
    }

    fn item_of_block(&mut self, new: &str, fallback: &str) {
        let item = |block: &str| {
            JavaBlock::by_identifier(block)
                .unwrap_or_else(|| panic!("{block} is no block"))
                .item_identifier()
        };
        // Some blocks have no item, such as brittle ice
        let Some(new) = item(new) else { return };
        let fallback = || item(fallback).unwrap_or_else(|| namespaced("air"));
        // The item might already have one of its own, or from another block that it places
        self.items.entry(new).or_insert_with(fallback);
    }

    fn item(&mut self, new: &str, fallback: &str) {
        let old = self.items.insert(namespaced(new), namespaced(fallback));
        assert!(old.is_none(), "duplicate fallback for {new}");
    }

    fn entity(&mut self, new: JavaEntityType, fallback: JavaEntityType) {
        self.entities.push((new, fallback));
    }

    /// Drops properties that the version doesn't have
    fn removed_states(&mut self, applies_to: fn(&str) -> bool, removed: &'static [&'static str]) {
        self.states.push(StateChange { applies_to, new_name: None, removed });
    }
}

fn namespaced(identifier: &str) -> String {
    format!("minecraft:{identifier}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ported from: `ConversionHelpersTest`
    #[test]
    fn versions_in_between_use_the_helper_of_the_version_below() {
        let helper = |version| {
            ConversionHelper::for_protocol_version(version).map(|helper| helper as *const _)
        };
        assert_eq!(helper(2168), helper(2169));
        assert!(helper(2168) != helper(2193));
        assert!(helper(2193) != helper(2225));
        assert!(helper(2225).is_some());
        assert_eq!(helper(2259), None);
    }

    /// Ported from: `ConversionHelpersTest`
    #[test]
    fn frostbites_are_zombies_for_older_versions() {
        let remap = |version, entity| {
            ConversionHelper::for_protocol_version(version).map_or(entity, |it| it.remap_entity(entity))
        };
        for version in [924, 944, 1001, 2168, 2169, 2193, 2225] {
            assert_eq!(remap(version, JavaEntityType::Frostbite), JavaEntityType::Zombie);
            assert_eq!(remap(version, JavaEntityType::IceBall), JavaEntityType::Snowball);
            assert_eq!(remap(version, JavaEntityType::Zombie), JavaEntityType::Zombie);
        }
        assert_eq!(remap(2259, JavaEntityType::Frostbite), JavaEntityType::Frostbite);
    }

    #[test]
    fn items_without_a_bedrock_version_have_a_fallback() {
        let v2193 = ConversionHelper::for_protocol_version(2193).unwrap();
        let v2168 = ConversionHelper::for_protocol_version(2168).unwrap();
        let v924 = ConversionHelper::for_protocol_version(924).unwrap();
        assert_eq!(v2193.remap_item("minecraft:ice_ball"), "minecraft:snowball");
        assert!(v2193.is_java_only("minecraft:icicle"));
        assert!(!v2193.is_java_only("minecraft:red_cushion"));
        assert_eq!(v2168.remap_item("minecraft:red_cushion"), "minecraft:red_carpet");
        assert_eq!(v2168.remap_item("minecraft:lime_wool_stairs"), "minecraft:prismarine_brick_stairs");
        assert_eq!(v2168.remap_item("minecraft:poplar_wall_sign"), "minecraft:poplar_wall_sign");
        assert_eq!(v2168.remap_item("minecraft:poplar_sign"), "minecraft:pale_oak_sign");
        assert_eq!(v924.remap_item("minecraft:golden_dandelion"), "minecraft:dandelion");
        // Brown wool stairs are cinnabar stairs for 26.40, which 26.0 doesn't have either
        assert_eq!(v2168.remap_item("minecraft:brown_wool_stairs"), "minecraft:cinnabar_stairs");
        assert_eq!(v924.remap_item("minecraft:brown_wool_stairs"), "minecraft:mangrove_stairs");
        assert_eq!(v924.remap_item("minecraft:stone"), "minecraft:stone");
    }

    #[test]
    fn older_versions_lack_newer_states() {
        use crate::registry::BedrockBlockStateValue::{Byte, Int};

        let state = |identifier: &str, states: &[(&str, crate::registry::BedrockBlockStateValue)]| {
            BedrockBlockState {
                identifier: namespaced(identifier),
                states: states.iter().map(|(name, value)| (name.to_string(), value.clone())).collect(),
            }
        };
        let remap = |version, state| {
            ConversionHelper::for_protocol_version(version).unwrap().remap_block(state)
        };
        let repeater = state("powered_repeater", &[("locked", Byte(1)), ("repeater_delay", Int(2))]);
        assert_eq!(
            remap(2225, repeater.clone()),
            state("powered_repeater", &[("repeater_delay", Int(2))])
        );
        let icicle = state("icicle", &[("attached_bit", Byte(1)), ("hanging", Byte(1))]);
        assert_eq!(remap(2225, icicle.clone()), icicle);
        assert_eq!(remap(2193, icicle), state("pointed_dripstone", &[("hanging", Byte(1))]));
        let stairs = state("red_wool_stairs", &[("minecraft:corner", Int(0)), ("upside_down_bit", Byte(1))]);
        assert_eq!(remap(2193, stairs.clone()), stairs);
        assert_eq!(remap(2168, stairs), state("crimson_stairs", &[("upside_down_bit", Byte(1))]));
        let gate = state("oak_fence_gate", &[("minecraft:connection_north", Byte(1))]);
        assert_eq!(remap(2168, gate.clone()), gate);
        let bed = state("straw_bed", &[("direction", Int(1))]);
        assert_eq!(remap(2168, bed), state("yellow_carpet", &[]));
    }
}
