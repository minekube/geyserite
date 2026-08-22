//! Geyser's own built-in custom block/item registrations.
//!
//! Ported from: org/geysermc/geyser/registry/mappings/BuiltInMappings.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/BuiltInMappings.java
//!
//! Only `registerItems`/`isRegistering()` are ported here. `registerBlocks` (obsidian/crying
//! obsidian mining-speed override, brown/red mushroom block + mushroom stem face-toggle custom
//! blocks, test_block/test_instance_block) needs a real `GeyserDefineCustomBlocksEvent`
//! implementation fired from the custom-block registration pipeline - unlike
//! `GeyserDefineCustomItemsEvent`, no concrete event instance is ever constructed or fired
//! anywhere in this port yet (`custom_block_registry_populator.rs`'s `Stage::Definition` only
//! resets state; nothing calls `CustomBlockData`/`GeyserDefineCustomBlocksEvent` machinery). That
//! whole registration pipeline is a separate, larger pre-existing gap - see its own tracked task.

use std::sync::atomic::{AtomicBool, Ordering};

use geyserite_api::event::lifecycle::GeyserDefineCustomItemsEvent;
use geyserite_api::item::custom::v2::{CustomItemBedrockOptionsBuilder, CustomItemDefinitionBuilder};
use geyserite_api::{CreativeCategory, Identifier};

use crate::item::custom_v2::{GeyserCustomItemBedrockOptionsBuilder, GeyserCustomItemDefinitionBuilder};

/// Set only while `register_items` (or, once ported, `register_blocks`) is running - lets other
/// registration code detect "is this call coming from Geyser's own built-ins" to skip warnings
/// that only make sense for third-party extension registrations.
///
/// Ported from: `BuiltInMappings.REGISTERING`. Java's `CustomItemRegistryPopulator` checks this to
/// suppress its "overrides the vanilla item model without predicates" warning for
/// `furnace_minecart` - that warning itself isn't ported in this port yet, so nothing consumes
/// this flag today; it's still a real, correct accessor matching Java's public contract.
static REGISTERING: AtomicBool = AtomicBool::new(false);

/// Geyser's own built-in custom block/item registrations.
pub struct BuiltInMappings;

impl BuiltInMappings {
    /// Whether a `BuiltInMappings` registration call is currently in progress.
    ///
    /// Ported from: `BuiltInMappings.isRegistering()`.
    pub fn is_registering() -> bool {
        REGISTERING.load(Ordering::SeqCst)
    }

    /// Registers Geyser's own built-in custom items: furnace minecarts, which don't exist on
    /// Bedrock.
    ///
    /// Ported from: `BuiltInMappings.registerItems(GeyserDefineCustomItemsEvent)`.
    pub fn register_items(event: &mut GeyserDefineCustomItemsEvent) {
        REGISTERING.store(true, Ordering::SeqCst);

        let bedrock_identifier =
            Identifier::parse("geysermc:furnace_minecart").expect("valid identifier");
        let model = Identifier::minecraft("furnace_minecart").expect("valid identifier");

        let mut options_builder = GeyserCustomItemBedrockOptionsBuilder::default();
        options_builder.icon(Some("minecart_furnace".to_string()));
        options_builder.creative_category(CreativeCategory::Items);
        options_builder.creative_group(Some("itemGroup.name.minecart".to_string()));

        let mut definition_builder = GeyserCustomItemDefinitionBuilder::new(bedrock_identifier, model);
        definition_builder.display_name("item.minecartFurnace.name".to_string());
        definition_builder.bedrock_options(Box::new(options_builder));

        let definition = Box::new(definition_builder)
            .build()
            .expect("built-in furnace_minecart definition is always valid");
        event
            .register(Identifier::minecraft("furnace_minecart").expect("valid identifier"), definition)
            .expect("built-in furnace_minecart registration cannot fail");

        REGISTERING.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_registering_defaults_to_false() {
        assert!(!BuiltInMappings::is_registering());
    }

    #[test]
    fn register_items_registers_furnace_minecart() {
        use crate::registry::populator::custom_item::CustomItemRegistry;
        use std::sync::Arc;

        let registry = Arc::new(CustomItemRegistry::default());
        let mut event = GeyserDefineCustomItemsEvent::new(registry.clone());
        BuiltInMappings::register_items(&mut event);

        let model = Identifier::minecraft("furnace_minecart").unwrap();
        let definitions = registry.definitions_for(&model);
        assert_eq!(definitions.len(), 1);
        assert_eq!(
            definitions[0].bedrock_identifier(),
            &Identifier::parse("geysermc:furnace_minecart").unwrap()
        );
        assert_eq!(definitions[0].display_name(), "item.minecartFurnace.name");
        assert_eq!(definitions[0].bedrock_options().icon(), Some("minecart_furnace"));
        assert_eq!(definitions[0].bedrock_options().creative_category(), CreativeCategory::Items);
        assert_eq!(
            definitions[0].bedrock_options().creative_group(),
            Some("itemGroup.name.minecart")
        );
        assert!(!BuiltInMappings::is_registering());
    }
}
