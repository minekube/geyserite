//! The loom
//!
//! Ported from: org/geysermc/geyser/translator/inventory/LoomInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/LoomInventoryTranslator.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{ContainerType, ItemStackRequest, ItemStackRequestAction};
use geyserite_protocol_java::data::component::{DataComponentType, DataComponentValue};
use geyserite_protocol_java::data::component::{BannerPatternLayer, Holder};

use super::base::Outcome;
use super::block::{named_slots, BlockTranslator};
use super::request::Rejected;
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType::{LoomDye, LoomInput, LoomMaterial, LoomResult};
use crate::inventory::{
    BannerPattern, DyeColor, GeyserItemStack, InventoryHolder, InventoryHolderRef, SlotType,
};
use crate::registry::java::JavaRegistries;
use crate::session::cache::tags::BannerPatternTag;
use crate::session::GeyserSession;
use crate::text::brief;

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
        tracing::warn!("Unknown Bedrock pattern id: {}", brief(pattern_id));
        return Err(Rejected::Invalid);
    };
    let button = java_pattern_id(session, requested).and_then(|id| {
        let registries = session.java_registries();
        registries.raw_tag(&BannerPatternTag::NO_ITEM_REQUIRED).iter().position(|pattern| *pattern == id)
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
    session.java_registries().registry(JavaRegistries::BANNER_PATTERN).id(pattern.java_identifier())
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
    let mut components = banner.component_patch().unwrap_or_default();
    let mut layers = match components.remove(DataComponentType::BannerPatterns) {
        Some(DataComponentValue::BannerPatterns(layers)) => layers,
        _ => Vec::new(),
    };
    layers.push(BannerPatternLayer { pattern: Holder::RegistryId(pattern), color_id: color });
    components.put(DataComponentType::BannerPatterns, DataComponentValue::BannerPatterns(layers));
    GeyserItemStack::with_data_components(banner.java_id(), banner.amount(), components)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Inventory;
    use crate::privacy::tests::logged;
    use crate::translator::protocol::bedrock::item_stack_request::BedrockItemStackRequestTranslator;
    use crate::translator::PacketTranslator;
    use bedrock_protocol_rs::packet::ItemStackRequestPacket;

    #[tokio::test]
    async fn a_client_cannot_write_the_log() {
        let session = GeyserSession::shared_for_test().await;
        let holder = InventoryHolder::new(Inventory::new(1, 4, None), Arc::new(translator()));
        session.set_current_inventory(Some(InventoryHolderRef::Container(Arc::new(holder))));
        let request = |request_id| {
            let pattern_id = format!("a\n[INFO] b{}", "c".repeat(30_000));
            let results = ItemStackRequestAction::CraftResultsDeprecated { result_items: vec![], times_crafted: 1 };
            let pattern = ItemStackRequestAction::CraftLoom { pattern_id, times_crafted: 1 };
            ItemStackRequest::new(request_id, vec![pattern, results])
        };
        let packet = ItemStackRequestPacket { requests: (0..2).map(request).collect() };
        let log = logged(|| BedrockItemStackRequestTranslator.translate(&session, packet));
        assert_eq!(log.lines().filter(|line| line.contains("Unknown Bedrock pattern id: a\\n[INFO] b")).count(), 2);
        assert!(!log.contains("\n[INFO]") && log.len() < 5000, "{} bytes", log.len());
    }

    #[test]
    fn a_new_layer_comes_after_the_others() {
        let banner = with_pattern(&GeyserItemStack::from_item_stack(1, 2), 4, 14);
        let banner = with_pattern(&banner, 200, 0);
        assert_eq!((banner.java_id(), banner.amount()), (1, 2));
        let layer = |pattern, color_id| BannerPatternLayer {
            pattern: Holder::RegistryId(pattern),
            color_id,
        };
        assert_eq!(
            banner.component_patch().unwrap().get(DataComponentType::BannerPatterns),
            Some(&DataComponentValue::BannerPatterns(vec![layer(4, 14), layer(200, 0)]))
        );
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
