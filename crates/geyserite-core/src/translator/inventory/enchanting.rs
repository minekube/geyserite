//! The enchanting table
//!
//! Ported from: org/geysermc/geyser/translator/inventory/EnchantingInventoryTranslator.java
//! Ported from: org/geysermc/geyser/inventory/GeyserEnchantOption.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/EnchantingInventoryTranslator.java

use std::collections::BTreeSet;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    ContainerType, ItemStackRequest, ItemStackRequestAction, PlayerEnchantOptionsPacket,
};

use super::base::Outcome;
use super::block::{named_slots, BlockTranslator};
use super::request::Rejected;
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType::{EnchantingInput, EnchantingMaterial};
use crate::inventory::{BedrockEnchantment, EnchantOptionField, EnchantOptionState, InventoryHolder};
use crate::registry::java::JavaRegistries;
use crate::session::GeyserSession;

pub fn translator() -> BlockTranslator {
    let block = BlockInventoryHolder::new(
        "minecraft:enchanting_table",
        ContainerType::Enchantment,
        &["minecraft:enchanting_table"],
    );
    BlockTranslator {
        update_property,
        special_request,
        ..BlockTranslator::new(
            block,
            Updater::Ui,
            named_slots([(EnchantingInput, 14), (EnchantingMaterial, 15)]),
        )
    }
}

fn update_property(session: &GeyserSession, holder: &InventoryHolder, key: i32, value: i32) {
    let (option, field, value) = match key {
        0..=2 => (key, EnchantOptionField::XpCost, value),
        4..=6 => {
            let registries = session.java_registries();
            let enchantment = registries.registry(JavaRegistries::ENCHANTMENT).get(value);
            let bedrock = enchantment.map_or(-1, crate::item::enchantment::enchantment::Enchantment::bedrock_id);
            (key - 4, EnchantOptionField::BedrockEnchantIndex, bedrock)
        }
        7..=9 => (key - 7, EnchantOptionField::Level, value),
        _ => return,
    };
    let option = option as usize;

    let mut inventory = holder.inventory_mut();
    inventory.update_enchant_option(option, field, value);
    // Java sends each property as its own packet, so only update after all of them arrived
    if matches!(field, EnchantOptionField::Level) {
        if let Some(state) = inventory.take_enchant_option(option) {
            inventory.set_enchant_option_data(option, build_enchant_option(session, state));
            let options = inventory.enchant_option_data().to_vec();
            session.send_packet(&PlayerEnchantOptionsPacket::with_options(options));
        }
    }
}

/// The client chose one of the options, which it takes for recipes
fn special_request(
    session: &GeyserSession,
    holder: &Arc<InventoryHolder>,
    request: &ItemStackRequest,
) -> Option<Outcome> {
    let Some(ItemStackRequestAction::CraftRecipe { recipe_network_id, .. }) = request.actions.first()
    else {
        return None;
    };
    let button = {
        let inventory = holder.inventory();
        inventory
            .enchant_option_data()
            .iter()
            .position(|option| option.enchant_net_id == *recipe_network_id)
            .map(|index| inventory.enchant_options()[index].java_index as i32)
    };
    Some(button.ok_or(Rejected::Invalid).map(|button| {
        session.send_container_button_click(holder.java_id(), button);
        BTreeSet::new()
    }))
}

const ENCHANT_NAMES: [&str; 42] = [
    "tougher armor",
    "lukeeey",
    "fall better",
    "explode less",
    "camo toy",
    "armor stab",
    "breathe better",
    "water walk",
    "rtm five one six",
    "oof ouch owie",
    "enemy on fire",
    "spider sad",
    "aj ferguson",
    "redned",
    "more items thx",
    "fast tool",
    "give me block",
    "less breaky break",
    "cube craft",
    "strong arrow",
    "fist arrow",
    "spicy arrow",
    "many many arrows",
    "geyser",
    "come here fish",
    "you are elsa",
    "xp heals tools",
    "tim two zero three",
    "dragon proxy waz here",
    "stabby stab",
    "supreme mortal",
    "i like this",
    "avatar i guess",
    "more arrows",
    "in and out",
    "irauri ingot",
    "fly finder seventeen",
    "fast walk nether",
    "davchoo",
    "onechris",
    "death bringer thirteen",
    "kastle",
];

/// Port of `GeyserEnchantOption.build`.
fn build_enchant_option(
    session: &GeyserSession,
    option: EnchantOptionState,
) -> bedrock_protocol_rs::packet::EnchantOptionData {
    use bedrock_protocol_rs::packet::{EnchantData, EnchantOptionData};
    let enchants = if option.level == -1 {
        vec![]
    } else if option.bedrock_enchant_index == -1 {
        vec![EnchantData::new(BedrockEnchantment::INVALID as u32, 1)]
    } else {
        vec![EnchantData::new(
            option.bedrock_enchant_index as u32,
            option.level as u8,
        )]
    };
    let name = if option.bedrock_enchant_index == -1 {
        "eclipselikesshells".to_string()
    } else {
        ENCHANT_NAMES
            .get(option.bedrock_enchant_index as usize)
            .copied()
            .unwrap_or("eclipselikesshells")
            .to_string()
    };
    EnchantOptionData::new(
        option.xp_cost as u32,
        option.java_index as i32 + 16,
        vec![],
        enchants,
        vec![],
        name,
        if option.level == -1 {
            0
        } else {
            session.next_item_net_id() as u32
        },
    )
}
