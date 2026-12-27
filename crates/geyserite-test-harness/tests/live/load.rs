//! Many players at the same time for a few minutes

use std::time::Duration;

use anyhow::{ensure, Context, Result};
use futures::future::try_join_all;
use geyserite_test_harness::client::{Client, Keeps, Options, Transport, INVENTORY, VERSIONS};
use tokio::time::{interval, sleep, Instant};

use crate::live::{Live, GROUND};

const PLAYERS: usize = 20;
/// Every fourth player leaves and joins again all the time
const GUEST: usize = 4;
const BETWEEN_JOINS: Duration = Duration::from_millis(200);
/// How much more the proxy may need at the end than after it warmed up
const MAX_GROWTH: f64 = 1.1;

/// How long the players play, which `GEYSERITE_LIVE_LOAD_SECONDS` changes
pub fn duration() -> Result<Duration> {
    let seconds = std::env::var("GEYSERITE_LIVE_LOAD_SECONDS").unwrap_or_else(|_| "180".to_owned());
    Ok(Duration::from_secs(seconds.parse().context("GEYSERITE_LIVE_LOAD_SECONDS is no number")?))
}

/// Nobody gets stuck, because every step waits for its result, and the memory does not grow.
pub async fn twenty_at_once(live: &Live) -> Result<()> {
    let idle = live.proxy.memory().await?;
    let end = Instant::now() + duration()?;
    let (rounds, samples) =
        tokio::try_join!(try_join_all((0..PLAYERS).map(|index| play(live, index, end))), watch_memory(live, end),)?;
    let after = live.proxy.memory().await?;

    // What is loaded once is there after the first third
    let settled = &samples[samples.len() / 3..];
    let (first, last) = settled.split_at(settled.len() / 2);
    ensure!(!first.is_empty(), "{:?} is too short to see whether the memory grows", duration()?);
    let (before, now) = (average(first), average(last));
    let highest = samples.iter().copied().fold(0.0, f64::max);
    println!(
        "        {PLAYERS} players, {} rounds, the slowest {}. Memory of the proxy in MiB: {idle:.0} idle, {before:.0} \
         and later {now:.0} with everybody, at most {highest:.0}, {after:.0} when they left",
        rounds.iter().sum::<usize>(),
        rounds.iter().min().context("nobody played")?,
    );
    ensure!(now <= before * MAX_GROWTH, "the proxy needs {before:.0} MiB in the middle and {now:.0} MiB at the end");
    Ok(())
}

async fn watch_memory(live: &Live, end: Instant) -> Result<Vec<f64>> {
    let mut seconds = interval(Duration::from_secs(1));
    let mut samples = Vec::new();
    while Instant::now() < end {
        seconds.tick().await;
        samples.push(live.proxy.memory().await?);
    }
    Ok(samples)
}

fn average(samples: &[f64]) -> f64 {
    samples.iter().sum::<f64>() / samples.len() as f64
}

/// Plays until the end and returns how many rounds that were.
async fn play(live: &Live, index: usize, end: Instant) -> Result<usize> {
    let name = format!("Bot{index}");
    let options = Options {
        transport: if (index / GUEST).is_multiple_of(2) { Transport::RakNet } else { Transport::NetherNet },
        version: VERSIONS[index % VERSIONS.len()],
        keeps: Keeps::Teleports,
        ..live.options()
    };
    let (x, z) = (6000 + (index % 5) as i32 * 8, (index / 5) as i32 * 8);
    // Somebody who stays, to be seen by everybody
    let other = format!("Bot{}", if index == 1 { 2 } else { 1 });
    let mut rounds = 0;
    // They share an address, which may only have 8 connections for joining over NetherNet at a time
    sleep(BETWEEN_JOINS * index as u32).await;
    let mut client = live.join_at_with(&name, &options, x, z).await?;
    while Instant::now() < end {
        round(live, &client, &other, (x, z)).await.with_context(|| format!("in round {rounds}"))?;
        rounds += 1;
        if index.is_multiple_of(GUEST) {
            client.leave().await;
            client = live.join_at_with(&name, &options, x, z).await?;
        }
    }
    client.leave().await;
    Ok(rounds)
}

/// Walks away and back, places a block and breaks it again.
async fn round(live: &Live, client: &Client, other: &str, (x, z): (i32, i32)) -> Result<()> {
    let name = client.name();
    let (at_x, at_z) = (x as f32 + 0.5, z as f32 + 0.5);
    client.until(&format!("they see {other}"), |state| state.player(other).is_some()).await?;
    client.walk_to(at_x + 3.0, at_z).await?;
    client.walk_to(at_x, at_z).await?;

    live.command(&format!("item replace entity {name} hotbar.0 with minecraft:dirt 8")).await?;
    client.until("they have dirt", |state| state.slot(INVENTORY, 0) == ("minecraft:dirt", 8)).await?;
    client.hold(0).await?;
    let block = (x, GROUND, z + 2);
    client.click_block(block.0, block.1 - 1, block.2).await?;
    is(client, block, "minecraft:dirt").await?;
    live.server_says(&format!("execute if block {x} {GROUND} {} minecraft:dirt", z + 2), "Test passed").await?;
    client.break_block(block.0, block.1, block.2, 18);
    is(client, block, "minecraft:air").await?;
    // The dirt lies so near that they would sometimes pick it up, and have one more than the next round gives them
    live.server_says(&format!("execute if block {x} {GROUND} {} minecraft:air", z + 2), "Test passed").await?;
    live.paper.run(&format!("kill @e[type=item,x={x},y={GROUND},z={z},distance=..6]")).await?;
    Ok(())
}

async fn is(client: &Client, (x, y, z): (i32, i32, i32), name: &str) -> Result<()> {
    client.until(&format!("{x} {y} {z} is {name}"), |state| state.block(x, y, z) == Some(name)).await
}
