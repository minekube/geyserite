//! What every block and item of Java is in Bedrock, read from the files the proxy is built with, but
//! without its code

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use geyserite_test_harness::client::{describe_states, read_list};
use serde::Deserialize;
use valence_nbt::Value;

/// These are always in water, so they have no property for it.
const ALWAYS_IN_WATER: [&str; 5] = ["bubble_column", "kelp", "kelp_plant", "seagrass", "tall_seagrass"];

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
            let name = match mapping.get("bedrock_identifier") {
                Some(Value::String(name)) => name,
                _ => &block.id,
            };
            let states = match mapping.get("state") {
                Some(Value::Compound(states)) => describe_states(states),
                _ => String::new(),
            };
            let is_waterlogged = properties.get("waterlogged").is_some_and(|it| it == "true");
            blocks.push(Block {
                id: block.id.clone(),
                class: block.class.clone(),
                entity: block.entity.clone(),
                bedrock: format!("minecraft:{name}[{states}]"),
                has_water: is_waterlogged || ALWAYS_IN_WATER.contains(&&*block.id),
                properties,
            });
        }
    }
    anyhow::ensure!(bedrock.next().is_none(), "there are more mappings than blocks");
    Ok(blocks)
}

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
    Ok(items.map(|(id, item)| Item { id, bedrock: item.bedrock_identifier, damage: item.bedrock_data }).collect())
}
