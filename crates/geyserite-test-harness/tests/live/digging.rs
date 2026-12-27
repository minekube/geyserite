//! How long blocks take to break, and what others see of it

use anyhow::{ensure, Result};
use bedrock_protocol_rs::packet::{
    level_events, LevelEventPacket, PlayerActionType, PlayerAuthInputData, PlayerBlockActionData,
};
use geyserite_test_harness::client::{Client, ClientState, Keys, INVENTORY};

use crate::live::{Live, GROUND};
use crate::movement::arrive;

/// The client shows the cracks at the speed the server breaks the block, and both agree on the end.
pub async fn times(live: &Live) -> Result<()> {
    const X: i32 = 5100;
    let steve = arrive(live, X).await?;
    live.command("item replace entity Steve hotbar.0 with minecraft:diamond_pickaxe").await?;
    steve.until("they have a pickaxe", |state| state.slot(INVENTORY, 0).0 == "minecraft:diamond_pickaxe").await?;
    steve.hold(0).await?;
    let pool = format!("fill {} {GROUND} -1 {} {} 1", X - 1, X + 1, GROUND + 2);
    for (what, block, effect, is_wet, ticks) in [
        ("with a pickaxe", "stone", None, false, 6),
        ("with haste", "stone", Some("haste"), false, 5),
        ("with conduit power", "stone", Some("conduit_power"), false, 5),
        ("with mining fatigue", "stone", Some("mining_fatigue"), false, 63),
        ("below water", "stone", None, true, 29),
        ("without the right tool", "dirt", None, false, 15),
    ] {
        live.paper.run("effect clear Steve").await?;
        if let Some(effect) = effect {
            live.command(&format!("effect give Steve minecraft:{effect} 60 1")).await?;
        }
        let at = (X, GROUND, 2);
        live.command(&format!("setblock {X} {GROUND} 2 minecraft:{block}")).await?;
        if is_wet {
            // Walls hold the water
            live.command(&format!("fill {} {GROUND} -2 {} {} 2 minecraft:glass", X - 2, X + 2, GROUND + 3)).await?;
            live.command(&format!("{pool} minecraft:water")).await?;
            live.command(&format!("setblock {X} {GROUND} 2 minecraft:{block}")).await?;
            steve
                .until("they are below water", |state| state.block(X, GROUND + 1, 0) == Some("minecraft:water"))
                .await?;
            steve.press(Keys::NONE, 15).await?;
        }
        let name = format!("minecraft:{block}");
        steve.until(&format!("there is {block}"), |state| state.block(at.0, at.1, at.2) == Some(&name)).await?;
        // The effect has to arrive as well
        steve.press(Keys::NONE, 5).await?;
        let since = steve.now();
        steve.break_block(at.0, at.1, at.2, ticks);
        let started = steve
            .packet::<LevelEventPacket>(since, &format!("the block cracks {what}"), |it| {
                it.event_type == level_events::BLOCK_START_BREAK
            })
            .await?;
        ensure!(
            started.data == 65535 / ticks as i32,
            "{block} breaks in {} ticks {what} instead of {ticks}",
            65535 / started.data.max(1)
        );
        live.server_says(&format!("execute if block {X} {GROUND} 2 minecraft:{block}"), "Test failed").await?;
        steve.press(Keys::NONE, 5).await?;
        let after = steve.state().block(at.0, at.1, at.2).map(str::to_owned);
        ensure!(after.as_deref() != Some(&name), "{block} is there again after they broke it {what}");
        if is_wet {
            live.command(&format!("fill {} {GROUND} -2 {} {} 2 minecraft:air", X - 2, X + 2, GROUND + 3)).await?;
        }
    }

    // The server does not believe somebody who is too fast, and the client sees the block again
    live.paper.run("effect clear Steve").await?;
    live.command(&format!("setblock {X} {GROUND} 2 minecraft:obsidian")).await?;
    // Geyser has an own block for it, since it takes longer to break in Java
    let is_there = |state: &ClientState| state.block(X, GROUND, 2) == Some("geyser_custom:obsidian");
    steve.until("there is obsidian", is_there).await?;
    let since = steve.now();
    steve.break_block(X, GROUND, 2, 10);
    steve.press(Keys::NONE, 20).await?;
    live.server_says(&format!("execute if block {X} {GROUND} 2 minecraft:obsidian"), "Test passed").await?;
    steve.until("there is obsidian again", is_there).await?;
    let updates = steve.packets::<bedrock_protocol_rs::packet::UpdateBlockPacket>(since);
    ensure!(!updates.is_empty(), "nobody told the client that the obsidian is still there");
    steve.leave().await;
    Ok(())
}

pub async fn cracks_of_others(live: &Live) -> Result<()> {
    const X: i32 = 5200;
    let steve = arrive(live, X).await?;
    let alex = live.join_at("Alex", X + 2, 0).await?;
    live.command(&format!("setblock {X} {GROUND} 2 minecraft:stone")).await?;
    alex.until("they see the stone", |state| state.block(X, GROUND, 2) == Some("minecraft:stone")).await?;
    let is_event = |packet: &LevelEventPacket, event| {
        let at = packet.position;
        packet.event_type == event && (at.x, at.y, at.z) == (X as f32, GROUND as f32, 2.0)
    };

    let since = steve.now();
    act(&alex, X, PlayerActionType::StartBreak);
    // 150 ticks without a tool
    for _ in 0..80 {
        act(&alex, X, PlayerActionType::BlockContinueDestroy);
    }
    steve
        .packet::<LevelEventPacket>(since, "the stone cracks", |it| is_event(it, level_events::BLOCK_START_BREAK))
        .await?;
    steve
        .packet::<LevelEventPacket>(since, "the cracks grow", |it| {
            is_event(it, level_events::BLOCK_UPDATE_BREAK) && it.data > 0
        })
        .await?;
    steve.press(Keys::NONE, 90).await?;
    let rates: Vec<i32> = steve
        .packets::<LevelEventPacket>(since)
        .iter()
        .filter(|it| is_event(it, level_events::BLOCK_UPDATE_BREAK))
        .map(|it| it.data)
        .collect();
    // Five stages. The first one can only guess, the others are at the real speed.
    let expected = 65535 / 150;
    let usual = rates.iter().filter(|rate| (expected / 2..expected * 2).contains(*rate)).count();
    ensure!(rates.len() >= 3 && usual * 2 > rates.len(), "the cracks grow with {rates:?} instead of {expected}");

    let since = steve.now();
    act(&alex, X, PlayerActionType::AbortBreak);
    steve
        .packet::<LevelEventPacket>(since, "the cracks are gone", |it| is_event(it, level_events::BLOCK_STOP_BREAK))
        .await?;
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

fn act(client: &Client, x: i32, action: PlayerActionType) {
    client.input(move |input| {
        input.input_data.insert(PlayerAuthInputData::PerformBlockActions);
        input.player_actions.push(PlayerBlockActionData { action, block_position: (x, GROUND, 2), face: 1 });
    });
}
