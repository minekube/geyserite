//! Item system
//!
//! Ported from: org/geysermc/geyser/item/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item
//!
//! Also includes:
//! - org/geysermc/geyser/item/enchantment/EnchantmentComponent.java
//!
//! Contains item type definitions and translation utilities.

pub mod component_converters;
pub mod custom_mapping_data;
pub mod custom_v2;
pub mod custom_v2_predicates;
pub mod enchantment;
pub mod enchantment_component;
pub mod exception;
pub mod geyser_custom_item_data;
pub mod geyser_custom_item_options;
pub mod geyser_non_vanilla_custom_item_data;
pub mod hashing;
pub mod parser;
pub mod rarity;
pub mod resolvable_component;
pub mod tooltip_options;
pub mod r#type;

pub use custom_mapping_data::{CustomItems, GeyserCustomMappingData};
pub use custom_v2::{GeyserCustomItemDefinition, GeyserCustomItemDefinitionProvider};
pub use custom_v2_predicates::*;
pub use enchantment::Enchantment;
pub use enchantment_component::EnchantmentComponent;
pub use exception::InvalidCustomMappingsFileException;
pub use geyser_custom_item_data::GeyserCustomItemData;
pub use geyser_custom_item_options::GeyserCustomItemOptions;
pub use geyser_non_vanilla_custom_item_data::GeyserNonVanillaCustomItemData;
pub use hashing::{hash_stack, FireworkExplosionShape};
pub use rarity::Rarity;
pub use resolvable_component::{ResolvableComponent, ResolvedComponentValue};
/// Ported from: `Item.BEDROCK_MAX_STACK_SIZE`. Bedrock rejects item stacks above this count even
/// when the Java item's own max stack size is larger (e.g. shulker boxes clamp Java stacks of 64
/// down when translated).
pub const BEDROCK_MAX_STACK_SIZE: i32 = 64;
