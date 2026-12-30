//! Ported from: org/geysermc/geyser/configuration/ConfigLoaderTest.java
//! Ported from: org/geysermc/geyser/configuration/ConfigMigrationsTest.java
//! Ported from: org/geysermc/geyser/configuration/EnvironmentOverridesTest.java

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use geyserite_api::{AuthType, SignalingMode, Transport};
use tempfile::TempDir;

use super::document::Document;
use super::*;

const PROXIES: [&str; 3] = ["advanced", "bedrock", "haproxy-protocol-whitelisted-ips"];

struct Files(TempDir);

impl Files {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    /// A file of the tests of Java, in the folder of this test.
    fn copy(&self, name: &str) -> PathBuf {
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/config/testdata").join(name);
        self.write(source.file_name().unwrap().to_str().unwrap(), &fs::read_to_string(&source).unwrap())
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let file = self.0.path().join(name);
        fs::write(&file, text).unwrap();
        file
    }

    fn new_file(&self) -> PathBuf {
        self.0.path().join("new/config.yml")
    }
}

fn load(file: PathBuf) -> GeyserConfig {
    ConfigLoader::new(file).load().unwrap()
}

/// The config of a file with these contents, and what it looks like after loading.
fn migrate(yaml: &str) -> (GeyserConfig, Document) {
    let files = Files::new();
    let file = files.write("config.yml", yaml);
    let config = load(file.clone());
    (config, Document::parse(&fs::read_to_string(file).unwrap()).unwrap())
}

#[cfg(unix)]
#[test]
fn says_which_file_cannot_be_read() {
    let files = Files::new();
    // Not a missing permission, as tests can run as root
    let file = files.write("config.yml", "").join("config.yml");
    let error = ConfigLoader::new(&file).load().unwrap_err().to_string();
    assert!(error.starts_with(&format!("Could not read {}: ", file.display())), "{error}");
}

fn latest_comment(path: &[&str]) -> String {
    let files = Files::new();
    load(files.new_file());
    let latest = Document::parse(&fs::read_to_string(files.new_file()).unwrap()).unwrap();
    latest.comment(path).unwrap().to_owned()
}

fn environment(variables: &[(&str, &str)]) -> Vec<(String, String)> {
    variables.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect()
}

/// A new file is `default.yml`, byte for byte, and is left alone afterwards. That is what Java writes with the sections
/// `extras` and `telemetry`, and with comments of our own where this server differs.
#[test]
fn creates_the_file_of_java() {
    let files = Files::new();
    let config = load(files.new_file());
    let written = fs::read_to_string(files.new_file()).unwrap();
    let uuid = config.metrics_uuid.to_string();
    assert_ne!(config.metrics_uuid, Uuid::nil());
    // The debugging option of this build isn't in Java
    #[cfg(not(feature = "packet-capture"))]
    assert_eq!(written.replace(&uuid, &Uuid::nil().to_string()), include_str!("default.yml"));

    let modified = fs::metadata(files.new_file()).unwrap().modified().unwrap();
    assert_eq!(load(files.new_file()).metrics_uuid.to_string(), uuid);
    assert_eq!(fs::read_to_string(files.new_file()).unwrap(), written);
    assert_eq!(fs::metadata(files.new_file()).unwrap().modified().unwrap(), modified);
}

/// Who doesn't ask for an extra gets what Geyser does.
#[test]
fn extras_are_off_until_somebody_turns_them_on() {
    let files = Files::new();
    assert_eq!(load(files.new_file()).extras, ExtrasConfig::default());
    assert!(!ExtrasConfig::default().fix_distance_jitter);
    assert!(!ExtrasConfig::default().show_tall_worlds);

    // A file from before there were any stays as it is
    let file = files.new_file();
    let written = fs::read_to_string(&file).unwrap();
    let start = written.find("# Only Geyserite has these").unwrap();
    let end = written.find("# Sends metrics").unwrap();
    let old = [&written[..start], &written[end..]].concat();
    fs::write(&file, &old).unwrap();
    assert_eq!(load(file.clone()).extras, ExtrasConfig::default());
    assert_eq!(fs::read_to_string(&file).unwrap(), old);

    fs::write(&file, old.clone() + "\nextras:\n  fix-distance-jitter: true\n").unwrap();
    let extras = load(file.clone()).extras;
    assert!(extras.fix_distance_jitter && !extras.show_tall_worlds);
    fs::write(&file, old + "\nextras:\n  show-tall-worlds: true\n").unwrap();
    let extras = load(file).extras;
    assert!(extras.show_tall_worlds && !extras.fix_distance_jitter);
}

