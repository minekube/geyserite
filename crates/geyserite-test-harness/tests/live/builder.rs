//! What operators build with in creative mode

use std::collections::HashMap;

use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::{
    StructureBlockType, StructureRotation, StructureSettings, StructureTemplateRequestOperation, Vector3i,
};
use geyserite_test_harness::client::Client;
use nbtx::Value;
use tokio::time::sleep;

use crate::live::{Live, GROUND};
use crate::nbt::describe;

/// How long the server gets to do something that it must not do
const A_MOMENT: std::time::Duration = std::time::Duration::from_millis(500);

async fn becomes_operator(live: &Live, client: &Client) -> Result<()> {
    live.command(&format!("op {}", client.name())).await?;
    live.command(&format!("gamemode creative {}", client.name())).await?;
    client.until("they are in creative mode", |state| state.game_type == 1).await
}

/// Clicks on a block, whose screen has to open.
async fn opens(client: &Client, x: i32, window: ContainerType) -> Result<()> {
    let since = client.now();
    client.click_block(x, GROUND, 3).await?;
    let what = format!("the screen {window:?} opens");
    client.packet::<ContainerOpenPacket>(since, &what, |it| it.container_type == window).await?;
    client.close_container().await
}

pub async fn command_block(live: &Live) -> Result<()> {
    const X: i32 = 4200;
    let at = Vector3i::new(X, GROUND, 3);
    let block = format!("{X} {GROUND} 3");
    let steve = live.join_at("Steve", X, 0).await?;
    let alex = live.join_at("Alex", X + 2, 0).await?;
    becomes_operator(live, &steve).await?;
    live.command(&format!("setblock {block} minecraft:command_block{{Command:\"say old\"}}")).await?;
    let is_there = |name: &'static str| {
        move |state: &geyserite_test_harness::client::ClientState| state.block(X, GROUND, 3) == Some(name)
    };
    steve.until("the block is there", is_there("minecraft:command_block")).await?;
    alex.until("Alex sees the block", is_there("minecraft:command_block")).await?;
    opens(&steve, X, ContainerType::CommandBlock).await?;
    let known = steve.state().block_entities.get(&(X, GROUND, 3)).map(|tag| describe(tag.as_map())).unwrap_or_default();
    ensure!(known.contains("Command:\"say old\""), "the client only knows {known}");

    let update = CommandBlockUpdatePacket {
        is_block: true,
        block_position: at,
        mode: CommandBlockMode::Repeat,
        redstone_mode: true,
        conditional: true,
        command: "say new".to_owned(),
        output_tracked: false,
        ..Default::default()
    };
    steve.send(&update).await?;
    live.has_data(&format!("block {block} {{Command:\"say new\",auto:0b,TrackOutput:0b}}")).await?;
    live.server_says(
        &format!("execute if block {block} minecraft:repeating_command_block[conditional=true]"),
        "Test passed",
    )
    .await?;
    for client in [&steve, &alex] {
        client.until("they see the new block", is_there("minecraft:repeating_command_block")).await?;
    }

    // Nobody else can open or change it
    let since = alex.now();
    alex.click_block(X, GROUND, 3).await?;
    alex.send(&CommandBlockUpdatePacket { command: "say no".to_owned(), ..update.clone() }).await?;
    sleep(A_MOMENT).await;
    ensure!(alex.packets::<ContainerOpenPacket>(since).is_empty(), "the command block opens for everybody");
    live.has_data(&format!("block {block} {{Command:\"say new\"}}")).await?;

    // Without redstone it runs at once
    let gold = format!("{X} {} 3", GROUND + 1);
    let update = CommandBlockUpdatePacket {
        mode: CommandBlockMode::Impulse,
        redstone_mode: false,
        conditional: false,
        command: format!("setblock {gold} minecraft:gold_block"),
        output_tracked: true,
        ..update
    };
    steve.send(&update).await?;
    live.server_says(&format!("execute if block {gold} minecraft:gold_block"), "Test passed").await?;
    live.has_data(&format!("block {block} {{auto:1b,TrackOutput:1b,SuccessCount:1}}")).await?;
    steve.until("they see what it did", |state| state.block(X, GROUND + 1, 3) == Some("minecraft:gold_block")).await?;

    // The one in a minecart is an entity
    live.command(&format!("summon minecraft:command_block_minecart {X} {GROUND} -3 {{Command:\"say old\"}}")).await?;
    let minecart = "minecraft:command_block_minecart";
    steve.until("they see the minecart", |state| state.entities_of(minecart).next().is_some()).await?;
    let id = steve.state().entities.iter().find(|(_, it)| it.identifier == minecart).map(|(id, _)| *id);
    let update = CommandBlockUpdatePacket {
        minecart_runtime_entity_id: id.context("the minecart is gone")?,
        command: "say cart".to_owned(),
        output_tracked: true,
        ..Default::default()
    };
    steve.send(&update).await?;
    live.has_data(&format!("entity @e[type={minecart},limit=1] {{Command:\"say cart\"}}")).await?;
    live.command(&format!("kill @e[type={minecart}]")).await?;
    live.command(&format!("fill {X} {GROUND} 3 {X} {} 3 minecraft:air", GROUND + 1)).await?;
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

