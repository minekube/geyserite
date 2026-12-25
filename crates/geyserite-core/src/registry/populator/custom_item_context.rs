//! What is known about a custom item in one Bedrock version
//!
//! Ported from: org/geysermc/geyser/registry/populator/custom/CustomItemContext.java

use std::sync::Arc;

use geyserite_api::{CustomItemDefinition, NonVanillaCustomItemDefinition};
use geyserite_protocol_java::data::{DataComponentType, DataComponents};

use super::data_component_registry_populator::default_components_for_item;
use crate::item::component_converters::convert_component_patch;
use crate::registry::ItemMapping;

pub struct CustomItemContext<'a> {
    pub definition: Arc<dyn CustomItemDefinition>,
    /// Those of the Java item with the changes of the custom one
    pub components: DataComponents,
    /// The vanilla item that it is shown for, `None` if it's an item that vanilla doesn't have
    pub vanilla_mapping: Option<&'a ItemMapping>,
    /// The item it is on Java
    pub java_identifier: String,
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
        let java_identifier = vanilla_mapping.java_identifier.clone();
        let defaults = default_components_for_item(&java_identifier);
        let mut components = defaults.cloned().unwrap_or_default();
        convert_component_patch(definition.components(), definition.removed_components())?
            .apply_patch_to(&mut components);
        Self {
            definition,
            components,
            vanilla_mapping: Some(vanilla_mapping),
            java_identifier,
            runtime_id,
            protocol_version,
        }
        .validated()
    }

    /// The same for an item that vanilla doesn't have
    pub fn non_vanilla(
        definition: Arc<dyn NonVanillaCustomItemDefinition>,
        runtime_id: i32,
        protocol_version: i32,
    ) -> Result<Self, String> {
        let patch = convert_component_patch(definition.components(), definition.removed_components())?;
        let mut components = DataComponents::new();
        patch.apply_patch_to(&mut components);
        Self {
            java_identifier: definition.identifier().to_string(),
            definition,
            components,
            vanilla_mapping: None,
            runtime_id,
            protocol_version,
        }
        .validated()
    }

    fn validated(self) -> Result<Self, String> {
        let stack_size = self.number(DataComponentType::MaxStackSize).unwrap_or(0);
        let max_damage = self.number(DataComponentType::MaxDamage).unwrap_or(0);
        if stack_size > 1 && max_damage > 0 {
            return Err("Stack size must be 1 when max damage is above 0".to_string());
        }
        Ok(self)
    }

    pub fn number(&self, component: DataComponentType) -> Option<i32> {
        self.components.get_int(component)
    }
}
