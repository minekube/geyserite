//! Ported from: org/geysermc/geyser/command/defaults/VersionCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/VersionCommand.java

use geyserite_api::TriState;
use serde::Deserialize;

use crate::command::GeyserCommand;
use crate::constants::NAME;
use crate::network::protocol::{java_versions, SUPPORTED_PROTOCOLS};
use crate::text::{GeyserLocale, RED};
use crate::util::{build_data, WebUtils};

/// The builds of the Java Geyser, which have numbers of their own. Nobody notices yet, as our builds have none.
/// Whoever gives them numbers has to publish the latest one, and to ask there instead.
const LATEST_BUILD: &str = "https://download.geysermc.org/v2/projects/geyser/versions/latest/builds/latest";

#[derive(Deserialize)]
struct Build {
    build: i64,
}

pub fn command() -> GeyserCommand {
    GeyserCommand::new(
        "version",
        "geyser.commands.version.desc",
        "geyser.command.version",
        Some(TriState::NotSet),
        |context| {
            let source = context.source.clone();
            let bedrock: Vec<&str> =
                SUPPORTED_PROTOCOLS.iter().flat_map(|protocol| protocol.minecraft_versions).copied().collect();
            source.send_locale_string(
                "geyser.commands.version.version",
                &[NAME, build_data::VERSION, &range(&java_versions()), &range(&bedrock)],
            );

            // Only builds that were published can be behind, and players can't do anything about it
            if !build_data::is_production() || !source.is_console() {
                return;
            }
            source.send_locale_string("geyser.commands.version.checking", &[]);
            tokio::spawn(async move {
                match WebUtils::get_json::<Build>(LATEST_BUILD).await {
                    Ok(latest) => {
                        let behind = latest.build - i64::from(build_data::build_number());
                        if behind == 0 {
                            source.send_locale_string("geyser.commands.version.no_updates", &[]);
                        } else {
                            source.send_locale_string(
                                "geyser.commands.version.outdated",
                                &[&behind.to_string(), "https://geysermc.org/download"],
                            );
                        }
                    }
                    Err(error) => {
                        let failed = "geyser.commands.version.failed";
                        tracing::error!("{}: {error}", GeyserLocale::get_locale_string_log(failed));
                        let message = GeyserLocale::get_player_locale_string(failed, &source.locale(), &[]);
                        source.send_message(&format!("{RED}{message}"));
                    }
                }
            });
        },
    )
}

fn range(versions: &[&str]) -> String {
    match versions {
        [first, .., last] => format!("{first} - {last}"),
        _ => versions.concat(),
    }
}
