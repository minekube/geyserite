//! Written book item (signed book) with title, author, and pages
//!
//! Ported from: org/geysermc/geyser/item/type/WrittenBookItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/WrittenBookItem.java

use crate::item::r#type::Item;
use crate::item::TooltipOptions;
use crate::session::GeyserSession;
use crate::translator::item::BedrockItemBuilder;
use crate::translator::text::MessageTranslator;
use geyserite_protocol_java::protocol::data::game::item::component::{DataComponents, DataComponentTypes};

/// Written book (signed book) with title, author, generation, and pages
pub struct WrittenBookItem {
    base: Item,
}

impl WrittenBookItem {
    /// Maximum page edit length
    pub const MAXIMUM_PAGE_EDIT_LENGTH: usize = 1024;
    /// Maximum page count (Java edition limit - Bedrock has 50 page limit)
    pub const MAXIMUM_PAGE_COUNT: usize = 100;
    /// Maximum title length
    pub const MAXIMUM_TITLE_LENGTH: usize = 16;

    /// Creates a new written book item
    pub fn new(java_identifier: String, builder: Item::Builder) -> Self {
        Self {
            base: Item::new(java_identifier, builder),
        }
    }

    /// Translates components to Bedrock format with title, author, and pages
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        let Some(book_content) = components.get(DataComponentTypes::WrittenBookContent) else {
            return;
        };

        let mut bedrock_pages = Vec::new();
        for page in book_content.pages() {
            let mut page_builder = bedrockrs_nbt::NbtMap::builder();
            page_builder.insert("photoname".to_string(), bedrockrs_nbt::NbtValue::String("".to_string()));
            page_builder.insert(
                "text".to_string(),
                bedrockrs_nbt::NbtValue::String(MessageTranslator::convert_message(session, page.raw()))
            );
            bedrock_pages.push(bedrockrs_nbt::NbtValue::Compound(page_builder.build()));
        }

        builder.put_list("pages", bedrockrs_nbt::NbtType::Compound, bedrock_pages);
        builder.put_string("title", book_content.title().raw());
        builder.put_string("author", book_content.author());
        builder.put_int("generation", book_content.generation());
    }
}
