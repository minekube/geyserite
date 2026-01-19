//! Shulker box item with container contents
//!
//! Ported from: org/geysermc/geyser/item/type/ShulkerBoxItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/ShulkerBoxItem.java

use crate::inventory::item::Potion;
use crate::item::r#type::{ArrowItem, BlockItem, PotionItem};
use crate::item::{Items, TooltipOptions};
use crate::level::block::r#type::Block;
use crate::session::GeyserSession;
use crate::text::ChatColor;
use crate::translator::item::{BedrockItemBuilder, CustomItemTranslator, ItemTranslator};
use geyserite_protocol_java::data::component::{DataComponents, DataComponentType};

/// Shulker box with stored container contents
pub struct ShulkerBoxItem {
    base: BlockItem,
}

impl ShulkerBoxItem {
    /// Creates a new shulker box item
    pub fn new(builder: BlockItem::Builder, block: Block, other_blocks: Vec<Block>) -> Self {
        Self {
            base: BlockItem::new(builder, block, other_blocks),
        }
    }

    /// Translates components to Bedrock format with container items
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        let Some(contents) = components.get(DataComponentTypes::Container) else {
            // Empty shulker box
            return;
        };

        if contents.is_empty() {
            return;
        }

        let mut items_list = Vec::new();
        for (slot, item) in contents.iter().enumerate() {
            if item.id() == Items::AIR_ID {
                continue;
            }

            let box_mapping = session.item_mappings().get_mapping(item.id());

            let mut bedrock_data = box_mapping.bedrock_data();
            let mut bedrock_identifier = box_mapping.bedrock_identifier().to_string();
            let box_components = item.data_components_patch();

            if let Some(box_components) = box_components {
                // Check for custom items
                if let Some(custom_item_definition) =
                    CustomItemTranslator::get_custom_item(box_components, box_mapping)
                {
                    bedrock_identifier = custom_item_definition.identifier().to_string();
                    bedrock_data = 0;
                } else {
                    // Manual checks for potions/tipped arrows
                    let java_item = box_mapping.java_item();
                    if java_item.is::<PotionItem>() || java_item.is::<ArrowItem>() {
                        if let Some(potion_contents) =
                            box_components.get(DataComponentTypes::PotionContents)
                        {
                            if let Some(potion) = Potion::get_by_java_id(potion_contents.potion_id()) {
                                bedrock_data = potion.bedrock_id();
                            }
                        }
                    }
                }
            }

            // Final item tag to add to the list
            let mut box_item_nbt = BedrockItemBuilder::create_item_nbt(
                &bedrock_identifier,
                item.amount(),
                bedrock_data,
            );
            box_item_nbt.insert(
                "Slot".to_string(),
                bedrockrs_nbt::NbtValue::Byte(slot as i8),
            );
            // WasPickedUp: Bedrock-specific flag, purpose unclear but included for compatibility
            box_item_nbt.insert("WasPickedUp".to_string(), bedrockrs_nbt::NbtValue::Byte(0));

            // Only the display name is what we have interest in, so just translate that if relevant
            if let Some(box_components) = box_components {
                if let Some(mut custom_name) =
                    ItemTranslator::get_custom_name(session, box_components, box_mapping, '7', false, true)
                {
                    // Fix count display (e.g., x16) with incorrect color due to some items with colored names
                    if custom_name.contains(&format!("{}", ChatColor::Escape)) {
                        custom_name.push_str(&format!("{}{}", ChatColor::Reset, ChatColor::Gray));
                    }

                    let mut tag_builder = bedrockrs_nbt::NbtMap::builder();
                    let mut display_builder = bedrockrs_nbt::NbtMap::builder();
                    display_builder.insert(
                        "Name".to_string(),
                        bedrockrs_nbt::NbtValue::String(custom_name),
                    );
                    tag_builder.insert(
                        "display".to_string(),
                        bedrockrs_nbt::NbtValue::Compound(display_builder.build()),
                    );
                    box_item_nbt.insert(
                        "tag".to_string(),
                        bedrockrs_nbt::NbtValue::Compound(tag_builder.build()),
                    );
                }
            }

            items_list.push(bedrockrs_nbt::NbtValue::Compound(box_item_nbt.build()));
        }

        builder.put_list("Items", bedrockrs_nbt::NbtType::Compound, items_list);
    }
}
