//! Lectern block with book state
//!
//! Ported from: org/geysermc/geyser/level/block/type/LecternBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/LecternBlock.java

use crate::level::block::property::Properties;
use crate::level::block::r#type::{Block, BlockState};
use crate::session::GeyserSession;
use crate::translator::level::block::entity::{BedrockChunkWantsBlockEntityTag, BlockEntityTranslator};
use crate::util::BlockEntityUtils;
use bedrockrs_proto_core::types::Vec3;

/// Lectern block that displays book state
pub struct LecternBlock {
    base: Block,
}

impl LecternBlock {
    /// Creates a new lectern block
    pub fn new(java_identifier: String, builder: Block::Builder) -> Self {
        Self {
            base: Block::new(java_identifier, builder),
        }
    }

    /// Creates block entity tag for chunk
    pub fn create_tag(
        &self,
        session: &GeyserSession,
        position: Vec3<i32>,
        block_state: &BlockState,
    ) -> bedrockrs_nbt::NbtMap {
        let has_book = block_state.get_value(Properties::HAS_BOOK);
        Self::get_base_lectern_tag(position, has_book)
    }

    /// Updates block entity when state changes
    pub fn update_block(
        &self,
        session: &GeyserSession,
        state: &BlockState,
        position: Vec3<i32>,
    ) {
        self.base.update_block(session, state, position);
        let has_book = state.get_value(Properties::HAS_BOOK);
        BlockEntityUtils::update_block_entity(
            session,
            &Self::get_base_lectern_tag(position, has_book),
            position,
        );
    }

    /// Gets base lectern tag with book state
    pub fn get_base_lectern_tag(position: Vec3<i32>, has_book: bool) -> bedrockrs_nbt::NbtMap {
        if has_book {
            let mut builder = Self::get_base_lectern_tag_builder(position, 1);

            // Create book NBT
            let mut book_builder = bedrockrs_nbt::NbtMap::builder();
            book_builder.insert("Count".to_string(), bedrockrs_nbt::NbtValue::Byte(1));
            book_builder.insert("Damage".to_string(), bedrockrs_nbt::NbtValue::Short(0));
            book_builder.insert("Name".to_string(), bedrockrs_nbt::NbtValue::String("minecraft:writable_book".to_string()));

            // Create tag with pages
            let mut tag_builder = bedrockrs_nbt::NbtMap::builder();
            let mut page_builder = bedrockrs_nbt::NbtMap::builder();
            page_builder.insert("photoname".to_string(), bedrockrs_nbt::NbtValue::String("".to_string()));
            page_builder.insert("text".to_string(), bedrockrs_nbt::NbtValue::String("".to_string()));

            tag_builder.insert(
                "pages".to_string(),
                bedrockrs_nbt::NbtValue::List(
                    bedrockrs_nbt::NbtType::Compound,
                    vec![bedrockrs_nbt::NbtValue::Compound(page_builder.build())],
                ),
            );

            book_builder.insert("tag".to_string(), bedrockrs_nbt::NbtValue::Compound(tag_builder.build()));
            builder.insert("book".to_string(), bedrockrs_nbt::NbtValue::Compound(book_builder.build()));

            builder.build()
        } else {
            Self::get_base_lectern_tag_builder(position, 0).build()
        }
    }

    /// Gets base lectern tag builder
    pub fn get_base_lectern_tag_builder(position: Vec3<i32>, pages: i32) -> bedrockrs_nbt::NbtMapBuilder {
        let mut builder = BlockEntityTranslator::get_constant_bedrock_tag("Lectern", position);
        builder.insert("isMovable".to_string(), bedrockrs_nbt::NbtValue::Byte(1));

        if pages != 0 {
            builder.insert("hasBook".to_string(), bedrockrs_nbt::NbtValue::Byte(1));
            builder.insert("totalPages".to_string(), bedrockrs_nbt::NbtValue::Int(1)); // we'll override it anyway
        }

        builder
    }
}

impl BedrockChunkWantsBlockEntityTag for LecternBlock {}