#[test]
fn migrates_the_default_of_version_4() {
    let files = Files::new();
    let file = files.copy("v4default.yml");
    let config = load(file.clone());
    assert_eq!(config.bedrock.transport, Transport::NetherNet);
    load(files.new_file());
    let written = fs::read_to_string(files.new_file()).unwrap();
    let uuid = load(files.new_file()).metrics_uuid.to_string();
    // The old file turned metrics on, and that is kept
    let expected =
        written.replace(&uuid, &Uuid::nil().to_string()).replace("enable-metrics: false", "enable-metrics: true");
    assert_eq!(fs::read_to_string(file).unwrap(), expected);
}

#[test]
fn migrates_every_option_of_version_4() {
    let files = Files::new();
    let config = load(files.copy("all-changed.yml"));

    assert_eq!((config.bedrock.address.as_str(), config.bedrock.port), ("127.0.0.1", 19122));
    assert_eq!((config.bedrock.transport, config.bedrock.webrtc_port), (Transport::NetherNet, 0));

    assert_eq!((config.remote.address.as_str(), config.remote.port), ("test.geysermc.org", 25564));
    assert_eq!(config.remote.auth_type, AuthType::Floodgate);
    assert!(config.remote.forward_hostname);

    assert_eq!(config.motd.primary_motd, "Gayser");
    assert_eq!(config.motd.secondary_motd, "Another Gayser server.");
    assert!(!config.motd.passthrough_motd);
    assert!(!config.motd.passthrough_player_counts);
    assert_eq!((config.motd.ping_passthrough_interval, config.motd.max_players), (2, 99));

    let gameplay = &config.gameplay;
    assert!(!gameplay.command_suggestions);
    assert!(gameplay.forward_player_ping);
    assert_eq!(gameplay.cooldown_type, CooldownType::Crosshair);
    assert_eq!(gameplay.server_name, "Gayser");
    assert!(!gameplay.show_coordinates);
    assert!(gameplay.disable_bedrock_scaffolding);
    assert_eq!((gameplay.custom_skull_render_distance, gameplay.max_visible_custom_skulls), (19, 111));
    assert!(!gameplay.enable_custom_content);
    assert!(gameplay.nether_roof_workaround);
    assert!(!gameplay.force_resource_packs);
    assert!(gameplay.xbox_achievements_enabled);
    assert_eq!(gameplay.unusable_space_block, "minecraft:apple");
    assert!(gameplay.emotes_enabled);
    assert_eq!(config.extras.actions.emote, Action::SwapOffhand);

    let advanced = &config.advanced;
    assert_eq!((advanced.cache_images, advanced.scoreboard_packet_threshold), (10, 10));
    assert_eq!(advanced.floodgate_key_file, "keyyy.pem");
    assert_eq!((advanced.bedrock.broadcast_port, advanced.bedrock.compression_level), (19133, 5));
    assert_eq!(advanced.bedrock.haproxy_protocol_whitelisted_ips, ["127.0.0.1", "172.18.0.0/13"]);
    assert!(advanced.bedrock.use_haproxy_protocol());
    assert!(advanced.bedrock.validate_bedrock_login);
    assert_eq!(advanced.bedrock.mtu, 1399);
    assert!(advanced.java.use_haproxy_protocol);

    assert_eq!(config.default_locale, "en_uk");
    assert!(!config.log_player_ip_addresses);
    assert!(!config.notify_on_new_bedrock_update);
    assert_eq!(config.pending_authentication_timeout, 111);
    assert_eq!(config.saved_user_logins, ["ThisExampleUsername", "ThisOther"]);
    assert!(config.debug_mode);
    assert!(!config.enable_metrics);
    assert_eq!(config.metrics_uuid, Uuid::nil());
    assert_eq!(config.config_version, CONFIG_VERSION);
}