/// Saves some blocks, and loads them somewhere else.
pub async fn structure_block(live: &Live) -> Result<()> {
    const X: i32 = 4240;
    const NAME: &str = "minecraft:live_test";
    let steve = live.join_at("Steve", X, 0).await?;
    becomes_operator(live, &steve).await?;
    live.command(&format!("fill {X} {GROUND} 3 {} {} 15 minecraft:air", X + 12, GROUND + 4)).await?;
    // Two blocks to the east, one up, and three to the south
    live.command(&format!("setblock {} {GROUND} 4 minecraft:gold_block", X + 1)).await?;
    live.command(&format!("setblock {} {GROUND} 4 minecraft:iron_block", X + 2)).await?;
    live.command(&format!("setblock {} {GROUND} 6 minecraft:diamond_block", X + 1)).await?;
    live.command(&format!("setblock {X} {GROUND} 3 minecraft:structure_block[mode=save]")).await?;
    live.command(&format!("setblock {} {GROUND} 3 minecraft:structure_block[mode=load]", X + 6)).await?;
    // Blocks that change in the same tick come in any order
    steve
        .until("both structure blocks are there", |state| {
            [X, X + 6].into_iter().all(|x| state.block(x, GROUND, 3) == Some("minecraft:structure_block"))
        })
        .await?;
    opens(&steve, X, ContainerType::StructureEditor).await?;

    let settings =
        StructureSettings { size: Vector3i::new(2, 1, 3), offset: Vector3i::new(1, 0, 1), ..Default::default() };
    let save = StructureBlockUpdatePacket {
        block_position: Vector3i::new(X, GROUND, 3),
        name: NAME.to_owned(),
        structure_type: StructureBlockType::Save,
        bounding_box_visible: true,
        settings,
        powered: true,
        ..Default::default()
    };
    steve.send(&save).await?;
    live.has_data(&format!(
        "block {X} {GROUND} 3 {{name:\"{NAME}\",mode:\"SAVE\",posX:1,posY:0,posZ:1,sizeX:2,sizeY:1,sizeZ:3}}"
    ))
    .await?;

    // The client asks how big it is, and turns it
    let at = Vector3i::new(X + 6, GROUND, 3);
    let since = steve.now();
    let turned = StructureSettings { rotation: StructureRotation::Rotate90, ..Default::default() };
    steve
        .send(&StructureTemplateDataRequestPacket {
            name: NAME.to_owned(),
            position: at,
            settings: turned.clone(),
            operation: StructureTemplateRequestOperation::QuerySavedStructure,
        })
        .await?;
    let answer = steve
        .packet::<StructureTemplateDataResponsePacket>(since, "they hear about the structure", |it| it.name == NAME)
        .await?;
    ensure!(answer.save, "the structure is not found");
    let tag: HashMap<String, Value> = nbtx::from_net_bytes(&mut std::io::Cursor::new(&answer.tag))?;
    ensure!(describe(&tag).contains("size:[2,1,3]"), "the structure is {}", describe(&tag));

    let load = StructureBlockUpdatePacket {
        block_position: at,
        structure_type: StructureBlockType::Load,
        settings: StructureSettings { size: Vector3i::new(2, 1, 3), offset: Vector3i::new(1, 0, 1), ..turned },
        ..save
    };
    steve.send(&load).await?;
    // Bedrock turns around the middle, so it is still next to the block. East is now south.
    let turned = [("gold", X + 9, 4), ("iron", X + 9, 5), ("diamond", X + 7, 4)];
    for (block, x, z) in turned {
        live.server_says(&format!("execute if block {x} {GROUND} {z} minecraft:{block}_block"), "Test passed").await?;
        let name = format!("minecraft:{block}_block");
        steve.until(&format!("they see the {block}"), |state| state.block(x, GROUND, z) == Some(&*name)).await?;
    }
    live.command(&format!("fill {X} {GROUND} 3 {} {GROUND} 15 minecraft:air", X + 12)).await?;
    steve.leave().await;
    Ok(())
}
