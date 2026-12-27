//! Servers that send players away or are not there

use std::time::Duration;

use anyhow::{bail, ensure, Result};
use geyserite_test_harness::client::{Client, Player};

use crate::stage::{reason, Server, Stage};
use crate::switch::reads;

const PATIENCE: Duration = Duration::from_secs(40);

pub async fn nobody_there(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    let since = steve.now();
    steve.run("/server nowhere").await?;
    reads(&steve, since, "nowhere").await?;
    stage.arrives(&steve, Server::One).await?;
    stage.switch(&steve, Server::Two).await?;
    steve.leave().await;
    Ok(())
}

pub async fn kicked_to_the_other_server(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    let name = stage.name(&steve);
    for (on, why) in [(Server::One, "Too loud"), (Server::Two, "Too silent"), (Server::One, "Too fast")] {
        let since = steve.now();
        stage.command(on, &format!("kick {name} {why}")).await?;
        stage.arrives(&steve, on.other()).await?;
        reads(&steve, since, why).await?;
    }
    steve.leave().await;
    Ok(())
}

pub async fn kicked_from_the_last_server(stage: &Stage) -> Result<()> {
    stage.network.kill("two").await?;
    let result = async {
        let steve = stage.join("Steve").await?;
        stage.command(Server::One, &format!("kick {} Last warning", stage.name(&steve))).await?;
        let reason = reason(&steve, PATIENCE).await?;
        println!("        They read: {reason}");
        // Velocity and Gate say that the other server is not there instead
        let is_why = ["Last warning", "Unable to connect you to two", "Unable to connect to \"two\""]
            .iter()
            .any(|it| reason.contains(it));
        ensure!(is_why, "they do not read why they had to go: {reason}");
        Ok(())
    }
    .await;
    stage.network.start_again("two").await?;
    result
}

pub async fn server_goes_down(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    let result = async {
        // It says goodbye
        stage.network.stop("one").await?;
        until_on_two(stage, &steve).await?;
        // This one does not, and there is nobody else
        stage.network.kill("two").await?;
        let why = reason(&steve, PATIENCE).await?;
        println!("        They read: {why}");
        ensure!(why.contains("the server said: "), "they do not read that the server is gone: {why}");
        cannot_join(stage).await
    }
    .await;
    tokio::try_join!(stage.network.start_again("one"), stage.network.start_again("two"))?;
    result?;
    let steve = stage.join("Steve").await?;
    stage.switch(&steve, Server::Two).await?;
    steve.leave().await;
    Ok(())
}

async fn until_on_two(stage: &Stage, client: &Client) -> Result<()> {
    client
        .until_within(PATIENCE, "they stand on the ground of two", |state| {
            !state.changes_dimension && crate::stage::below(state) == Some(Server::Two.ground())
        })
        .await?;
    stage.says(Server::Two, "list", &stage.name(client)).await
}

/// Whoever joins now reads why that does not work.
async fn cannot_join(stage: &Stage) -> Result<()> {
    match Client::join(Player::new("Late"), &stage.options()).await {
        Ok(_) => bail!("Late can play on a server that is not there"),
        Err(error) => {
            let error = format!("{error:#}");
            println!("        They read: {error}");
            ensure!(error.contains("the server said: "), "Late does not read why they can not join: {error}");
            Ok(())
        }
    }
}

pub async fn proxy_goes_down(stage: &Stage) -> Result<()> {
    let service = stage.front.service();
    for says_goodbye in [true, false] {
        let steve = stage.join("Steve").await?;
        stage.switch(&steve, Server::Two).await?;
        let result = async {
            if says_goodbye {
                stage.network.stop(service).await?;
            } else {
                stage.network.kill(service).await?;
            }
            let why = reason(&steve, PATIENCE).await?;
            println!("        They read: {why}");
            ensure!(why.contains("the server said: "), "they do not read that the proxy is gone: {why}");
            cannot_join(stage).await
        }
        .await;
        stage.network.start_again(service).await?;
        result?;
    }
    let steve = stage.join("Steve").await?;
    steve.leave().await;
    Ok(())
}

/// Without an extension that knows the Bedrock address of the other server, Geyser has to end the session.
pub async fn transfer(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    stage.switch(&steve, Server::Two).await?;
    stage.command(Server::Two, &format!("transfer other.example 25565 {}", stage.name(&steve))).await?;
    let why = reason(&steve, PATIENCE).await?;
    ensure!(why.contains("Transferred to another server"), "they are not told about the transfer, but: {why}");
    let steve = stage.join("Steve").await?;
    steve.leave().await;
    Ok(())
}