/// A program that starts Geyser can write one like this: options of version 4 with ones of today in between.
#[test]
fn reads_a_config_with_options_of_two_versions() {
    let files = Files::new();
    let config = load(files.copy("embedded.yml"));

    let bedrock = &config.bedrock;
    assert_eq!((&*bedrock.address, bedrock.port, bedrock.webrtc_port), ("udp.example", 19132, 19133));
    assert_eq!((bedrock.transport, bedrock.signaling.mode), (Transport::Both, SignalingMode::Builtin));
    assert_eq!(bedrock.signaling.advertise_addresses, ["203.0.113.7:19133"]);
    assert!(!bedrock.signaling.stun_discovery);

    let java = &config.remote;
    assert_eq!((&*java.address, java.port, java.auth_type), ("127.0.0.1", 25567, AuthType::Floodgate));
    assert!(java.forward_hostname);

    let motd = &config.motd;
    assert_eq!((&*motd.primary_motd, &*motd.secondary_motd, motd.max_players), ("Example", "Bedrock cross-play", 100));
    assert!(!motd.passthrough_motd && !motd.passthrough_player_counts);

    let gameplay = &config.gameplay;
    assert_eq!((&*gameplay.server_name, gameplay.cooldown_type), ("Example", CooldownType::Crosshair));
    assert!(gameplay.show_coordinates);
    // As in Geyser, "allow-custom-skulls" only counts next to this one
    assert_eq!(gameplay.max_visible_custom_skulls, 128);
    let off = [
        gameplay.forward_player_ping,
        gameplay.enable_custom_content,
        gameplay.disable_bedrock_scaffolding,
        gameplay.xbox_achievements_enabled,
        config.log_player_ip_addresses,
        config.notify_on_new_bedrock_update,
        config.debug_mode,
    ];
    assert_eq!(off, [false; 7]);

    let advanced = &config.advanced;
    assert_eq!((&*advanced.floodgate_key_file, advanced.scoreboard_packet_threshold), ("key.bin", 20));
    assert_eq!((advanced.bedrock.compression_level, advanced.bedrock.mtu), (4, 1400));
    assert!(advanced.java.use_haproxy_protocol && !advanced.bedrock.use_haproxy_protocol());
}

#[test]
fn migrates_legacy_values() {
    let files = Files::new();
    let config = load(files.copy("legacy.yml"));
    assert_eq!(config.advanced.floodgate_key_file, "key.pem");
    assert_eq!(config.gameplay.cooldown_type, CooldownType::Crosshair);
    assert!(config.gameplay.emotes_enabled);
    assert_eq!(config.extras, ExtrasConfig::default());

    let config = load(files.copy("no-emotes-no-skulls.yml"));
    assert_eq!(config.gameplay.max_visible_custom_skulls, 0);
    assert!(!config.gameplay.emotes_enabled);
    assert_eq!(config.extras.actions.emote, Action::SwapOffhand);
}

#[test]
fn migrates_signaling_to_one_list() {
    let config = load(Files::new().copy("v10-signaling.yml"));
    // Each address once, built-in's first
    let signaling = &config.bedrock.signaling;
    assert_eq!(signaling.advertise_addresses, ["1.1.1.1", "play.example.com:19133", "8.8.8.8:19133"]);
    assert!(!signaling.stun_discovery);
    assert_eq!(signaling.mode, SignalingMode::Hybrid);
    assert!(config.advanced.nxs.assisted_joins);
}

#[test]
fn migrates_the_haproxy_switch() {
    // The two old comments explain the removed switch, so the current one replaces them
    for name in ["v11-haproxy-off.yml", "v11-haproxy-any.yml", "v11-haproxy-old-comment.yml"] {
        let files = Files::new();
        let file = files.copy(name);
        // Listed while off, the proxies were ignored. On without any is off until they are listed.
        let on = name == "v11-haproxy-old-comment.yml";
        let config = load(file.clone());
        assert_eq!(config.advanced.bedrock.haproxy_protocol_whitelisted_ips.len(), usize::from(on), "{name}");
        assert_eq!(config.advanced.bedrock.prefer_signaling_proxy_address, on, "{name}");
        let migrated = Document::parse(&fs::read_to_string(file).unwrap()).unwrap();
        assert_eq!(migrated.comment(&PROXIES), Some(latest_comment(&PROXIES).as_str()), "{name}");
        assert!(migrated.get(&["advanced", "bedrock", "use-haproxy-protocol"]).is_none());
    }
}

