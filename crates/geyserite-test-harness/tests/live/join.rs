use std::time::Duration;

use anyhow::{ensure, Result};
use bedrock_protocol_rs::packet::{ResourcePackChunkDataPacket, ResourcePacksInfoPacket};
use geyserite_test_harness::client::{Moment, Options, Transport, PATIENCE, VERSIONS};

use crate::live::{Live, GROUND};

pub async fn raknet(live: &Live) -> Result<()> {
    twice(live, &live.options()).await
}

pub async fn nethernet(live: &Live) -> Result<()> {
    twice(live, &Options { transport: Transport::NetherNet, ..live.options() }).await
}

/// Joins, leaves and joins again at once.
async fn twice(live: &Live, options: &Options) -> Result<()> {
    for _ in 0..2 {
        let steve = live.join_with("Steve", options).await?;
        live.server_says("list", "Steve").await?;
        steve
            .until("the ground under them is there", |state| {
                let at = state.feet();
                let below = state.block(at.x.floor() as i32, at.y.floor() as i32 - 1, at.z.floor() as i32);
                below.is_some_and(|block| block != "minecraft:air")
            })
            .await?;
        steve.leave().await;
    }
    Ok(())
}

/// Everybody can play together, whichever version of the game they have.
pub async fn every_version(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 50, 0).await?;
    for version in VERSIONS {
        let alex = live.join_with("Alex", &Options { version, ..live.options() }).await?;
        live.teleport(&alex, 52, GROUND, 0).await?;
        steve.until(&format!("they see Alex with {}", version.name), |state| state.player("Alex").is_some()).await?;
        alex.until("they see Steve", |state| state.player("Steve").is_some()).await?;
        let below = alex.state().block(52, GROUND - 1, 0).map(str::to_owned);
        ensure!(below.as_deref() == Some("minecraft:grass_block"), "Alex stands on {below:?} with {}", version.name);
        alex.leave().await;
        steve.until("Alex is gone", |state| state.player("Alex").is_none()).await?;
    }
    steve.leave().await;
    Ok(())
}

pub async fn with_resource_packs(live: &Live) -> Result<()> {
    let steve = live.join_with("Steve", &Options { downloads_packs: true, ..live.options() }).await?;
    let info = steve.packet::<ResourcePacksInfoPacket>(Moment::START, "it offers packs", |_| true).await?;
    ensure!(!info.resource_pack_infos.is_empty(), "the proxy does not offer its own pack");
    let parts = steve.packets::<ResourcePackChunkDataPacket>(Moment::START).len();
    ensure!(parts > 0, "Steve has not got any part of the pack");
    steve.leave().await;
    Ok(())
}

pub async fn ten_in_a_row(live: &Live) -> Result<()> {
    for round in 0..10 {
        let transport = if round % 2 == 0 { Transport::RakNet } else { Transport::NetherNet };
        let steve = live.join_with("Steve", &Options { transport, ..live.options() }).await?;
        steve.until(&format!("they have abilities in round {round}"), |state| state.abilities.is_some()).await?;
        steve.leave().await;
    }
    Ok(())
}

/// The server has to notice that somebody is gone who never said so.
pub async fn lost_client(live: &Live) -> Result<()> {
    let steve = live.join_to_vanish("Steve").await?;
    live.server_says("list", "Steve").await?;
    steve.vanish();
    // After ten silent seconds a RakNet connection is lost
    tokio::time::sleep(Duration::from_secs(5)).await;
    live.server_says("list", "There are 0 of").await?;
    let steve = live.join("Steve").await?;
    steve.until_within(PATIENCE, "they can play again", |state| state.spawned).await?;
    steve.leave().await;
    Ok(())
}
