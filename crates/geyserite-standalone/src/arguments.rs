//! What is given on the command line.

use std::ffi::OsString;
use std::path::PathBuf;

use geyserite_core::config::variable_of_property;
use geyserite_core::network::{DEFAULT_BEDROCK_PROTOCOL, DEFAULT_BEDROCK_VERSION};
use geyserite_core::text::GeyserLocale;
use geyserite_core::util::build_data::GEYSER_GIT_PROPERTIES;

/// Options that exist besides the ones of Java, and what they set in the config.
const SHORTCUTS: [(&str, &str); 3] =
    [("--bedrock-port", "bedrock.port"), ("--remote-address", "java.address"), ("--remote-port", "java.port")];
/// System properties with which hosts set options of the config.
const PROPERTIES: [(&str, &str); 7] = [
    ("geyserUdpAddress", "bedrock.address"),
    ("geyserUdpPort", "bedrock.port"),
    ("geyserTransport", "bedrock.transport"),
    ("geyserWebrtcPort", "bedrock.webrtc-port"),
    ("geyserSignalingMode", "bedrock.signaling.mode"),
    ("geyserStunDiscovery", "bedrock.signaling.stun-discovery"),
    ("geyserBroadcastPort", "advanced.bedrock.broadcast-port"),
];

#[derive(Debug, PartialEq)]
pub struct Arguments {
    pub config: PathBuf,
    /// Whether somebody chose the config, and wants to know that it is used
    pub names_config: bool,
    /// Config options such as `bedrock.port`, with their values
    pub overrides: Vec<(String, String)>,
    /// Environment variables that system properties stand for, with their values
    pub variables: Vec<(&'static str, String)>,
    /// What only means something to a JVM
    pub ignored: Vec<String>,
    /// Whether the end of its input stops it, as that is the end of the program that started it
    pub stops_with_input: bool,
    /// Where tests want to read how the connection to the Java server went
    pub downstream_lifecycle_diagnostic: Option<PathBuf>,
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
        let mut parsed = Self {
            config: "config.yml".into(),
            names_config: false,
            overrides: Vec::new(),
            variables: Vec::new(),
            ignored: Vec::new(),
            stops_with_input: false,
            downstream_lifecycle_diagnostic: None,
        };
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
                "--versions" => return Err(Exit::Asked(versions())),
                "--stop-with-input" => parsed.stops_with_input = true,
                "--debug" | "-d" => parsed.overrides.push(("debug-mode".to_owned(), "true".to_owned())),
                "--config" | "-c" => {
                    parsed.config = value
                        .or_else(|| arguments.next())
                        .ok_or_else(|| Exit::Wrong(log("geyser.bootstrap.args.config_not_specified", "-c")))?
                        .into();
                    parsed.names_config = true;
                }
                "--downstream-lifecycle-diagnostic" => {
                    let file: PathBuf = value.or_else(|| arguments.next()).ok_or_else(|| unrecognised(name))?.into();
                    geyserite_core::validate_downstream_lifecycle_diagnostic_filename(&file)
                        .map_err(|error| Exit::Wrong(error.to_string()))?;
                    parsed.downstream_lifecycle_diagnostic = Some(file);
                }
                // Whoever starts Geyser as a native image passes these along with the others
                _ if name.starts_with("-X") => parsed.ignored.push(text.into_owned()),
                _ if name.starts_with("-D") => {
                    let value = value.unwrap_or_default().to_string_lossy().into_owned();
                    let property = &name[2..];
                    if let Some(variable) = variable_of_property(property) {
                        parsed.variables.push((variable, value));
                    } else if let Some((_, option)) = PROPERTIES.iter().find(|(known, _)| *known == property) {
                        // Java takes an empty one for none
                        if !value.is_empty() {
                            parsed.overrides.push(((*option).to_owned(), value));
                        }
                    } else {
                        // Without the value, which can be a password
                        parsed.ignored.push(name.to_owned());
                    }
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

impl Arguments {
    /// What is printed before the start.
    ///
    /// Ported from: `GeyserStandaloneBootstrap.main`
    pub fn greeting(&self) -> Option<String> {
        self.names_config.then(|| log("geyser.bootstrap.args.config_specified", &self.config.to_string_lossy()))
    }
}

fn log(key: &str, argument: &str) -> String {
    GeyserLocale::get_locale_string_log_args(key, &[argument])
}

fn unrecognised(argument: &str) -> Exit {
    Exit::Wrong(log("geyser.bootstrap.args.unrecognised", argument))
}

/// For programs that choose between this and other builds of Geyser. It is also a file of each release.
fn versions() -> String {
    // Without the name of the property, as whoever looks for it in the file of the program could find this one instead
    let commit = GEYSER_GIT_PROPERTIES.split(['=', '\n']).nth(1);
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "geyser": commit,
        "bedrockProtocol": DEFAULT_BEDROCK_PROTOCOL,
        "bedrockVersion": DEFAULT_BEDROCK_VERSION,
    })
    .to_string()
}

fn help() -> String {
    let text = GeyserLocale::get_locale_string_log;
    format!(
        "{}
  {}
    -c, --config [file]        {}
    -h, --help                 {}
    -V, --version              Show the version
    --versions                 Show as JSON which Geyser and which Bedrock this is made for
    -d, --debug                Log debug messages
    --stop-with-input          Stop when the input ends, so also when the program that started this one is gone
    --health                   Succeed if the Geyserite that already runs in this folder takes players
    --[option]=[value]         Override an option of the config, such as --bedrock.port=19133
    --bedrock-port [port]      The same as --bedrock.port=[port]
    --remote-address [address] The same as --java.address=[address]
    --remote-port [port]       The same as --java.port=[port]
    -D[property]=[value]       A system property of Geyser, such as -DgeyserSignalingPort=19140
Scripts for Geyser can keep their arguments, the ones for the JVM do nothing. {}
It is a port of this Geyser:
{}",
        log("geyser.bootstrap.args.usage", "geyserite [opts]"),
        text("geyser.bootstrap.args.options"),
        text("geyser.bootstrap.args.config"),
        text("geyser.bootstrap.args.help"),
        log("geyser.bootstrap.args.usage", "[java -jar] Geyser.jar [opts]"),
        GEYSER_GIT_PROPERTIES.trim_end(),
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
        assert_eq!(parse(&["-c", "a.yml"]).unwrap().greeting().unwrap(), "Using config file a.yml");
        assert_eq!(parse(&[]).unwrap().greeting(), None);
        assert_eq!(overrides(&["--motd.primary-motd=a=b"]), [("motd.primary-motd".to_owned(), "a=b".to_owned())]);
    }

    #[test]
    fn has_short_names_for_some_options() {
        let expected = [("bedrock.port", "19133"), ("java.address", "example.org"), ("debug-mode", "true")]
            .map(|(option, value)| (option.to_owned(), value.to_owned()));
        assert_eq!(overrides(&["--bedrock-port", "19133", "--remote-address=example.org", "-d"]), expected);
    }

    #[test]
    fn takes_what_a_native_image_takes() {
        let parsed = parse(&[
            "-Xmx512m",
            "-XX:MaxHeapFree=4m",
            "-Dio.netty.eventLoopThreads=2",
            "-Djavax.net.ssl.keyStorePassword=secret",
            "-DgeyserSignalingAddress=0.0.0.0",
            "-DgeyserStunServers",
            "-DgeyserTransport=BOTH",
            "-DgeyserWebrtcPort=",
            "--nogui",
        ])
        .unwrap();
        let ignored =
            ["-Xmx512m", "-XX:MaxHeapFree=4m", "-Dio.netty.eventLoopThreads", "-Djavax.net.ssl.keyStorePassword"];
        assert_eq!(parsed.ignored, ignored);
        let variables = [("GEYSER_SIGNALING_ADDRESS", "0.0.0.0"), ("GEYSER_STUN_SERVERS", "")];
        assert_eq!(parsed.variables, variables.map(|(name, value)| (name, value.to_owned())));
        assert_eq!(parsed.overrides, [("bedrock.transport".to_owned(), "BOTH".to_owned())]);
    }

    #[test]
    fn every_property_sets_an_option() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("config.yml");
        let values = ["127.0.0.9", "19150", "both", "19151", "hybrid", "false", "19152"];
        let arguments = PROPERTIES.iter().zip(values).map(|((property, _), value)| format!("-D{property}={value}"));
        let parsed = Arguments::parse(arguments.map(OsString::from)).unwrap();
        let config = geyserite_core::config::ConfigLoader::new(&file).arguments(parsed.overrides).load().unwrap();
        let (bedrock, signaling) = (&config.bedrock, &config.bedrock.signaling);
        assert_eq!((&*bedrock.address, bedrock.port, bedrock.webrtc_port), ("127.0.0.9", 19150, 19151));
        assert!(bedrock.transport.raknet() && !signaling.stun_discovery);
        assert_eq!(format!("{:?}", signaling.mode), "Hybrid");
        assert_eq!(config.advanced.bedrock.broadcast_port, 19152);
    }

