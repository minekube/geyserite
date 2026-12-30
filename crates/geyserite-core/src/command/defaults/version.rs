//! Ported from: org/geysermc/geyser/command/defaults/VersionCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/VersionCommand.java

use std::sync::Arc;

use geyserite_api::TriState;
use serde::Deserialize;

use crate::command::{GeyserCommand, GeyserCommandSource};
use crate::constants::{GEYSERITE_DOWNLOAD_LOCATION, GEYSERITE_LATEST_VERSIONS_URL, NAME};
use crate::network::protocol::{java_versions, SUPPORTED_PROTOCOLS};
use crate::text::{GeyserLocale, RED};
use crate::util::{build_data, WebError, WebResult, WebUtils};

/// What we need of the `versions.json` in a release.
#[derive(Deserialize)]
struct Latest {
    version: String,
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
            tokio::spawn(check(source, build_data::VERSION, GEYSERITE_LATEST_VERSIONS_URL));
        },
    )
}

/// Tells the console after the start if there is a newer release, and nothing otherwise.
///
/// No Java counterpart: Geyser only does that in the command.
pub fn tell_about_newer_version() {
    if build_data::is_production() {
        tokio::spawn(async {
            if let Some(message) = message_at_start(build_data::VERSION, GEYSERITE_LATEST_VERSIONS_URL).await {
                tracing::info!("{message}");
            }
        });
    }
}

async fn message_at_start(own: &str, url: &str) -> Option<String> {
    match newer_version(own, url).await {
        Ok(version) => version.map(|version| message(&version)),
        Err(error) => {
            tracing::debug!("The latest version of {NAME} is unknown: {error}");
            None
        }
    }
}

/// Only in English, as the text of Geyser wants to know how many builds are in between
fn message(version: &str) -> String {
    format!("{NAME} {version} is available. Download it here: {GEYSERITE_DOWNLOAD_LOCATION}")
}

/// Unlike Java, this compares versions and not the numbers of builds: ours have nothing to do with those of Geyser.
async fn check(source: Arc<dyn GeyserCommandSource>, own: &str, url: &str) {
    match newer_version(own, url).await {
        Ok(None) => source.send_locale_string("geyser.commands.version.no_updates", &[]),
        Ok(Some(version)) => source.send_message(&message(&version)),
        Err(error) => {
            let failed = "geyser.commands.version.failed";
            tracing::error!("{}: {error}", GeyserLocale::get_locale_string_log(failed));
            let message = GeyserLocale::get_player_locale_string(failed, &source.locale(), &[]);
            source.send_message(&format!("{RED}{message}"));
        }
    }
}

/// The version of the latest release, if it is newer than our own.
async fn newer_version(own: &str, url: &str) -> WebResult<Option<String>> {
    let Latest { version } = WebUtils::get_json(url).await?;
    let parse = |text: &str| numbers(text).ok_or_else(|| WebError::Parse(format!("{text:?} is no version")));
    Ok((parse(&version)? > parse(own)?).then_some(version))
}

/// As numbers, 0.10.0 comes after 0.9.0.
fn numbers(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|number| number.parse().ok()).collect()
}

fn range(versions: &[&str]) -> String {
    match versions {
        [first, .., last] => format!("{first} - {last}"),
        _ => versions.concat(),
    }
}

#[cfg(test)]
mod tests {
    use geyserite_api::{CommandSource, GeyserConnection};
    use parking_lot::Mutex;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use uuid::Uuid;

    use super::*;

    #[derive(Default)]
    struct Console(Mutex<Vec<String>>);

    impl CommandSource for Console {
        fn name(&self) -> String {
            "CONSOLE".to_owned()
        }

        fn send_message(&self, message: &str) {
            self.0.lock().push(message.to_owned());
        }

        fn is_console(&self) -> bool {
            true
        }

        fn player_uuid(&self) -> Option<Uuid> {
            None
        }

        fn connection(&self) -> Option<Arc<dyn GeyserConnection>> {
            None
        }

        fn locale(&self) -> String {
            "en_US".to_owned()
        }

        fn has_permission(&self, _: &str) -> bool {
            true
        }
    }

    impl GeyserCommandSource for Console {}

    /// Runs this with the address of a server that has this answer
    async fn with_server<T>(status: &str, body: &str, run: impl AsyncFnOnce(String) -> T) -> T {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/versions.json", listener.local_addr().unwrap());
        let server = async {
            let (mut connection, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(connection.read_u8().await.unwrap());
            }
            let length = body.len();
            let response = format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}");
            connection.write_all(response.as_bytes()).await.unwrap();
        };
        tokio::join!(server, run(url)).1
    }

    /// What the console reads if this is the answer of the server
    async fn answer(own: &str, status: &str, body: &str) -> String {
        GeyserLocale::load("en_US").unwrap();
        let console = Arc::new(Console::default());
        with_server(status, body, async |url| check(console.clone(), own, &url).await).await;
        let messages = console.0.lock();
        assert_eq!(messages.len(), 1, "{messages:?}");
        messages[0].clone()
    }

    #[tokio::test]
    async fn compares_with_the_latest_release() {
        for (own, latest, behind) in [
            ("0.9.0", "0.10.0", true),
            ("0.3.0", "0.3.1", true),
            ("0.9.9", "1.0.0", true),
            ("0.3.0", "0.3.0", false),
            ("0.10.0", "0.9.0", false),
            ("1.0.0", "0.10.12", false),
        ] {
            let versions = format!(r#"{{"bedrockProtocol":2259,"bedrockVersion":"26.71","version":"{latest}"}}"#);
            let expected = if behind {
                format!(
                    "Geyserite {latest} is available. Download it here: \
                     https://github.com/minekube/geyserite/releases/latest"
                )
            } else {
                "No updates available.".to_owned()
            };
            assert_eq!(answer(own, "200 OK", &versions).await, expected, "{own} and {latest}");
        }
    }

    #[tokio::test]
    async fn the_start_only_tells_about_a_newer_version() {
        let told =
            async |own, status, body| with_server(status, body, async |url| message_at_start(own, &url).await).await;
        let newer = "Geyserite 0.10.0 is available. Download it here: \
                     https://github.com/minekube/geyserite/releases/latest";
        assert_eq!(told("0.9.0", "200 OK", r#"{"version":"0.10.0"}"#).await.as_deref(), Some(newer));
        assert_eq!(told("0.10.0", "200 OK", r#"{"version":"0.10.0"}"#).await, None);
        assert_eq!(told("0.9.0", "404 Not Found", "").await, None);
    }

    #[tokio::test]
    async fn says_that_the_check_failed() {
        let failed = format!("{RED}Failed to check for updates");
        assert_eq!(answer("0.3.0", "404 Not Found", "").await, failed);
        assert_eq!(answer("0.3.0", "200 OK", r#"{"version":"latest"}"#).await, failed);
        assert_eq!(answer("0.4.0-rc.1", "200 OK", r#"{"version":"0.3.0"}"#).await, failed);

        // Taken but not listening, so nobody answers
        let taken = tokio::net::TcpSocket::new_v4().unwrap();
        taken.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let console = Arc::new(Console::default());
        check(console.clone(), "0.3.0", &format!("http://{}/", taken.local_addr().unwrap())).await;
        assert_eq!(*console.0.lock(), [failed]);
    }
}
