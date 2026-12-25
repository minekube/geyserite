//! What is known about a custom item in one Bedrock version
//!
//! Ported from: org/geysermc/geyser/registry/populator/custom/CustomItemContext.java

use std::sync::Arc;

use geyserite_api::CustomItemDefinition;
use geyserite_protocol_java::data::{DataComponentType, DataComponents};

use super::data_component_registry_populator::default_components_for_item;
use crate::item::component_converters::convert_component_patch;
use crate::registry::ItemMapping;

pub struct CustomItemContext<'a> {
    pub definition: Arc<dyn CustomItemDefinition>,
    /// Those of the Java item with the changes of the custom one
    pub components: DataComponents,
    /// The Java item that it is shown for
    pub vanilla_mapping: &'a ItemMapping,
    pub runtime_id: i32,
    pub protocol_version: i32,
}

impl<'a> CustomItemContext<'a> {
    /// Fails if Bedrock can't have an item with these components. The components of the Java items
    /// have to be loaded.
    pub fn new(
        definition: Arc<dyn CustomItemDefinition>,
        vanilla_mapping: &'a ItemMapping,
        runtime_id: i32,
        protocol_version: i32,
    ) -> Result<Self, String> {
        let patch = convert_component_patch(definition.components(), definition.removed_components())?;
        let defaults = default_components_for_item(&vanilla_mapping.java_identifier);
        let mut components = defaults.cloned().unwrap_or_default();
        patch.apply_patch_to(&mut components);

        let context =
            Self { definition, components, vanilla_mapping, runtime_id, protocol_version };
        let stack_size = context.number(DataComponentType::MaxStackSize).unwrap_or(0);
        let max_damage = context.number(DataComponentType::MaxDamage).unwrap_or(0);
        if stack_size > 1 && max_damage > 0 {
            return Err("Stack size must be 1 when max damage is above 0".to_string());
        }
        Ok(context)
    }

    pub fn number(&self, component: DataComponentType) -> Option<i32> {
        self.components.get_int(component)
    }
}
