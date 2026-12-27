//! Collects what helps to find a problem.
//!
//! Ported from: org/geysermc/geyser/command/defaults/DumpCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/DumpCommand.java

use std::sync::Arc;

use geyserite_api::TriState;
use serde_json::Value;
use tokio::runtime::Handle;
use tokio::task::block_in_place;

use crate::command::{Argument, ArgumentKind, Arguments, GeyserCommand, GeyserCommandSource};
use crate::dump;
use crate::geyser::Geyser;
use crate::text::{GeyserLocale, DARK_AQUA, RED};
use crate::util::WebUtils;

const DUMP_URL: &str = "https://dump.geysermc.org/";

#[derive(Debug, Default, PartialEq, Eq)]
struct Options {
    /// Also addresses. Never passwords or tokens.
    full: bool,
    /// Writes a file instead of uploading.
    offline: bool,
    /// Uploads the log too.
    logs: bool,
}

pub fn command() -> GeyserCommand {
    GeyserCommand::new("dump", "geyser.commands.dump.desc", "geyser.command.dump", Some(TriState::NotSet), |context| {
        let source = context.source.clone();
        let (options, unknown) = options(context.argument);
        for option in unknown {
            source.send_message(&format!("Invalid geyser dump option {option}! Fallback to no arguments."));
        }
        if source.is_console() {
            // The next command could be the one that stops Geyser
            block_in_place(|| Handle::current().block_on(create(source, options)));
        } else {
            tokio::spawn(create(source, options));
        }
    })
    .arguments(Arguments::One(Argument {
        name: "args",
        required: false,
        kind: ArgumentKind::Words(&["full", "offline", "logs"]),
    }))
}

fn options(typed: &str) -> (Options, Vec<&str>) {
    let mut options = Options::default();
    let mut unknown = Vec::new();
    for word in typed.split_whitespace() {
        match word {
            "full" => options.full = true,
            "offline" => options.offline = true,
            "logs" => options.logs = true,
            _ => unknown.push(word),
        }
    }
    (options, unknown)
}

async fn create(source: Arc<dyn GeyserCommandSource>, options: Options) {
    let geyser = Geyser::instance();
    source.send_locale_string("geyser.commands.dump.collecting", &[]);
    let dump = dump::collect(geyser, options.full, options.logs).await;
    let dump = serde_json::to_string_pretty(&dump).expect("a dump has nothing but text and numbers");

    let place = if options.offline {
        source.send_locale_string("geyser.commands.dump.writing", &[]);
        if let Err(error) = std::fs::write(geyser.config_folder().join("dump.json"), dump) {
            fail(&*source, "geyser.commands.dump.write_error", &error.to_string());
            return;
        }
        "dump.json".to_owned()
    } else {
        source.send_locale_string("geyser.commands.dump.uploading", &[]);
        let answer = match WebUtils::post(&format!("{DUMP_URL}documents"), dump).await {
            Ok(answer) => answer,
            Err(error) => {
                fail(&*source, "geyser.commands.dump.upload_error", &error.to_string());
                return;
            }
        };
        let Ok(json) = serde_json::from_str::<Value>(&answer) else {
            fail(
                &*source,
                "geyser.commands.dump.upload_error",
                &format!("Failed to parse dump response! got: {answer}"),
            );
            return;
        };
        let Some(key) = json["key"].as_str() else {
            let problem = GeyserLocale::get_player_locale_string(
                "geyser.commands.dump.upload_error_short",
                &source.locale(),
                &[],
            );
            source.send_message(&format!("{RED}{problem}: {}", json["message"].as_str().unwrap_or(&answer)));
            return;
        };
        format!("{DUMP_URL}{key}")
    };

    let message = GeyserLocale::get_player_locale_string("geyser.commands.dump.message", &source.locale(), &[]);
    source.send_message(&format!("{message} {DARK_AQUA}{place}"));
    if !source.is_console() {
        let created =
            GeyserLocale::get_locale_string_log_args("geyser.commands.dump.created", &[&source.name(), &place]);
        tracing::info!("{created}");
    }
}

/// Tells the source that it failed, and the log why.
fn fail(source: &dyn GeyserCommandSource, key: &str, error: &str) {
    let message = GeyserLocale::get_player_locale_string(key, &source.locale(), &[]);
    source.send_message(&format!("{RED}{message}"));
    tracing::error!("{}: {error}", GeyserLocale::get_locale_string_log(&format!("{key}_short")));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_options() {
        assert_eq!(options(""), (Options::default(), vec![]));
        let all = Options { full: true, offline: true, logs: true };
        assert_eq!(options("logs  offline full FULL"), (all, vec!["FULL"]));
    }
}