    #[test]
    fn refuses_the_rest() {
        for wrong in [&["--config"][..], &["--bedrock-port"], &["--unknown"], &["start"], &["--=1"]] {
            assert!(matches!(parse(wrong), Err(Exit::Wrong(_))), "{wrong:?}");
        }
        assert!(matches!(parse(&["-h"]), Err(Exit::Asked(help)) if help.contains("--config")));
        // Scripts look for the usage of Geyser itself
        let native = parse(&["-Xmx512m", "--help"]);
        assert!(matches!(native, Err(Exit::Asked(help)) if help.contains("Usage: [java -jar] Geyser.jar [opts]")));
        assert!(!parse(&[]).unwrap().stops_with_input);
        assert!(parse(&["--stop-with-input"]).unwrap().stops_with_input);
        let typo = parse(&["-bedrock.signaling.nxs.token=secret"]);
        assert!(matches!(typo, Err(Exit::Wrong(reason)) if reason.contains("nxs.token") && !reason.contains("secret")));
    }

    #[test]
    fn tells_programs_what_it_is_made_for() {
        let Err(Exit::Asked(answer)) = parse(&["--versions"]) else { panic!("it starts") };
        let versions: serde_json::Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(versions["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(versions["geyser"].as_str().map(str::len), Some(40));
        let newest = geyserite_core::network::SUPPORTED_PROTOCOLS.last().unwrap();
        assert_eq!(versions["bedrockProtocol"], newest.protocol);
        assert_eq!(versions["bedrockVersion"], *newest.minecraft_versions.last().unwrap());
    }

    #[test]
    fn takes_only_a_name_for_the_diagnostic() {
        let parsed = parse(&["--downstream-lifecycle-diagnostic", "lifecycle.jsonl"]).unwrap();
        assert_eq!(parsed.downstream_lifecycle_diagnostic, Some("lifecycle.jsonl".into()));
        let outside = parse(&["--downstream-lifecycle-diagnostic", "../lifecycle.jsonl"]);
        assert!(matches!(outside, Err(Exit::Wrong(_))));
    }
}
