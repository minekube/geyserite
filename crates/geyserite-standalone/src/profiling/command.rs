//! `geyser profile`, only for the console
//!
//! No Java counterpart: the JVM has tools of its own for this, like Flight Recorder.

use std::path::{Path, PathBuf};
use std::time::Duration;

use geyserite_api::TriState;
use geyserite_core::command::{console, Argument, ArgumentKind, Arguments, CommandContext, GeyserCommand};

use super::{cpu, heap, save, statistics};

const DEFAULT_SECONDS: u64 = 30;
pub(super) const MAXIMUM_SECONDS: u64 = 600;

const SUBCOMMANDS: &[(&str, Option<Argument>)] = &[
    ("stats", None),
    ("heap", None),
    ("cpu", Some(Argument { name: "seconds", required: false, kind: ArgumentKind::Word })),
];

/// The results go to the folder
pub fn command(folder: PathBuf) -> GeyserCommand {
    GeyserCommand::new(
        "profile",
        "Shows where the processor time and the memory go",
        "geyser.command.profile",
        Some(TriState::NotSet),
        move |context| execute(context, &folder),
    )
    .arguments(Arguments::Subcommands(SUBCOMMANDS))
}

fn execute(context: &CommandContext, folder: &Path) {
    let source = context.source;
    if !source.is_console() {
        source.send_message("This operation requires the server console.");
        return;
    }
    match context.subcommand {
        Some("stats") => statistics().lines().for_each(|line| source.send_message(line)),
        Some("heap") => run(folder, |folder| Ok(vec![save(folder, "heap", "svg", &heap::flamegraph(folder)?)?])),
        Some("cpu") => {
            let seconds = if context.argument.is_empty() { Ok(DEFAULT_SECONDS) } else { context.argument.parse() };
            let Some(seconds) = seconds.ok().filter(|seconds| (1..=MAXIMUM_SECONDS).contains(seconds)) else {
                source.send_message(&format!("The seconds are a number up to {MAXIMUM_SECONDS}"));
                return;
            };
            source.send_message(&format!("Recording for {seconds} seconds"));
            run(folder, move |folder| {
                let profile = cpu::record(Duration::from_secs(seconds))?;
                Ok(vec![save(folder, "cpu", "svg", &profile.flamegraph)?, save(folder, "cpu", "pb", &profile.pprof)?])
            });
        }
        _ => source.send_message("Usage: geyser profile <stats | heap | cpu [seconds]>"),
    }
}

/// Works on a thread of its own, so that the console can be used in the meantime
fn run(folder: &Path, work: impl FnOnce(&Path) -> anyhow::Result<Vec<PathBuf>> + Send + 'static) {
    let folder = folder.to_owned();
    std::thread::spawn(move || match work(&folder) {
        Ok(files) => {
            for file in files {
                console().send_message(&format!("Saved {}", file.display()));
            }
        }
        Err(error) => console().send_message(&format!("The profile failed: {error}")),
    });
}
