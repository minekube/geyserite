//! Players of Floodgate, and several at once

use anyhow::{ensure, Context, Result};
use futures::future::try_join_all;
use geyserite_test_harness::client::{Client, Options, Player, PATIENCE};

use crate::containers::CLIENTS;
use crate::stage::{reason, Server, Stage, GROUND};

/// The servers know the player by their Xbox account, and where they come from, though there are
/// three proxies in between.
pub async fn are_known_by_floodgate(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    let name = stage.name(&steve);
    let xuid: u64 = steve.player.xuid.parse()?;
    let get_uuid = format!("data get entity {name} UUID");
    let uuid = if stage.front.has_uuids_of_floodgate() {
        format!("[I; 0, 0, {}, {}]", (xuid >> 32) as i32, xuid as i32)
    } else {
        // Any, but the same everywhere
        let answer = stage.paper(Server::One).run(&get_uuid).await?;
        answer[answer.find("[I;").with_context(|| answer.clone())?..].trim().to_owned()
    };
    for server in [Server::One, Server::Two] {
        if server == Server::Two {
            stage.switch(&steve, server).await?;
        }
        stage.says(server, &get_uuid, &uuid).await?;
        let log = stage.network.log(server.name(), 60).await?;
        let [a, b, c] = CLIENTS;
        let line =
            log.lines().rfind(|line| line.contains(&name) && line.contains("logged in")).context("nobody logged in")?;
        ensure!(line.contains(&format!("/{a}.{b}.{c}.")), "the server {} sees another address: {line}", server.name());
    }
    steve.leave().await;
    Ok(())
}

pub async fn have_names_that_java_allows(stage: &Stage) -> Result<()> {
    for name in ["Big Steve 1", "Sixteen Letters9"] {
        let steve = stage.join(name).await?;
        stage.switch(&steve, Server::Two).await?;
        steve.leave().await;
    }
    Ok(())
}

pub async fn see_each_other_again(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    let alex = stage.join("Alex").await?;
    for on in [Server::One, Server::Two, Server::One] {
        if on != Server::One || stage.paper(Server::Two).run("list").await?.contains(&stage.name(&steve)) {
            stage.switch(&steve, on).await?;
            alex.until("Steve is gone", |state| state.player(&stage.name(&steve)).is_none()).await?;
            stage.switch(&alex, on).await?;
        }
        stage.teleport(on, &steve, 8, GROUND, 24).await?;
        stage.teleport(on, &alex, 10, GROUND, 24).await?;
        sees(stage, &steve, &alex).await?;
        sees(stage, &alex, &steve).await?;
    }
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

async fn sees(stage: &Stage, client: &Client, other: &Client) -> Result<()> {
    let name = stage.name(other);
    client
        .until(&format!("they see {name} with the right skin"), |state| {
            let uuid = state.player(&name).and_then(|seen| seen.player.as_ref()).map(|(uuid, _)| *uuid);
            uuid.and_then(|uuid| state.players.get(&uuid)).is_some_and(|listed| {
                !stage.front.has_uuids_of_floodgate() || listed.skin.skin_data == other.player.skin_pixels()
            })
        })
        .await
}

pub async fn switch_at_the_same_time(stage: &Stage) -> Result<()> {
    let names = ["Anna", "Ben", "Cleo", "Dan", "Eve", "Finn", "Gus", "Hana"];
    let clients = try_join_all(names.map(|name| stage.join(name))).await?;
    // First all go to the same server, then half of them cross the others
    let on = |round: i32, index: usize| match (round, index % 2) {
        (0, _) | (1 | 3, 0) | (2, 1) => Server::Two,
        _ => Server::One,
    };
    for round in 0..4 {
        let to = |index| on(round, index);
        let moving = clients.iter().enumerate().filter(|(index, _)| on(round - 1, *index) != to(*index));
        try_join_all(moving.map(|(index, client)| stage.switch(client, to(index))))
            .await
            .with_context(|| format!("in round {round}"))?;
        for (index, client) in clients.iter().enumerate() {
            for (other_index, other) in clients.iter().enumerate().filter(|(it, _)| *it != index) {
                let name = stage.name(other);
                let together = to(index) == to(other_index);
                client
                    .until(&format!("{name} is {}in their player list", if together { "" } else { "not " }), |state| {
                        state.players.values().any(|it| it.name == name) == together
                    })
                    .await?;
            }
        }
    }
    for client in clients {
        client.leave().await;
    }
    Ok(())
}

/// Another key than that of the network opens nothing, and the player reads why.
pub async fn need_the_right_key(stage: &Stage) -> Result<()> {
    let mut other = stage.with_another_key().await?;
    let options = Options { server: other.address, ..stage.options() };
    match Client::join(Player::new("Mallory"), &options).await {
        Ok(client) => anyhow::bail!("they can play, or read \"{}\"", reason(&client, PATIENCE).await?),
        Err(error) => {
            let error = format!("{error:#}");
            println!("        They read: {error}");
            ensure!(error.contains("the server said: "), "they do not read why: {error}");
        }
    }
    other.stop().await
}
