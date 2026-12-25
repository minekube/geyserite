use std::sync::Mutex;
use std::time::Duration;

use anyhow::{bail, ensure, Result};
use geyserite_test_harness::client::{Client, LostClient, Options, Player, Transport, Watch, PATIENCE};
use geyserite_test_harness::{Geyserite, Paper};
use tokio::time::{sleep, Instant};

use crate::Scenario;

/// The server, the proxy and everybody who joined in a scenario
pub struct Live {
    pub paper: Paper,
    pub proxy: Geyserite,
    joined: Mutex<Vec<Watch>>,
}

impl Live {
    pub async fn new(paper: Paper, proxy: Geyserite) -> Result<Self> {
        let live = Self { paper, proxy, joined: Mutex::default() };
        // Only what a scenario does may change the world
        for command in [
            "gamerule minecraft:spawn_mobs false",
            "gamerule minecraft:advance_time false",
            "gamerule minecraft:advance_weather false",
            "gamerule minecraft:random_tick_speed 0",
            "time set noon",
        ] {
            live.command(command).await?;
        }
        Ok(live)
    }

    /// Runs a scenario and returns everything that is wrong afterwards.
    pub async fn check(&mut self, scenario: Scenario) -> Vec<String> {
        const LONGEST: Duration = Duration::from_secs(90);
        let log_start = self.proxy.log_length();
        let mut problems = Vec::new();
        match tokio::time::timeout(LONGEST, scenario(self)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => problems.push(format!("{error:#}")),
            Err(_) => problems.push(format!("not done after {LONGEST:?}")),
        }
        // A scenario that fails leaves its clients behind
        let failed = !problems.is_empty();
        let joined = std::mem::take(self.joined.get_mut().unwrap());
        for watch in joined.iter().filter(|_| failed) {
            watch.close().await;
        }
        if let Err(error) = self.nobody_is_online().await {
            problems.push(format!("{error:#}"));
        }
        for watch in joined {
            problems.extend(watch.problems().into_iter().map(|problem| format!("{}: {problem}", watch.name())));
        }
        let log = self.proxy.log_since(log_start);
        problems.extend(log.into_iter().filter(|line| is_error(line)).map(|line| format!("proxy: {line}")));
        if !matches!(self.proxy.is_running(), Ok(true)) {
            problems.push("the proxy does not run anymore".to_owned());
        }
        problems
    }

    pub async fn stop(mut self) -> Result<()> {
        self.proxy.stop().await
    }

    pub fn options(&self) -> Options {
        Options {
            server: self.proxy.address,
            transport: Transport::RakNet,
            keeps_history: true,
            downloads_packs: false,
        }
    }

    pub async fn join(&self, name: &str) -> Result<Client> {
        self.join_with(name, &self.options()).await
    }

    pub async fn join_with(&self, name: &str, options: &Options) -> Result<Client> {
        let client = Client::join(Player::new(name), options).await?;
        self.joined.lock().unwrap().push(client.watch());
        Ok(client)
    }

    pub async fn join_to_vanish(&self, name: &str) -> Result<LostClient> {
        let client = LostClient::join(Player::new(name), &self.options()).await?;
        self.joined.lock().unwrap().push(client.watch());
        Ok(client)
    }

    /// Runs a command on the server that has to work.
    pub async fn command(&self, command: &str) -> Result<String> {
        let answer = self.paper.run(command).await?;
        for failure in ["Unknown or incomplete", "Incorrect argument", "<--[HERE]", "No entity was found", "No player was found"] {
            ensure!(!answer.contains(failure), "the server does not run \"{command}\": {answer}");
        }
        Ok(answer)
    }

    /// Asks the server until its answer contains something.
    pub async fn server_says(&self, command: &str, expected: &str) -> Result<()> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let answer = self.paper.run(command).await?;
            if answer.contains(expected) {
                return Ok(());
            }
            if Instant::now() > deadline {
                bail!("the server answers \"{answer}\" to \"{command}\" and not \"{expected}\"");
            }
            sleep(Duration::from_millis(100)).await;
        }
    }

    pub async fn nobody_is_online(&self) -> Result<()> {
        self.server_says("list", "There are 0 of").await
    }
}

fn is_error(line: &str) -> bool {
    line.contains(" ERROR ") || line.contains("panicked at")
}
