//! What every block and item of Java is in Bedrock, read from the files the proxy is built with, but
//! without its code

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use geyserite_test_harness::client::{describe_states, read_list};
use serde::Deserialize;
use valence_nbt::Value;

/// These are always in water, so they have no property for it.
const ALWAYS_IN_WATER: [&str; 5] = ["bubble_column", "kelp", "kelp_plant", "seagrass", "tall_seagrass"];

/// Geyser defines these itself: Bedrock does not have them, or they break faster there, or it does
/// not know all their states.
const OWN_BLOCKS: [&str; 7] = [
    "brown_mushroom_block",
    "crying_obsidian",
    "mushroom_stem",
    "obsidian",
    "red_mushroom_block",
    "test_block",
    "test_instance_block",
];

#[derive(Deserialize)]
struct JavaBlock {
    id: String,
    #[serde(default)]
    states: Vec<(String, Vec<String>)>,
    class: Option<String>,
    entity: Option<String>,
}

/// One state of a block
pub struct Block {
    /// Without `minecraft:`
    pub id: String,
    pub properties: BTreeMap<String, String>,
    /// The type of the block in Java, if it does more than others
    pub class: Option<String>,
    /// The type of its block entity
    pub entity: Option<String>,
    /// As the client describes it
    pub bedrock: String,
    pub has_water: bool,
}

impl Block {
    pub fn property(&self, name: &str) -> Option<&str> {
        self.properties.get(name).map(String::as_str)
    }
}

/// As commands name it
impl std::fmt::Display for Block {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let properties: Vec<_> = self.properties.iter().map(|(name, value)| format!("{name}={value}")).collect();
        write!(f, "minecraft:{}[{}]", self.id, properties.join(","))
    }
}

fn resource(name: &str) -> Result<Vec<u8>> {
    let file = format!("{}/../../resources/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&file).context(file)
}

/// Every state of every block, in the order of their ids
pub fn blocks() -> Result<Vec<Block>> {
    let java: Vec<JavaBlock> = serde_json::from_slice(&resource("mappings/block_states.json")?)?;
    let mut bedrock = read_list("mappings/blocks.nbt", "bedrock_mappings")?.into_iter();
    let mut blocks = Vec::new();
    for block in java {
        let count: usize = block.states.iter().map(|(_, values)| values.len()).product();
        for index in 0..count {
            // The last property changes first
            let mut rest = index;
            let mut properties = BTreeMap::new();
            for (name, values) in block.states.iter().rev() {
                properties.insert(name.clone(), values[rest % values.len()].clone());
                rest /= values.len();
            }
            let mapping = bedrock.next().with_context(|| format!("{} has no mapping", block.id))?;
            let bedrock = if OWN_BLOCKS.contains(&&*block.id) {
                let value = |value: &str| match value {
                    "true" => "1".to_owned(),
                    "false" => "0".to_owned(),
                    other => other.to_owned(),
                };
                let states: Vec<_> = properties.iter().map(|(name, it)| format!("{name}={}", value(it))).collect();
                format!("geyser_custom:{}[{}]", block.id, states.join(","))
            } else {
                let name = match mapping.get("bedrock_identifier") {
                    Some(Value::String(name)) => name,
                    _ => &block.id,
                };
                let states = match mapping.get("state") {
                    Some(Value::Compound(states)) => describe_states(states),
                    _ => String::new(),
                };
                format!("minecraft:{name}[{states}]")
            };
            let is_waterlogged = properties.get("waterlogged").is_some_and(|it| it == "true");
            blocks.push(Block {
                id: block.id.clone(),
                class: block.class.clone(),
                entity: block.entity.clone(),
                bedrock,
                has_water: is_waterlogged || ALWAYS_IN_WATER.contains(&&*block.id),
                properties,
            });
        }
    }
    anyhow::ensure!(bedrock.next().is_none(), "there are more mappings than blocks");
    Ok(blocks)
}

/// Java has an item for each of these, but Bedrock only has one with different data.
const MAPS: [(&str, i32); 16] = [
    ("abandoned_camp_map", 18),
    ("buried_ancient_city_map", 23),
    ("buried_mineshaft_map", 24),
    ("buried_treasure_map", 5),
    ("buried_trial_chambers_map", 14),
    ("desert_pyramid_map", 25),
    ("desert_village_map", 11),
    ("jungle_pyramid_map", 12),
    ("ocean_monument_map", 3),
    ("plains_village_map", 9),
    ("savanna_village_map", 10),
    ("snowy_village_map", 7),
    ("swamp_hut_map", 13),
    ("taiga_village_map", 8),
    ("warm_ocean_ruins_map", 26),
    ("woodland_mansion_map", 4),
];

#[derive(Deserialize)]
struct BedrockItem {
    bedrock_identifier: String,
    #[serde(default)]
    bedrock_data: i32,
}

/// One item of Java
pub struct Item {
    pub id: String,
    pub bedrock: String,
    pub damage: i32,
}

pub fn items() -> Result<Vec<Item>> {
    let items: BTreeMap<String, BedrockItem> = serde_json::from_slice(&resource("mappings/items.json")?)?;
    let items = items.into_iter().filter(|(id, _)| id != "minecraft:air");
    let item = |(id, item): (String, BedrockItem)| {
        let map = MAPS.iter().find(|(map, _)| id == format!("minecraft:{map}"));
        let damage = map.map_or(item.bedrock_data, |(_, data)| *data);
        let bedrock = match &*id {
            // Bedrock has none, so this is one of Geyser's own items
            "minecraft:furnace_minecart" => "geysermc:furnace_minecart".to_owned(),
            "minecraft:test_block" => "geyser_custom:test_block".to_owned(),
            "minecraft:test_instance_block" => "geyser_custom:test_instance_block".to_owned(),
            // Bedrock has an item for each level
            "minecraft:light" => "minecraft:light_block_15".to_owned(),
            _ => item.bedrock_identifier,
        };
        Item { id, bedrock, damage }
    };
    Ok(items.map(item).collect())
}