#[test]
fn keeps_the_address_of_trusted_proxies() {
    let prefers = |options: &str| {
        let (config, _) = migrate(&format!("advanced:\n  bedrock:\n{options}config-version: 11\n"));
        config.advanced.bedrock.prefer_signaling_proxy_address
    };
    assert!(prefers("    signaling-trusted-proxies:\n    - 10.0.0.1\n"));
    assert!(!prefers("    compression-level: 6\n"));
    // An explicit choice stays
    assert!(!prefers("    signaling-trusted-proxies:\n    - 10.0.0.1\n    prefer-signaling-proxy-address: false\n"));
}

#[test]
fn moves_the_raknet_transport() {
    let transport = ["bedrock", "transport"];
    let files = Files::new();
    let file = files.copy("v11-raknet-only-removal.yml");
    assert_eq!(load(file.clone()).bedrock.transport, Transport::NetherNet);
    let migrated = Document::parse(&fs::read_to_string(file).unwrap()).unwrap();
    // The comment no longer offers "raknet" either
    assert_eq!(migrated.comment(&transport), Some(latest_comment(&transport).as_str()));

    // Edited by hand at the current version, as an argument and as a variable, in any case
    let (edited, _) = migrate(&format!("bedrock:\n  transport: raknet\nconfig-version: {CONFIG_VERSION}\n"));
    assert_eq!(edited.bedrock.transport, Transport::NetherNet);
    let overridden =
        ConfigLoader::new(files.new_file()).arguments(environment(&[("bedrock.transport", "raknet")])).load().unwrap();
    assert_eq!(overridden.bedrock.transport, Transport::NetherNet);
    let overridden = ConfigLoader::new(files.new_file())
        .environment(environment(&[("GEYSER_BEDROCK_TRANSPORT", "RakNet")]))
        .load()
        .unwrap();
    assert_eq!(overridden.bedrock.transport, Transport::NetherNet);

    // A comment of the user's own that mentions it stays
    let (_, own) =
        migrate("bedrock:\n  # Moved off \"raknet\" for the proxy\n  transport: RakNet\nconfig-version: 11\n");
    assert_eq!(own.comment(&transport), Some("Moved off \"raknet\" for the proxy"));
}

