use std::collections::BTreeMap;

use anyhow::{Context, Result};

use crate::stage::Stage;

const SLOTS: usize = 36;

fn all_items() -> Result<Vec<String>> {
    let mappings = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/mappings/items.json");
    let items: BTreeMap<String, serde_json::Value> = serde_json::from_slice(&std::fs::read(mappings)?)?;
    Ok(items.into_keys().filter(|item| item != "minecraft:air").collect())
}

/// The inventory full of one item after the other
pub async fn every_item(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    for items in all_items()?.chunks(SLOTS) {
        let commands: Vec<String> = (0..).zip(items).map(|(slot, item)| {
            let slot = if slot < 9 { format!("hotbar.{slot}") } else { format!("inventory.{}", slot - 9) };
            format!("item replace entity Steve {slot} with {item}")
        }).collect();
        stage.step(&steve, items.first().context("no item")?, &commands).await?;
    }
    stage.leave(steve).await
}
