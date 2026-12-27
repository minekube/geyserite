//! Minecarts that show a block, as long as the server doesn't choose another one
//!
//! Ported from: org/geysermc/geyser/entity/type/DefaultBlockMinecartEntity.java
//! Ported from: org/geysermc/geyser/entity/type/CommandBlockMinecartEntity.java
//! Ported from: org/geysermc/geyser/entity/type/FurnaceMinecartEntity.java
//! Ported from: org/geysermc/geyser/entity/type/SpawnerMinecartEntity.java

use bedrock_protocol_rs::packet::{ContainerOpenPacket, ContainerType};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use geyserite_protocol_java::data::EntityType;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::{Cx, EntityClass, Field};
use super::MinecartEntity;
use crate::level::block::java_block::JavaBlock;
use crate::translator::text::convert_message;
use crate::translator::text_budget::TextBudget;
use crate::util::{InteractionResult, InteractiveTag};

const DEFAULT_OFFSET: i32 = 6;

#[derive(Default)]
pub struct DefaultBlockMinecartEntity {
    parent: MinecartEntity,
    /// 0 is the default block
    custom_block: Field<i32>,
    custom_block_offset: Field<i32>,
    is_furnace_lit: Field<bool>,
}

impl EntityClass for DefaultBlockMinecartEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.put_byte(entity_data_id::CUSTOM_DISPLAY, 1);
        self.show_block(cx);
    }

    fn set_custom_block(&self, cx: Cx, java_state: i32) {
        self.custom_block.set(java_state);
        self.show_block(cx);
    }

    fn set_custom_block_offset(&self, cx: Cx, offset: i32) {
        self.custom_block_offset.set(offset);
        if self.custom_block.get() != 0 {
            cx.put_int(entity_data_id::DISPLAY_OFFSET, offset);
        }
    }
}

impl DefaultBlockMinecartEntity {
    fn show_block(&self, cx: Cx) {
        let (java_state, offset) = match self.custom_block.get() {
            0 => (self.default_block(cx), DEFAULT_OFFSET),
            custom_block => (custom_block, self.custom_block_offset.get()),
        };
        cx.put_int(entity_data_id::DISPLAY_BLOCK_STATE, cx.session.bedrock_block_id(java_state) as i32);
        cx.put_int(entity_data_id::DISPLAY_OFFSET, offset);
    }

    fn default_block(&self, cx: Cx) -> i32 {
        match cx.java_type() {
            // Bedrock would show a purple one
            EntityType::CommandBlockMinecart => {
                state_with("command_block", &[("conditional", "false"), ("facing", "north")])
            }
            EntityType::FurnaceMinecart => {
                let lit = if self.is_furnace_lit.get() { "true" } else { "false" };
                state_with("furnace", &[("facing", "north"), ("lit", lit)])
            }
            _ => state_with("spawner", &[]),
        }
    }
}

#[derive(Default)]
pub struct SpawnerMinecartEntity {
    parent: DefaultBlockMinecartEntity,
}

impl EntityClass for SpawnerMinecartEntity {
    inherit!();
}

#[derive(Default)]
pub struct FurnaceMinecartEntity {
    parent: DefaultBlockMinecartEntity,
}

impl EntityClass for FurnaceMinecartEntity {
    inherit!();

    fn interact(&self, _cx: Cx, _hand: Hand) -> InteractionResult {
        // Everybody can push it
        InteractionResult::Success
    }
}

impl FurnaceMinecartEntity {
    pub fn set_has_fuel(&self, cx: Cx, has_fuel: bool) {
        self.parent.is_furnace_lit.set(has_fuel);
        self.parent.show_block(cx);
    }
}

#[derive(Default)]
pub struct CommandBlockMinecartEntity {
    parent: DefaultBlockMinecartEntity,
}

impl EntityClass for CommandBlockMinecartEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Without these the client doesn't open its window
        cx.put_byte(entity_data_id::CONTAINER_TYPE, 16);
        cx.put_int(entity_data_id::CONTAINER_SIZE, 1);
        // And without this it doesn't send what was entered
        cx.put_byte(entity_data_id::COMMAND_BLOCK_ENABLED, 1);
    }

    fn test_interaction(&self, cx: Cx, _hand: Hand) -> InteractiveTag {
        if can_use_command_blocks(cx) {
            InteractiveTag::OpenContainer
        } else {
            InteractiveTag::None
        }
    }

    fn interact(&self, cx: Cx, _hand: Hand) -> InteractionResult {
        if !can_use_command_blocks(cx) {
            return InteractionResult::Pass;
        }
        // Java only opens the window on the client
        cx.session.send_packet(&ContainerOpenPacket {
            id: 1,
            container_type: ContainerType::CommandBlock,
            block_position_x: 0,
            block_position_y: 0,
            block_position_z: 0,
            unique_entity_id: cx.entity.geyser_id() as i64,
        });
        InteractionResult::Success
    }
}

impl CommandBlockMinecartEntity {
    pub fn set_command(&self, cx: Cx, command: String) {
        cx.put(entity_data_id::COMMAND_BLOCK_NAME, EntityDataValue::String(command));
    }

    pub fn set_last_output(&self, cx: Cx, output: String) {
        let output = TextBudget::NAME.run(|| convert_message(&output, &cx.session.locale()));
        cx.put(entity_data_id::COMMAND_BLOCK_LAST_OUTPUT, EntityDataValue::String(output));
    }
}

fn state_with(identifier: &str, properties: &[(&str, &str)]) -> i32 {
    JavaBlock::state_with(identifier, properties).map_or(0, |state| state.java_id())
}

fn can_use_command_blocks(cx: Cx) -> bool {
    const CREATIVE: u32 = 1;
    cx.session.game_mode() == CREATIVE && cx.session.op_permission_level() >= 2
}
