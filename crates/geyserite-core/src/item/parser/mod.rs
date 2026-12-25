//! Ported from: org/geysermc/geyser/item/parser/

mod item_stack_parser;

pub use item_stack_parser::{
    java_item_stack_to_bedrock, parse_data_component_patch, parse_item_stack,
    parse_resolvable_profile,
};
