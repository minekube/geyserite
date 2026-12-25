//! `geyser profile`, only for the console

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use geyserite_core::command::source::ConsoleCommandSource;
use geyserite_core::command::{CommandSource, GeyserCommand, GeyserCommandSource};

use super::{cpu, heap, save, statistics};

const DEFAULT_SECONDS: u64 = 30;
pub(super) const MAXIMUM_SECONDS: u64 = 600;
const USAGE: &str = "Usage: geyser profile <stats | heap | cpu [seconds]>";

/// Is not one of the built-in commands, so that players can't run it
pub struct ProfileCommand {
    folder: Arc<PathBuf>,
}

impl ProfileCommand {
    /// The results go to this folder
    pub fn new(folder: PathBuf) -> Self {
        Self { folder: Arc::new(folder) }
    }

    /// Runs on a thread of its own, so that the console can be used in the meantime
    fn run(&self, work: impl FnOnce(PathBuf) -> anyhow::Result<Vec<PathBuf>> + Send + 'static) {
        let folder = self.folder.as_ref().clone();
        std::thread::spawn(move || match work(folder) {
            Ok(files) => {
                for file in files {
                    ConsoleCommandSource.send_message(&format!("Saved {}", file.display()));
                }
            }
            Err(error) => ConsoleCommandSource.send_message(&format!("The profile failed: {error}")),
        });
    }
}

impl GeyserCommand for ProfileCommand {
    fn name(&self) -> &str {
        "profile"
    }

    fn description(&self) -> &str {
        "Shows where the processor time and the memory go"
    }

    fn permission(&self) -> &str {
        "geyser.command.profile"
    }

    fn execute(&self, source: &dyn GeyserCommandSource, args: &[&str]) {
        match args {
            ["stats"] => statistics().lines().for_each(|line| source.send_message(line)),
            ["heap"] => self.run(|folder| {
                Ok(vec![save(&folder, "heap", "svg", &heap::flamegraph(&folder)?)?])
            }),
            ["cpu", rest @ ..] => {
                let seconds = match rest {
                    [] => Some(DEFAULT_SECONDS),
                    [seconds] => seconds.parse().ok().filter(|it| (1..=MAXIMUM_SECONDS).contains(it)),
                    _ => None,
                };
                let Some(seconds) = seconds else {
                    source.send_message(&format!("The seconds are a number up to {MAXIMUM_SECONDS}"));
                    return;
                };
                source.send_message(&format!("Recording for {seconds} seconds"));
                self.run(move |folder| {
                    let profile = cpu::record(Duration::from_secs(seconds))?;
                    Ok(vec![
                        save(&folder, "cpu", "svg", &profile.flamegraph)?,
                        save(&folder, "cpu", "pb", &profile.pprof)?,
                    ])
                });
            }
            _ => source.send_message(USAGE),
        }
    }
}