#[test]
fn keeps_comments_of_newer_files() {
    let files = Files::new();
    let file = files.copy("helpful-smp.yml");
    let old = Document::parse(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(load(file.clone()).motd.primary_motd, "Very Helpful");
    let new = Document::parse(&fs::read_to_string(&file).unwrap()).unwrap();
    let path = ["gameplay", "nether-roof-workaround"];
    assert_eq!(new.comment(&path), old.comment(&path));
    assert!(new.comment(&path).is_some());
}

#[test]
fn refuses_invalid_files() {
    for name in ["invalid_enum.yml", "invalid_remote.yml", "port_out_of_range.yml"] {
        let files = Files::new();
        let file = files.copy(&format!("invalid/{name}"));
        let before = fs::read_to_string(&file).unwrap();
        assert!(ConfigLoader::new(&file).load().is_err(), "{name}");
        assert_eq!(fs::read_to_string(&file).unwrap(), before, "{name} is left for the user to correct");
    }
    for option in ["advanced: { bedrock: { compression-level: 10 } }", "motd: { max-players: many }", "motd: 5"] {
        let files = Files::new();
        assert!(ConfigLoader::new(files.write("config.yml", option)).load().is_err(), "{option}");
    }
}

#[test]
fn an_unknown_action_is_an_error_that_says_what_there_is() {
    let files = Files::new();
    let load = |text: &str| ConfigLoader::new(files.write("config.yml", text)).load();
    let config = load("extras: { actions: { pick-block: Swap-Offhand, sneak-drop: disabled } }").unwrap();
    let expected =
        ActionsConfig { pick_block: Action::SwapOffhand, sneak_drop: Action::Disabled, ..ActionsConfig::default() };
    assert_eq!(config.extras, ExtrasConfig { actions: expected, ..ExtrasConfig::default() });

    let error = load("extras: { actions: { pick-block: jump } }").unwrap_err().to_string();
    assert_eq!(
        error,
        "extras.actions.pick-block: unknown variant `jump`, expected one of `default`, `disabled`, `swap-offhand`, `reconnect`, \
         `toggle-tooltips`, `menu`, `advancements`, `statistics`, `player-list`, `open-inventory`"
    );

    let error = load("gameplay: { cooldown-type: loud }").unwrap_err().to_string();
    assert!(error.starts_with("gameplay.cooldown-type: unknown variant `loud`"), "{error}");

    let error = load("extras: { actions: { emote: menu } }").unwrap_err().to_string();
    assert!(error.contains("set extras.menu to true"), "{error}");
    assert!(load("extras: { actions: { emote: menu }, menu: true }").unwrap().extras.menu);
    // Both can also come from somewhere else than the file
    let variables = environment(&[("GEYSER_EXTRAS_MENU", "true")]);
    let file = files.write("config.yml", "extras: { actions: { emote: menu } }");
    assert!(ConfigLoader::new(file).environment(variables).load().unwrap().extras.menu);
}

#[test]
fn both_sections_of_geyserite_keep_their_comments() {
    assert!(latest_comment(&["extras"]).starts_with("Only Geyserite has these."));
    assert!(latest_comment(&["telemetry"]).starts_with("Sends metrics,"));
}

#[test]
fn the_websites_for_capes_are_a_list_of_addresses() {
    let files = Files::new();
    let load = |text: &str| ConfigLoader::new(files.write("config.yml", text)).load();
    let config = load("extras: { cosmetics: { capes: true, cape-urls: ['http://a.example/{uuid}'], ears-urls: [] } }");
    let cosmetics = config.unwrap().extras.cosmetics;
    assert!(cosmetics.capes && !cosmetics.ears && cosmetics.ears_urls.is_empty());
    assert_eq!(cosmetics.cape_urls, ["http://a.example/{uuid}"]);

    for wrong in ["optifine", "file:///etc/passwd", ""] {
        let error = load(&format!("extras: {{ cosmetics: {{ cape-urls: ['{wrong}'] }} }}")).unwrap_err().to_string();
        assert_eq!(error, format!("extras.cosmetics.cape-urls: {wrong:?} is not the address of a website"));
    }
}

#[test]
fn converts_values_like_configurate() {
    let (config, _) = migrate(&format!(
        "java: {{ port: '25570', auth-type: OFFLINE }}\nmotd: {{ primary-motd: 5, passthrough-motd: 'no' }}\n\
         saved-user-logins: Alex\nconfig-version: {CONFIG_VERSION}\n"
    ));
    assert_eq!((config.remote.port, config.remote.auth_type), (25570, AuthType::Offline));
    assert_eq!((config.motd.primary_motd.as_str(), config.motd.passthrough_motd), ("5", false));
    assert_eq!(config.saved_user_logins, ["Alex"]);
}

/// Files that Geyserite wrote before it had the format of Geyser.
#[test]
fn reads_files_of_older_geyserite_versions() {
    for version in ["", "config-version: 7\n"] {
        let (config, _) = migrate(&format!(
            "bedrock:\n  address: 0.0.0.0:19140\n  webrtc-port: 19141\n  transport: both\n  motd1: One\n  motd2: Two\n  \
             server_name: Old\n  enable_proxy_protocol: true\n  proxy_protocol_whitelist: [10.0.0.1]\nremote:\n  \
             address: 10.1.1.1\n  port: 25570\n  auth-type: offline\n{version}"
        ));
        assert_eq!((config.bedrock.address.as_str(), config.bedrock.port), ("0.0.0.0", 19140));
        assert_eq!((config.bedrock.webrtc_port, config.bedrock.transport), (19141, Transport::Both));
        assert_eq!((config.motd.primary_motd.as_str(), config.motd.secondary_motd.as_str()), ("One", "Two"));
        assert_eq!((config.remote.address.as_str(), config.remote.port), ("10.1.1.1", 25570));
        assert_eq!(config.remote.auth_type, AuthType::Offline);
        assert_eq!(config.advanced.bedrock.haproxy_protocol_whitelisted_ips, ["10.0.0.1"]);
    }
}

#[test]
fn takes_overrides_from_the_environment() {
    let files = Files::new();
    let config = ConfigLoader::new(files.new_file())
        .environment(environment(&[
            ("GEYSER_BEDROCK_PORT", "19200"),
            ("GEYSER_JAVA_AUTH_TYPE", "floodgate"),
            ("GEYSER_DEBUG_MODE", "true"),
            ("GEYSER_MOTD_PRIMARY_MOTD", "a lovely motd"),
            ("GEYSER_BEDROCK_SIGNALING_ADVERTISE_ADDRESSES", "play.example.com, 198.51.100.1, [2001:db8::1]:19133,,"),
            ("GEYSER_BEDROCK_SIGNALING_STUN_DISCOVERY", "false"),
            ("GEYSER_ADVANCED_BEDROCK_PREFER_SIGNALING_PROXY_ADDRESS", "true"),
            ("GEYSER_SAVED_USER_LOGINS", ""),
        ]))
        .load()
        .unwrap();
    assert_eq!((config.bedrock.port, config.remote.auth_type), (19200, AuthType::Floodgate));
    assert!(config.debug_mode);
    assert_eq!(config.motd.primary_motd, "a lovely motd");
    assert_eq!(
        config.bedrock.signaling.advertise_addresses,
        ["play.example.com", "198.51.100.1", "[2001:db8::1]:19133"]
    );
    assert!(!config.bedrock.signaling.stun_discovery);
    assert!(config.advanced.bedrock.prefer_signaling_proxy_address);
    assert!(config.saved_user_logins.is_empty());

    let reloaded = load(files.new_file());
    assert_eq!((reloaded.bedrock.port, reloaded.debug_mode), (19132, false), "nothing is written to the file");
}

/// Hosts are told the names of these.
#[test]
fn every_option_has_its_own_variable() {
    fn collect(node: &serde_yaml::Value, name: String, names: &mut Vec<String>) {
        match node {
            serde_yaml::Value::Mapping(section) => {
                for (option, value) in section {
                    collect(
                        value,
                        format!("{name}_{}", option.as_str().unwrap().replace('-', "_").to_uppercase()),
                        names,
                    );
                }
            }
            _ => names.push(name),
        }
    }
    let mut root = serde_yaml::to_value(GeyserConfig::default()).unwrap();
    let mut names = Vec::new();
    collect(&root, "GEYSER".to_owned(), &mut names);
    let unique: std::collections::BTreeSet<_> = names.iter().collect();
    assert_eq!(unique.len(), names.len());
    assert!(names.iter().all(|name| name.len() <= 64), "{names:?}");
    // Each is taken, except the version, which only migrations read
    assert_eq!(environment::apply(&mut root, names.into_iter().map(|name| (name, "1".to_owned()))), [""; 0]);
}

#[test]
fn names_variables_that_are_no_option() {
    let mut root = serde_yaml::to_value(GeyserConfig::default()).unwrap();
    let before = root.clone();
    let unknown = environment::apply(
        &mut root,
        environment(&[
            ("GEYSER_DOES_NOT_EXIST", "1"),
            ("GEYSER_BEDROCK", "section"),
            // Empty, but still a section
            ("GEYSER_ADVANCED_NXS_LOCATION", "DE"),
            ("GEYSER_CONFIG_VERSION", "1"),
            ("NOT_GEYSER_BEDROCK_PORT", "1"),
            ("GEYSER_ADDITIONAL_HEADERS", "X-Example: yes"),
            ("GEYSER_RAKNET_PORT", "19140"),
            ("GEYSER_MICROSOFT_LOGIN_THREADS", "4"),
            ("GEYSER_DEBUG_TEXT_DISPLAYS", "true"),
            ("GEYSER_BEDROCK_CLONE_REMOTE_PORT", "true"),
            ("GEYSER_BEDROCK_SIGNALING_NXS_ADVERTISE_ADDRESSES", "198.51.100.1"),
        ])
        .into_iter(),
    );
    assert_eq!(
        unknown,
        [
            "GEYSER_ADVANCED_NXS_LOCATION",
            "GEYSER_BEDROCK",
            "GEYSER_BEDROCK_SIGNALING_NXS_ADVERTISE_ADDRESSES",
            "GEYSER_DOES_NOT_EXIST"
        ]
    );
    assert_eq!(root, before);
}

#[test]
fn finds_the_variable_of_a_system_property() {
    for (property, variable) in [
        ("geyserSignalingAddress", Some("GEYSER_SIGNALING_ADDRESS")),
        ("geyserNetherNetLogLevel", Some("GEYSER_NETHERNET_LOG_LEVEL")),
        ("Geyser.NoPlayerListPS", Some("GEYSER_NO_PLAYER_LIST_PS")),
        ("Geyser.ListenCount", Some("GEYSER_LISTEN_COUNT")),
        ("Geyser.PrintEntitySpawnDebug", Some("GEYSER_PRINT_ENTITY_SPAWN_DEBUG")),
        ("Geyser.PrintSecureChatInformation", Some("GEYSER_PRINT_SECURE_CHAT_INFORMATION")),
        ("Geyser.ShowChunkHeightWarningLogs", Some("GEYSER_SHOW_CHUNK_HEIGHT_WARNING_LOGS")),
        ("Geyser.ShowPlayerListLogs", Some("GEYSER_SHOW_PLAYER_LIST_LOGS")),
        ("Geyser.ShowResourcePackLengthWarning", Some("GEYSER_SHOW_RESOURCE_PACK_LENGTH_WARNING")),
        ("Geyser.ShowScoreboardLogs", Some("GEYSER_SHOW_SCOREBOARD_LOGS")),
        ("Geyser.RakRateLimitingDisabled", Some("GEYSER_RAK_RATE_LIMITING_DISABLED")),
        ("geyserTransport", None),
        ("io.netty.eventLoopThreads", None),
    ] {
        assert_eq!(variable_of_property(property), variable, "{property}");
    }
}

#[test]
fn only_true_turns_something_on() {
    for (value, default, on) in [
        (None, true, true),
        (None, false, false),
        (Some("TRUE"), false, true),
        (Some("false"), true, false),
        (Some("1"), true, false),
    ] {
        assert_eq!(environment::reads_as_on(value, default), on, "{value:?}");
    }
}

#[test]
fn a_variable_for_a_section_changes_nothing() {
    let files = Files::new();
    let load = |file: PathBuf| {
        let variables = [("GEYSER_ADVANCED_NXS_LOCATION", "DE"), ("GEYSER_ADVANCED_NXS_LOCATION_COUNTRY", "FR")];
        ConfigLoader::new(file).environment(environment(&variables)).load().unwrap().advanced.nxs.location
    };
    assert!(load(files.new_file()).is_empty());
    // The names in it are options only if the file has them
    let file = files.write("config.yml", "advanced: { nxs: { location: { country: DE, city: Berlin } } }");
    let location = load(file);
    assert_eq!((location["country"].as_str(), location["city"].as_str()), ("FR", "Berlin"));
}

/// Kubernetes makes these for a Service that is called "geyser-bedrock"
#[test]
fn variables_of_a_service_are_no_options() {
    let files = Files::new();
    let service = [
        ("GEYSER_BEDROCK_PORT", "tcp://10.96.0.7:19132"),
        ("GEYSER_BEDROCK_PORT_19132_TCP", "tcp://10.96.0.7:19132"),
        ("GEYSER_BEDROCK_PORT_19132_TCP_PROTO", "tcp"),
        ("GEYSER_BEDROCK_PORT_19132_TCP_PORT", "19132"),
        ("GEYSER_BEDROCK_PORT_19132_TCP_ADDR", "10.96.0.7"),
        ("GEYSER_BEDROCK_PORT_19132_UDP", "udp://10.96.0.7:19132"),
        ("GEYSER_BEDROCK_SERVICE_HOST", "10.96.0.7"),
        ("GEYSER_BEDROCK_SERVICE_PORT", "19132"),
        ("GEYSER_BEDROCK_SERVICE_PORT_SIGNALING", "19132"),
    ];
    let config = ConfigLoader::new(files.new_file()).environment(environment(&service)).load().unwrap();
    assert_eq!(config.bedrock.port, 19132);
    let options = serde_yaml::to_value(config).unwrap();
    let mut root = options.clone();
    assert_eq!(environment::apply(&mut root, environment(&service).into_iter()), [""; 0]);
    assert_eq!(root, options);
}

/// What Configurate 4.2.0-GeyserMC does with these
#[test]
fn numbers_without_a_range_can_be_negative() {
    let numbers = |config: GeyserConfig| {
        let (motd, advanced) = (config.motd, config.advanced);
        [
            i64::from(motd.max_players),
            motd.ping_passthrough_interval.into(),
            advanced.cache_images.into(),
            advanced.scoreboard_packet_threshold.into(),
            advanced.bedrock.mtu.into(),
            config.pending_authentication_timeout.into(),
        ]
    };
    let (config, _) = migrate(&format!(
        "motd: {{ max-players: -1, ping-passthrough-interval: '-2' }}\npending-authentication-timeout: -2147483648\n\
         advanced: {{ cache-images: -3, scoreboard-packet-threshold: -4, bedrock: {{ mtu: -5 }} }}\n\
         config-version: {CONFIG_VERSION}\n"
    ));
    assert_eq!(numbers(config), [-1, -2, -3, -4, -5, i64::from(i32::MIN)]);

    let files = Files::new();
    let config = ConfigLoader::new(files.new_file())
        .environment(environment(&[("GEYSER_MOTD_MAX_PLAYERS", "-1"), ("GEYSER_ADVANCED_BEDROCK_MTU", "70000")]))
        .arguments(environment(&[("advanced.cache-images", "-3")]))
        .load()
        .unwrap();
    assert_eq!(numbers(config), [-1, 3, -3, 20, 70000, 120]);

    for wrong in ["motd: { max-players: 2147483648 }", "bedrock: { port: -1 }", "bedrock: { webrtc-port: -1 }"] {
        assert!(ConfigLoader::new(files.write("config.yml", wrong)).load().is_err(), "{wrong}");
    }
}

#[test]
fn takes_overrides_from_arguments() {
    let files = Files::new();
    let config = ConfigLoader::new(files.new_file())
        .environment(environment(&[("GEYSER_BEDROCK_PORT", "19200")]))
        .arguments(environment(&[("bedrock.port", "19300"), ("java.address", "10.1.1.1"), ("no.option", "1")]))
        .load()
        .unwrap();
    assert_eq!((config.bedrock.port, config.remote.address.as_str()), (19300, "10.1.1.1"));
    assert_eq!(load(files.new_file()).bedrock.port, 19132);
}

#[test]
fn secrets_in_arguments_are_not_logged() {
    let files = Files::new();
    let loader = ConfigLoader::new(files.new_file()).arguments(environment(&[
        ("bedrock.signaling.nxs.token", "hidden-token"),
        ("bedrock.signaling.builtin.https.password", "hidden-password"),
        ("java.address", "hidden.example.org"),
        ("motd.primary-motd", "shown"),
    ]));
    let log = files.write("log", "");
    let subscriber =
        tracing_subscriber::fmt().with_ansi(false).with_writer(Arc::new(fs::File::create(&log).unwrap())).finish();
    // Another test that reaches a log line first turns it off, as it has no subscriber, and it can be in the
    // middle of that. So turn all of them on again until ours are there.
    let mut configs = (0..100).map(|_| {
        std::thread::sleep(Duration::from_millis(10));
        tracing::callsite::rebuild_interest_cache();
        loader.load().unwrap()
    });
    let is_logged = |_: &GeyserConfig| fs::read_to_string(&log).unwrap().contains("primary-motd");
    let config = tracing::subscriber::with_default(subscriber, || configs.find(is_logged)).unwrap();
    let signaling = &config.bedrock.signaling;
    assert_eq!(
        (signaling.nxs.token.as_str(), signaling.builtin.https.password.as_str()),
        ("hidden-token", "hidden-password")
    );

    let log = fs::read_to_string(log).unwrap();
    assert!(!log.contains("hidden"), "{log}");
    for shown in ["bedrock.signaling.nxs.token = ***", "https.password = ***", "motd.primary-motd = shown"] {
        assert!(log.contains(shown), "{shown} is missing in:\n{log}");
    }
}
