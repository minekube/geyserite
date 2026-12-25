//! What is given on the command line.

use std::ffi::OsString;
use std::path::PathBuf;

use geyserite_core::text::GeyserLocale;

/// Options that exist besides the ones of Java, and what they set in the config.
const SHORTCUTS: [(&str, &str); 3] =
    [("--bedrock-port", "bedrock.port"), ("--remote-address", "java.address"), ("--remote-port", "java.port")];

#[derive(Debug, PartialEq)]
pub struct Arguments {
    pub config: PathBuf,
    /// Config options such as `bedrock.port`, with their values
    pub overrides: Vec<(String, String)>,
    /// Where tests want to read how the connection to the Java server went
    pub downstream_lifecycle_diagnostic: Option<PathBuf>,
    /// Only asks the one that runs already whether it takes players
    pub health: bool,
}

/// Why the program ends before it starts.
#[derive(Debug, PartialEq)]
pub enum Exit {
    Asked(String),
    Wrong(String),
}

impl Arguments {
    /// Ported from: `GeyserStandaloneBootstrap.main`
    pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Self, Exit> {
        let mut parsed =
            Self { config: "config.yml".into(), overrides: Vec::new(), downstream_lifecycle_diagnostic: None, health: false };
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            let text = argument.to_string_lossy();
            let (name, value) = match text.split_once('=') {
                Some((name, value)) => (name, Some(OsString::from(value))),
                None => (&*text, None),
            };
            match name {
                // For scripts that start Geyser. There is no GUI.
                "--gui" | "gui" | "--nogui" | "nogui" => {}
                "--help" | "-h" => return Err(Exit::Asked(help())),
                "--version" | "-V" => return Err(Exit::Asked(format!("geyserite {}", env!("CARGO_PKG_VERSION")))),
                "--health" => parsed.health = true,
                "--debug" | "-d" => parsed.overrides.push(("debug-mode".to_owned(), "true".to_owned())),
                "--config" | "-c" => {
                    parsed.config = value
                        .or_else(|| arguments.next())
                        .ok_or_else(|| Exit::Wrong(log("geyser.bootstrap.args.config_not_specified", "-c")))?
                        .into();
                }
                "--downstream-lifecycle-diagnostic" => {
                    let file: PathBuf = value.or_else(|| arguments.next()).ok_or_else(|| unrecognised(name))?.into();
                    geyserite_core::validate_downstream_lifecycle_diagnostic_filename(&file)
                        .map_err(|error| Exit::Wrong(error.to_string()))?;
                    parsed.downstream_lifecycle_diagnostic = Some(file);
                }
                _ => {
                    let shortcut = SHORTCUTS.iter().find(|(shortcut, _)| *shortcut == name);
                    let value = value.or_else(|| shortcut.and_then(|_| arguments.next()));
                    let option = shortcut.map(|(_, option)| *option).or_else(|| name.strip_prefix("--"));
                    match option.filter(|option| !option.is_empty()).zip(value) {
                        Some((option, value)) => {
                            parsed.overrides.push((option.to_owned(), value.to_string_lossy().into_owned()));
                        }
                        // Without the value, which can be a password
                        None => return Err(unrecognised(name)),
                    }
                }
            }
        }
        Ok(parsed)
    }
}

fn log(key: &str, argument: &str) -> String {
    GeyserLocale::get_locale_string_log_args(key, &[argument])
}

fn unrecognised(argument: &str) -> Exit {
    Exit::Wrong(log("geyser.bootstrap.args.unrecognised", argument))
}

fn help() -> String {
    let text = GeyserLocale::get_locale_string_log;
    format!(
        "{}
  {}
    -c, --config [file]        {}
    -h, --help                 {}
    -V, --version              Show the version
    -d, --debug                Log debug messages
    --health                   Succeed if the Geyserite that already runs with this config takes players
    --[option]=[value]         Override an option of the config, such as --bedrock.port=19133
    --bedrock-port [port]      The same as --bedrock.port=[port]
    --remote-address [address] The same as --java.address=[address]
    --remote-port [port]       The same as --java.port=[port]",
        log("geyser.bootstrap.args.usage", "geyserite [opts]"),
        text("geyser.bootstrap.args.options"),
        text("geyser.bootstrap.args.config"),
        text("geyser.bootstrap.args.help"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<Arguments, Exit> {
        Arguments::parse(arguments.iter().map(OsString::from))
    }

    fn overrides(arguments: &[&str]) -> Vec<(String, String)> {
        parse(arguments).unwrap().overrides
    }

    #[test]
    fn takes_what_java_takes() {
        assert_eq!(parse(&[]).unwrap().config, PathBuf::from("config.yml"));
        assert_eq!(parse(&["--nogui", "-c", "a.yml"]).unwrap().config, PathBuf::from("a.yml"));
        assert_eq!(parse(&["gui", "--config=b.yml"]).unwrap().config, PathBuf::from("b.yml"));
        assert_eq!(overrides(&["--motd.primary-motd=a=b"]), [("motd.primary-motd".to_owned(), "a=b".to_owned())]);
    }

    #[test]
    fn has_short_names_for_some_options() {
        let expected = [("bedrock.port", "19133"), ("java.address", "example.org"), ("debug-mode", "true")]
            .map(|(option, value)| (option.to_owned(), value.to_owned()));
        assert_eq!(overrides(&["--bedrock-port", "19133", "--remote-address=example.org", "-d"]), expected);
    }

    #[test]
    fn asks_for_the_health_of_a_config() {
        assert!(!parse(&[]).unwrap().health);
        let parsed = parse(&["--health", "--config=b.yml"]).unwrap();
        assert!(parsed.health && parsed.config == PathBuf::from("b.yml"));
    }

    #[test]
    fn refuses_the_rest() {
        for wrong in [&["--config"][..], &["--bedrock-port"], &["--unknown"], &["start"], &["--=1"]] {
            assert!(matches!(parse(wrong), Err(Exit::Wrong(_))), "{wrong:?}");
        }
        assert!(matches!(parse(&["-h"]), Err(Exit::Asked(help)) if help.contains("--config")));
        let typo = parse(&["-bedrock.signaling.nxs.token=secret"]);
        assert!(matches!(typo, Err(Exit::Wrong(reason)) if reason.contains("nxs.token") && !reason.contains("secret")));
    }

    #[test]
    fn takes_only_a_name_for_the_diagnostic() {
        let parsed = parse(&["--downstream-lifecycle-diagnostic", "lifecycle.jsonl"]).unwrap();
        assert_eq!(parsed.downstream_lifecycle_diagnostic, Some("lifecycle.jsonl".into()));
        let outside = parse(&["--downstream-lifecycle-diagnostic", "../lifecycle.jsonl"]);
        assert!(matches!(outside, Err(Exit::Wrong(_))));
    }
}
