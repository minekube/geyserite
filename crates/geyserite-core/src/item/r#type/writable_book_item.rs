//! Writable book item with page content
//!
//! Ported from: org/geysermc/geyser/item/type/WritableBookItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/WritableBookItem.java

use crate::item::r#type::Item;
use crate::item::TooltipOptions;
use crate::session::GeyserSession;
use crate::translator::item::BedrockItemBuilder;
use crate::translator::text::MessageTranslator;
use geyserite_protocol_java::protocol::data::game::item::component::{DataComponents, DataComponentTypes};

/// Writable book (book and quill) with page content
pub struct WritableBookItem {
    base: Item,
}

impl WritableBookItem {
    /// Creates a new writable book item
    pub fn new(java_identifier: String, builder: Item::Builder) -> Self {
        Self {
            base: Item::new(java_identifier, builder),
        }
    }

    /// Translates components to Bedrock format with pages
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        let Some(book_content) = components.get(DataComponentTypes::WritableBookContent) else {
            return;
        };

        let mut bedrock_pages = Vec::new();
        for page in book_content.pages() {
            let mut page_builder = bedrockrs_nbt::NbtMap::builder();
            page_builder.insert("photoname".to_string(), bedrockrs_nbt::NbtValue::String("".to_string()));
            page_builder.insert(
                "text".to_string(),
                bedrockrs_nbt::NbtValue::String(MessageTranslator::convert_message_lenient(page.raw()))
            );
            bedrock_pages.push(bedrockrs_nbt::NbtValue::Compound(page_builder.build()));
        }

        builder.put_list("pages", bedrockrs_nbt::NbtType::Compound, bedrock_pages);
    }
}
