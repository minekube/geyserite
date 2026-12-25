use anyhow::Result;
use geyserite_protocol_java::data::EntityType;

use crate::stage::{Stage, GROUND};

const ZOO: i32 = 2000;

/// Nothing moves or burns, and both proxies see the same animals with the same colors.
pub async fn summon_all(stage: &Stage<'_>) -> Result<()> {
    stage.command("tick freeze").await?;
    stage.command(&format!("forceload add {ZOO} 0 {} 60", ZOO + 60)).await?;
    // Of an earlier run
    stage.command("kill @e[type=!minecraft:player]").await?;
    for (index, kind) in (0..).zip((0..).map_while(EntityType::from_id)) {
        let (x, z) = (ZOO + 4 * (index % 14), 4 * (index / 14));
        // Some can not be summoned, which is the same for both
        stage
            .command(&format!("summon minecraft:{} {x}.5 {GROUND} {z}.5 {{NoAI:1b,NoGravity:1b,PersistenceRequired:1b}}", kind.name()))
            .await?;
    }
    Ok(())
}

pub async fn every_entity(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    stage.visit(&steve, "the zoo", "minecraft:overworld", (ZOO + 26, GROUND, 26)).await?;
    stage.leave(steve).await
}
