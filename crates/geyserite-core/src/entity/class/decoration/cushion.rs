//! Cushions, which players sit on
//!
//! Ported from: org/geysermc/geyser/entity/type/CushionEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::{Cx, EntityClass, Root};
use crate::util::{InteractionResult, InteractiveTag};

/// Bedrock counts the colors from the other end
const LAST_COLOR: i32 = 15;

#[derive(Default)]
pub struct CushionEntity {
    parent: Root,
}

impl EntityClass for CushionEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Java doesn't send the color of white ones
        self.set_dye_color(cx, 0);
    }

    fn test_interaction(&self, cx: Cx, _hand: Hand) -> InteractiveTag {
        if can_sit(cx) {
            InteractiveTag::Sit
        } else {
            InteractiveTag::None
        }
    }

    fn interact(&self, cx: Cx, _hand: Hand) -> InteractionResult {
        if can_sit(cx) {
            InteractionResult::Consume
        } else {
            InteractionResult::Pass
        }
    }
}

impl CushionEntity {
    pub fn set_dye_color(&self, cx: Cx, color: i32) {
        cx.put_int(entity_data_id::VARIANT, (color - LAST_COLOR).abs());
    }
}

fn can_sit(cx: Cx) -> bool {
    !cx.session.sneaking() && !cx.has_passengers()
}
