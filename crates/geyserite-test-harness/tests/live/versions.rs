//! Everybody can play, whichever version of the game they have.

use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::{
    BlockEntityDataPacket, ContainerType, RemoveObjectivePacket, SetDisplayObjectivePacket, SetScorePacket, StartGamePacket, TextPacket,
    TextType,
};
use bedrock_protocol_rs::types::ContainerSlotType;
use geyserite_core::network::protocol::all_supported_versions;
use geyserite_test_harness::client::{Client, Moment, Options, Player, Version, FUTURE, INVENTORY, OUTDATED, VERSIONS};

use crate::live::{Live, GROUND};

const X: i32 = 5000;

/// Steve has the newest version and stays, Alex comes back with every version.
pub async fn play_with_each(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", X, 0).await?;
    for version in VERSIONS {
        play(live, &steve, version).await.with_context(|| format!("with {}", version.name))?;
    }
    steve.leave().await;
    Ok(())
}

async fn play(live: &Live, steve: &Client, version: Version) -> Result<()> {
    // What some versions do not have is something else there
    let new = |since: i32, native: &'static str, fallback: &'static str| if version.protocol >= since { native } else { fallback };
    live.command(&format!("fill {} {GROUND} 2 {} {GROUND} 4 minecraft:air", X - 2, X + 6)).await?;
    live.command(&format!("setblock {} {GROUND} 4 minecraft:red_wool_stairs", X + 2)).await?;
    live.command(&format!("setblock {} {GROUND} 4 minecraft:snow_bricks", X + 3)).await?;

    let alex = live.join_at_with("Alex", &Options { version, ..live.options() }, X + 2, 0).await?;
    let start = alex.packets::<StartGamePacket>(Moment::START);
    ensure!(start.len() == 1, "the game starts {} times", start.len());

    // The world and the others
    let block = |x: i32, y: i32, z: i32, expected: &'static str| {
        let alex = &alex;
        async move { alex.until(&format!("there is {expected}"), |state| state.block(x, y, z) == Some(expected)).await }
    };
    block(X + 2, GROUND - 1, 0, "minecraft:grass_block").await?;
    block(X + 2, GROUND, 4, new(2193, "minecraft:red_wool_stairs", "minecraft:crimson_stairs")).await?;
    block(X + 3, GROUND, 4, new(2259, "minecraft:snow_bricks", "minecraft:quartz_bricks")).await?;
    alex.until("they see Steve", |state| state.player("Steve").is_some()).await?;
    steve.until("they see Alex", |state| state.player("Alex").is_some()).await?;
    live.command(&format!("summon minecraft:frostbite {} {GROUND} 6 {{NoAI:1b,Silent:1b,Tags:[\"guest\"]}}", X + 5)).await?;
    let mob = new(2259, "minecraft:frostbite", "minecraft:zombie");
    alex.until(&format!("they see the {mob}"), |state| state.entities_of(mob).next().is_some()).await?;
    live.command("kill @e[tag=guest]").await?;

    // Items and the chest
    let stairs = new(2193, "minecraft:red_wool_stairs", "minecraft:crimson_stairs");
    live.command("item replace entity Alex hotbar.3 with minecraft:red_wool_stairs 2").await?;
    alex.until(&format!("they have {stairs}"), |state| state.slot(INVENTORY, 3) == (stairs, 2)).await?;
    let at = (X + 2, GROUND, 2);
    live.command(&format!("setblock {} {} {} minecraft:chest", at.0, at.1, at.2)).await?;
    live.command(&format!("item replace block {} {} {} container.4 with minecraft:apple 7", at.0, at.1, at.2)).await?;
    block(at.0, at.1, at.2, "minecraft:chest").await?;
    let chest = open_chest(&alex, at).await?;
    alex.until("they see the apples", |state| state.slot(chest, 4) == ("minecraft:apple", 7)).await?;
    let stack = alex.state().item(INVENTORY, 3).cloned().context("the slot is gone")?;
    alex.move_stack((ContainerSlotType::HotbarAndInventory, 3), (ContainerSlotType::LevelEntity, 26), &stack).await?;
    let moved = format!("block {} {} {} Items[{{Slot:26b,id:\"minecraft:red_wool_stairs\",count:2}}]", at.0, at.1, at.2);
    live.server_says(&format!("execute if data {moved}"), "Test passed").await?;
    alex.close_container().await?;
    let chest = open_chest(&alex, at).await?;
    alex.until("the stairs are in the chest", |state| state.slot(chest, 26) == (stairs, 2)).await?;
    alex.close_container().await?;

    // Blocks they break and place themselves
    // The proxy closes the chest for them before the server knows, which would still send the planks to the chest
    alex.hold(1).await?;
    live.server_says("execute if data entity Alex {SelectedItemSlot:1}", "Test passed").await?;
    live.command("item replace entity Alex hotbar.1 with minecraft:oak_planks 3").await?;
    alex.until("they have planks", |state| state.slot(INVENTORY, 1).0 == "minecraft:oak_planks").await?;
    alex.click_block(X + 4, GROUND - 1, 2).await?;
    steve.until("Alex placed the planks", |state| state.block(X + 4, GROUND, 2) == Some("minecraft:oak_planks")).await?;
    alex.break_block(X + 4, GROUND, 2, 80);
    steve.until("Alex broke the planks", |state| state.block(X + 4, GROUND, 2) == Some("minecraft:air")).await?;
    let since = alex.now();
    live.command(&format!("setblock {} {GROUND} 2 minecraft:oak_sign{{front_text:{{messages:[\"Later\",\"\",\"\",\"\"]}}}}", X + 5))
        .await?;
    alex.packet::<BlockEntityDataPacket>(since, "they can read the sign", |it| it.block_position.x == X + 5).await?;

    // Moves of both
    alex.walk_to(X as f32 + 4.5, -2.5).await?;
    let is_at = |x: f32, z: f32| {
        move |player: &geyserite_test_harness::client::SeenEntity| {
            (player.position.x - x).abs() < 0.1 && (player.position.z - z).abs() < 0.1
        }
    };
    let there = is_at(X as f32 + 4.5, -2.5);
    steve.until("Alex walked", |state| state.player("Alex").is_some_and(there)).await?;
    steve.walk_to(X as f32 - 1.5, -1.5).await?;
    let there = is_at(X as f32 - 1.5, -1.5);
    alex.until("Steve walked", |state| state.player("Steve").is_some_and(there)).await?;

    // Chat
    for (from, to) in [(&alex, steve), (steve, &alex)] {
        let since = to.now();
        let message = format!("Hallo an {} über {}", to.name(), version.name);
        from.send(&TextPacket {
            text_type: TextType::Chat,
            source_name: from.name().to_owned(),
            message: message.clone(),
            xuid: from.player.xuid.clone(),
            ..Default::default()
        })
        .await?;
        to.packet::<TextPacket>(since, "they read the message", |it| {
            it.message.contains(&message) || it.parameters.iter().any(|it| it.contains(&message))
        })
        .await?;
    }

    // The scoreboard
    let since = alex.now();
    live.command("scoreboard objectives add points dummy \"Points\"").await?;
    live.command("scoreboard players set Alex points 7").await?;
    live.command("scoreboard objectives setdisplay sidebar points").await?;
    let shown = |it: &SetDisplayObjectivePacket| it.display_slot == "sidebar" && it.display_name.contains("Points");
    alex.packet(since, "the points are shown", shown).await?;
    alex.packet::<SetScorePacket>(since, "they have 7 points", |it| it.infos.iter().any(|info| info.score == 7)).await?;
    let since = alex.now();
    live.command("scoreboard players set Alex points 8").await?;
    alex.packet::<SetScorePacket>(since, "they have 8 points", |it| it.infos.iter().any(|info| info.score == 8)).await?;
    live.command("scoreboard objectives remove points").await?;
    alex.packet::<RemoveObjectivePacket>(since, "the points are gone", |_| true).await?;

    // They read why they have to go, and can come again
    live.command("kick Alex Time to go").await?;
    alex.until("they have to go", |state| state.ended.is_some()).await?;
    let reason = alex.state().ended.clone().unwrap_or_default();
    ensure!(reason.contains("Time to go"), "Alex is not told why, but: {reason}");
    steve.until("Alex is gone", |state| state.player("Alex").is_none()).await?;
    let alex = live.join_with("Alex", &Options { version, ..live.options() }).await?;
    alex.leave().await;
    steve.until("Alex left", |state| state.players.values().all(|player| player.name != "Alex")).await?;
    Ok(())
}

async fn open_chest(client: &Client, (x, y, z): (i32, i32, i32)) -> Result<u32> {
    client.click_block(x, y, z).await?;
    let is_open = |open: &bedrock_protocol_rs::packet::ContainerOpenPacket| open.container_type == ContainerType::Container;
    client.until("the chest is open", |state| state.open_container.as_ref().is_some_and(is_open)).await?;
    let id = client.state().open_container.as_ref().context("the chest closed again")?.id;
    Ok(u32::try_from(id)?)
}

/// Who has another version reads which ones work.
pub async fn too_old_or_too_new(live: &Live) -> Result<()> {
    for (version, title) in [(OUTDATED, "Outdated Bedrock client!"), (FUTURE, "Outdated Geyser proxy!")] {
        let Err(error) = Client::join(Player::new("Alex"), &Options { version, ..live.options() }).await else {
            anyhow::bail!("somebody joined with {}", version.name);
        };
        let reason = format!("{error:#}");
        ensure!(reason.contains(title), "somebody with {} does not read \"{title}\", but: {reason}", version.name);
        ensure!(reason.contains(&all_supported_versions()), "they do not read which versions work, but: {reason}");
    }
    Ok(())
}
