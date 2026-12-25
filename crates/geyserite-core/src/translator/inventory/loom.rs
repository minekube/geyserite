//! The loom
//!
//! Ported from: org/geysermc/geyser/translator/inventory/LoomInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/LoomInventoryTranslator.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{ContainerType, ItemStackRequest, ItemStackRequestAction};
use geyserite_protocol_java::data::component::{DataComponentType, DataComponentValue};
use geyserite_protocol_java::packet::{read_varint, write_varint};

use super::base::Outcome;
use super::block::{named_slots, BlockTranslator};
use super::request::Rejected;
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType::{LoomDye, LoomInput, LoomMaterial, LoomResult};
use crate::inventory::{
    BannerPattern, DyeColor, GeyserItemStack, InventoryHolder, InventoryHolderRef, SlotType,
};
use geyserite_protocol_java::data::ResourceKey;
use crate::session::GeyserSession;

const BANNER_PATTERN_REGISTRY: &str = "minecraft:banner_pattern";

pub fn translator() -> BlockTranslator {
    let block = BlockInventoryHolder::new(
        "minecraft:loom[facing=north]",
        ContainerType::Loom,
        &["minecraft:loom"],
    );
    let slots = named_slots([(LoomInput, 9), (LoomDye, 10), (LoomMaterial, 11), (LoomResult, 50)]);
    BlockTranslator {
        output: Some(3),
        output_type: SlotType::Output,
        // Items that are dyes in Bedrock but not in Java, such as bone meal
        rejects_item_place: |placement| {
            placement.destination_slot == Some(1)
                && placement.item.is_some_and(|item| !item.ends_with("_dye"))
        },
        special_request,
        ..BlockTranslator::new(block, Updater::Ui, slots)
    }
}

/// Without a pattern item, Java has to be told which of its buttons was pressed
fn special_request(
    session: &GeyserSession,
    holder: &Arc<InventoryHolder>,
    request: &ItemStackRequest,
) -> Option<Outcome> {
    let Some(ItemStackRequestAction::CraftLoom { pattern_id, .. }) = request.actions.first() else {
        return None;
    };
    if !holder.inventory().get_item(2).is_empty() {
        return None;
    }
    let result = request.actions.get(1);
    Some(press_button(session, holder, pattern_id, result).and_then(|()| {
        let holder = InventoryHolderRef::Container(holder.clone());
        session.carry_out_request(&holder, &request.actions)
    }))
}

fn press_button(
    session: &GeyserSession,
    holder: &InventoryHolder,
    pattern_id: &str,
    result: Option<&ItemStackRequestAction>,
) -> Result<(), Rejected> {
    let Some(ItemStackRequestAction::CraftResultsDeprecated { result_items, .. }) = result else {
        return Err(Rejected::Invalid);
    };
    let Some(requested) = BannerPattern::from_bedrock_identifier(pattern_id) else {
        tracing::warn!("Unknown Bedrock pattern id: {pattern_id}");
        return Err(Rejected::Invalid);
    };
    let button = java_pattern_id(session, requested).and_then(|id| {
        let no_items_required = session.tag_cache().get_raw(
            &ResourceKey::minecraft("banner_pattern"),
            &ResourceKey::minecraft("no_item_required"),
        );
        no_items_required.iter().position(|pattern| *pattern == id)
    });
    let button = button.ok_or(Rejected::Invalid)?;
    session.send_container_button_click(holder.java_id(), button as i32);

    // The result is only known to Bedrock until Java sends it as well
    let input = holder.inventory().get_item(0).copy_with_amount(1);
    let nbt = result_items.first().map(|result| result.item.nbt_data.as_slice());
    let layer = nbt.and_then(last_pattern).and_then(|(pattern, color)| {
        // Bedrock counts colors from the other end
        let color = DyeColor::from_id(u8::try_from(15 - color).ok()?)?;
        Some((java_pattern_id(session, pattern)?, i32::from(color.ordinal())))
    });
    let result = match layer {
        Some((pattern, color)) => with_pattern(&input, pattern, color),
        None => input,
    };
    holder.set_item(session, 3, result);
    Ok(())
}

fn java_pattern_id(session: &GeyserSession, pattern: BannerPattern) -> Option<i32> {
    let registries = session.registry_cache().read();
    registries.variant_registry_id(BANNER_PATTERN_REGISTRY, pattern.java_identifier())
}

/// The pattern and the color that the client added to the banner
fn last_pattern(nbt: &[u8]) -> Option<(BannerPattern, i32)> {
    let mut nbt = nbt;
    let Ok(nbtx::Value::Compound(tag)) = nbtx::from_le_bytes::<nbtx::Value, _>(&mut nbt) else {
        return None;
    };
    let Some(nbtx::Value::List(patterns)) = tag.get("Patterns") else {
        return None;
    };
    let Some(nbtx::Value::Compound(layer)) = patterns.last() else {
        return None;
    };
    match (layer.get("Pattern"), layer.get("Color")) {
        (Some(nbtx::Value::String(pattern)), Some(nbtx::Value::Int(color))) => {
            Some((BannerPattern::from_bedrock_identifier(pattern)?, *color))
        }
        _ => None,
    }
}

fn with_pattern(banner: &GeyserItemStack, pattern: i32, color: i32) -> GeyserItemStack {
    let mut components = banner.component_patch().cloned().unwrap_or_default();
    let layers = match components.get(DataComponentType::BannerPatterns) {
        Some(DataComponentValue::Raw(layers)) => append_layer(layers, pattern, color),
        _ => append_layer(&[0], pattern, color),
    };
    components.put(DataComponentType::BannerPatterns, DataComponentValue::Raw(layers));
    GeyserItemStack::with_data_components(banner.java_id(), banner.amount(), components)
}

/// Adds to the layers as Java writes them: their amount, then the pattern and the color of each.
fn append_layer(layers: &[u8], pattern: i32, color: i32) -> Vec<u8> {
    let mut rest = bytes::Bytes::copy_from_slice(layers);
    let count = read_varint(&mut rest).unwrap_or(0);

    let mut buf = bytes::BytesMut::new();
    write_varint(&mut buf, count + 1);
    buf.extend_from_slice(&rest);
    // 0 stands for a pattern that isn't in the registry
    write_varint(&mut buf, pattern + 1);
    write_varint(&mut buf, color);
    buf.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_layer_comes_after_the_others() {
        let one = append_layer(&[0], 4, 14);
        assert_eq!(one, [1, 5, 14]);
        assert_eq!(append_layer(&one, 200, 0), [2, 5, 14, 201, 1, 0]);
    }

    #[test]
    fn the_added_pattern_is_the_last_one() {
        let layer = |pattern: &str, color| {
            nbtx::Value::Compound(std::collections::HashMap::from([
                ("Pattern".to_string(), nbtx::Value::String(pattern.to_string())),
                ("Color".to_string(), nbtx::Value::Int(color)),
            ]))
        };
        let tag = nbtx::Value::Compound(std::collections::HashMap::from([(
            "Patterns".to_string(),
            nbtx::Value::List(vec![layer("bl", 3), layer("cr", 1)]),
        )]));
        let nbt = nbtx::to_le_bytes(&tag).unwrap();
        assert_eq!(last_pattern(&nbt), Some((BannerPattern::Cross, 1)));
        assert_eq!(last_pattern(&[]), None);
    }
}
