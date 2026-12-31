//! Compares our answers with those of the Java Geyser's own classes
//!
//! `tools/java-oracle` asks Java, and its README tells how to do that again. Each line of a file has a question and
//! what Java says. Without `ORACLE_ANSWERS`, which names a directory with new answers, the stored ones are read.
//! `ORACLE_REPORT` names a directory that gets a file with everything that differs.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::codec::packet_name;
use bedrock_protocol_rs::packet::{SpawnParticleEffectPacket, VersionedPacket};
use bedrock_protocol_rs::types::{ContainerSlotType, VarIntRead};
use bedrock_protocol_rs::Connection;
use bytes::{Bytes, BytesMut};
use geyserite_protocol_java::data::read_data_component_patch;
use geyserite_protocol_java::minecraft_codec::MINECRAFT_CODEC;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::{
    ClientboundEntityEventPacket, ClientboundLevelEventPacket, ClientboundSetEntityDataPacket,
    ClientboundSystemChatPacket, ContainerType,
};
use geyserite_protocol_java::packets::serverbound::ServerboundSetGameRulePacket;
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::state::ProtocolState;
use regex::Regex;

use crate::inventory::GeyserItemStack;
use crate::level::block::block_state_values::is_waterlogged;
use crate::level::block::BlockState;
use crate::level::physics::BoundingBox;
use crate::network::handler::{PacketHandler, PacketResult};
use crate::network::java_config_handler::JavaConfigHandler;
use crate::network::java_handler::JavaPacketHandler;
use crate::registry::java::JavaRegistries;
use crate::registry::{BlockRegistries, DEFAULT_BEDROCK_PROTOCOL};
use crate::session::GeyserSession;
use crate::translator::inventory::init_registry;
use crate::translator::item::ItemTranslator;
use crate::translator::text;

mod canonical;

fn read(topic: &str) -> String {
    if let Some(directory) = std::env::var_os("ORACLE_ANSWERS") {
        return std::fs::read_to_string(PathBuf::from(directory).join(topic).with_extension("tsv")).unwrap();
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/oracle").join(topic).with_extension("tsv.gz");
    let mut answers = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).unwrap()).read_to_string(&mut answers).unwrap();
    answers
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn hex(text: &str) -> Bytes {
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap()).collect()
}

/// A difference that somebody looked at, in the topics with packets
struct Known {
    group: String,
    /// What differs: `Packet` if one is only on one side, `Packet.field`, or `server` for the packets to the Java
    /// server. Everything else has to be equal.
    what: Vec<String>,
    /// How many of the stored answers differ, and the checksum of ours
    stored: String,
    reason: String,
    count: usize,
    checksum: flate2::Crc,
}

impl Known {
    fn found(&self) -> String {
        format!("{} {:08x}", self.count, self.checksum.sum())
    }

    /// Whether the packets are equal without what may differ
    fn explains(&self, java: &Answer, rust: &Answer) -> bool {
        let is_known = |what: &str| self.what.iter().any(|known| known == what);
        let (java_packets, rust_packets) = (java.without(&self.what), rust.without(&self.what));
        java_packets == rust_packets && (java.to_server == rust.to_server || is_known("server"))
    }
}

/// What one side sends because of a packet, as text
struct Answer {
    to_client: Vec<String>,
    to_server: Vec<String>,
}

impl Answer {
    fn without(&self, what: &[String]) -> Vec<String> {
        let mut packets = self.to_client.clone();
        packets.retain(|packet| !what.iter().any(|known| packet.split(' ').next() == Some(known)));
        for packet in &mut packets {
            for (name, field) in what.iter().filter_map(|known| known.split_once('.')) {
                if packet.starts_with(name) {
                    remove_field(packet, &format!("{field}: "));
                }
            }
        }
        packets
    }
}

impl std::fmt::Display for Answer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.to_client.iter().chain(&self.to_server).try_for_each(|packet| write!(formatter, "\n      {packet}"))
    }
}

/// Removes the values of a field from the debug text of a packet.
fn remove_field(packet: &mut String, field: &str) {
    let mut from = 0;
    while let Some(at) = packet[from..].find(field) {
        let is_whole_name = packet[..from + at].ends_with([' ', '{']);
        from += at + field.len();
        if !is_whole_name {
            continue;
        }
        let mut depth = 0;
        let end = packet[from..].find(|character| {
            match character {
                '{' | '[' | '(' => depth += 1,
                '}' | ']' | ')' => depth -= 1,
                _ => {}
            }
            depth < 0 || depth == 0 && character == ','
        });
        let end = end.map_or(packet.len(), |end| from + end);
        packet.replace_range(from..end, "");
    }
}

/// Reads `tests/oracle/known.tsv`, where each line has a topic, a group, the Java class, what may differ, how many of the
/// stored answers do with the checksum of ours, and the reason
fn known(topic: &str) -> Vec<Known> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/oracle/known.tsv");
    std::fs::read_to_string(file)
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .filter(|fields| fields[0] == topic)
        .map(|fields| Known {
            group: fields[1].to_string(),
            what: fields[3].split(',').map(str::to_string).collect(),
            stored: fields[4].to_string(),
            reason: fields[5].to_string(),
            count: 0,
            checksum: flate2::Crc::new(),
        })
        .collect()
}

/// Collects what differs. The shortest question of each group says the most.
struct Report {
    topic: &'static str,
    compared: usize,
    /// Java throws an exception for these, or Geyser makes up another answer each time
    skipped: usize,
    differences: BTreeMap<String, (usize, String)>,
    known: Vec<Known>,
}

impl Report {
    fn new(topic: &'static str) -> Self {
        Self { topic, compared: 0, skipped: 0, differences: BTreeMap::new(), known: known(topic) }
    }

    fn compare(&mut self, group: impl Into<String>, question: &str, java: &str, rust: &str) {
        self.compared += 1;
        if java != rust {
            self.differs(group.into(), format!("{question}\n    Java {java}\n    Rust {rust}"));
        }
    }

    fn differs(&mut self, group: String, example: String) {
        let (count, shortest) = self.differences.entry(group).or_insert_with(|| (0, example.clone()));
        *count += 1;
        // The first one shows where it begins, if others only come from it
        if example.len() < shortest.len() && std::env::var_os("ORACLE_FIRST").is_none() {
            *shortest = example;
        }
    }

    /// Compares what the two sides send, which differs in some way
    fn compare_answers(&mut self, group: String, java: &Answer, rust: &Answer, example: String) {
        match self.known.iter_mut().find(|it| it.group == group && it.explains(java, rust)) {
            Some(known) => {
                known.count += 1;
                known.checksum.update(rust.to_string().as_bytes());
            }
            None => self.differs(group, example),
        }
    }

    #[track_caller]
    fn finish(mut self) {
        for it in std::mem::take(&mut self.known) {
            // New answers have other numbers
            if std::env::var_os("ORACLE_ANSWERS").is_none() && it.found() != it.stored {
                let Known { group, what, stored, .. } = &it;
                self.differs(
                    format!("known.tsv: {group} {}", what.join(",")),
                    format!("it has {stored}, but this is {}", it.found()),
                );
            }
            self.known.push(it);
        }
        let summary = format!(
            "{}: {} compared, {} without one answer of Java, {} kinds of differences, {} known ones\n",
            self.topic,
            self.compared,
            self.skipped,
            self.differences.len(),
            self.known.iter().map(|it| it.count).sum::<usize>()
        );
        let differences: String =
            self.differences.iter().map(|(group, (count, example))| format!("{group} x{count}: {example}\n")).collect();
        if let Some(directory) = std::env::var_os("ORACLE_REPORT") {
            let known = self.known.iter().map(|it| format!("known: {} x{}: {}\n", it.group, it.count, it.reason));
            let report = summary.clone() + &differences + &known.collect::<String>();
            std::fs::write(PathBuf::from(directory).join(self.topic).with_extension("txt"), report).unwrap();
        }
        assert!(self.compared > 0, "{} has no questions", self.topic);
        assert!(self.differences.is_empty(), "{summary}{differences}");
    }
}

/// A panic is an answer, too
fn answer(question: impl FnOnce() -> String) -> String {
    catch_unwind(AssertUnwindSafe(question)).unwrap_or_else(|_| "panics".to_string())
}

fn quote(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\t', "\\t");
    format!("\"{}\"", escaped.replace('\r', "\\r"))
}

/// A session that is in the game, with the registries as Java has them
async fn session(protocol: i32) -> Arc<GeyserSession> {
    crate::registry::Registries::load();
    crate::geyser::Geyser::init(crate::config::GeyserConfig::default(), None);
    let session = Arc::new(GeyserSession::new(Connection::for_test().await, protocol, Arc::new(init_registry())));
    session.set_self_ref(&session);
    let registries = read("registries");
    let registries: Vec<(&str, Vec<_>)> = registries
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(registry, _)| JavaRegistries::NETWORKED.contains(registry))
        .map(|(registry, keys)| (registry, keys.split(' ').map(|key| (key, None)).collect()))
        .collect();
    let registries: Vec<_> = registries.iter().map(|(registry, entries)| (*registry, entries.as_slice())).collect();
    session.java_registry_cache().set_for_test(&registries);
    session.component_cache().write().resolve_components(&session.java_registries());
    // Who it is, as after the login. The same as in `session` of Oracle.java.
    let player = uuid::Uuid::from_u64_pair(0, 99);
    session.set_username("Steve".to_string());
    session.set_xuid("2535400000000001".to_string());
    session.set_uuid(player);
    session.player_entity().base().set_uuid(player);
    session.set_client_data_for_test(crate::auth::ClientData {
        game_version: "1.26.0".to_string(),
        language_code: "en_US".to_string(),
        device_os: crate::auth::DeviceOS::Android,
        ui_profile: crate::auth::UIProfile::Pocket,
        current_input_mode: crate::auth::InputMode::Touch,
        default_input_mode: crate::auth::InputMode::Touch,
        ..Default::default()
    });
    session.permissions_for_test.lock().insert(crate::permissions::Permissions::SERVER_SETTINGS);
    session.sent_packets.lock().clear();
    session
}

/// What the commands of Geyser itself do, whose registry isn't there. The same as in Oracle.java.
fn command(session: &GeyserSession, name: &str) {
    match name {
        "statistics" => {
            session.set_waiting_for_statistics(true);
            session.request_statistics();
        }
        "advancements" => session.advancements_cache().show(session),
        "settings" => {
            session.send_form(crate::util::settings_utils::build_form(session));
        }
        "offhand" => session.request_offhand_swap(),
        "options" => session.open_pause_screen_additions(),
        "quickactions" => session.open_quick_actions(),
        "gamerules" => session.game_rule_handler().request_gamerules(session),
        name => panic!("{name}"),
    }
}

#[tokio::test]
async fn texts() {
    let _session = session(DEFAULT_BEDROCK_PROTOCOL).await;
    let mut report = Report::new("texts");
    for line in read("texts").lines() {
        let [question, input, java] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("{line}") };
        if java.starts_with("throws") {
            report.skipped += 1;
            continue;
        }
        let input = hex(input);
        let (rust, shown) = match question {
            "message" | "raw" | "no-color" | "plain" => {
                // The reader of the text itself is private, and this packet has a flag after it
                let mut bytes: Bytes = [&input[..], &[0]].concat().into();
                let json = ClientboundSystemChatPacket::deserialize(&mut bytes).unwrap().content;
                let convert: fn(&str, &str) -> String = match question {
                    "message" => text::convert_message,
                    "raw" => text::convert_message_raw,
                    "no-color" => text::convert_no_color_message,
                    _ => text::convert_component_to_plain_text,
                };
                (answer(|| quote(&convert(&json, "en_us"))), json)
            }
            _ => {
                let text = String::from_utf8(input.to_vec()).unwrap();
                let rust = answer(|| match question {
                    "legacy" => quote(&text::convert_legacy_message(&text)),
                    "incoming" => quote(&text::convert_incoming_to_plain_text(&text)),
                    "lenient" => quote(&text::convert_to_plain_text_lenient(&text, "en_us")),
                    "space" => quote(&text::normalize_space(&text)),
                    "blank" => text::is_java_blank(&text).to_string(),
                    wrap => quote(&text::wrap_lines(&text, wrap.strip_prefix("wrap-").unwrap().parse().unwrap())),
                });
                (rust, quote(&text))
            }
        };
        let group = question.split('-').next().unwrap();
        if group == "wrap" {
            report.compare(group, &shown, &formatted(java), &formatted(&rust));
        } else {
            report.compare(if group == "no" { question } else { group }, &shown, java, &rust);
        }
    }
    report.finish();
}

/// A text with the active formats before each part of it. Java writes some formats twice after a line break, and also
/// codes that no client has, such as `§ä`.
fn formatted(text: &str) -> String {
    let (mut formats, mut before) = (String::new(), String::new());
    let mut result = String::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character == '§' {
            let Some(format) = characters.next().map(|it| it.to_ascii_lowercase()) else {
                result.push(character);
                break;
            };
            if format == 'r' || format.is_ascii_hexdigit() {
                formats.clear();
            }
            if format != 'r' && format.is_ascii() {
                formats.retain(|it| it != format);
                formats.push(format);
            }
            continue;
        }
        if formats != before {
            result.push_str(&format!("<{formats}>"));
            before.clone_from(&formats);
        }
        result.push(character);
        if character == '\\' {
            let escaped = characters.next();
            result.extend(escaped);
            // Bedrock only keeps colors in the next line, so the others have to be there again
            if escaped == Some('n') {
                formats.retain(|it| it.is_ascii_hexdigit());
                before.clone_from(&formats);
            }
        }
    }
    result
}

#[tokio::test]
async fn items() {
    let mut report = Report::new("items");
    let answers = read("items");
    let mut current: Option<(&str, Arc<GeyserSession>)> = None;
    for line in answers.lines() {
        let [version, tooltips, item, count, patch, java] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("{line}")
        };
        if current.as_ref().is_none_or(|(before, _)| *before != version) {
            current = Some((version, session(version.parse().unwrap()).await));
        }
        if java.starts_with("throws") {
            report.skipped += 1;
            continue;
        }
        let session = &current.as_ref().unwrap().1;
        session.set_advanced_tooltips(tooltips == "advanced");
        let components = read_data_component_patch(&mut hex(patch)).unwrap();
        let shown = format!("{version} {tooltips} item {item} x{count} {components:?}");
        let mut first = components.iter().map(|(component, _)| format!("{component:?}")).collect::<Vec<_>>();
        first.sort();
        let stack = if patch == "0000" {
            GeyserItemStack::new(item.parse().unwrap(), count.parse().unwrap())
        } else {
            GeyserItemStack::with_data_components(item.parse().unwrap(), count.parse().unwrap(), components)
        };
        let rust = answer(|| {
            let translated = ItemTranslator::translate_to_bedrock(session, &stack);
            let data = translated.to_item_data();
            let tag = match data.nbt_data.as_slice() {
                [] => "-".to_string(),
                bytes => canonical::nbt(bytes).unwrap(),
            };
            let blocks = |names: &[String]| format!("[{}]", names.join(","));
            // The numbers of Geyser's own items change with each start of Java
            let id = match translated.identifier.as_str() {
                "" => "minecraft:air#0".to_string(),
                id if id.starts_with("minecraft:") => format!("{id}#{}", data.runtime_id),
                id => id.to_string(),
            };
            let (count, damage, block) = (data.count, data.damage, data.block_runtime_id);
            format!("{id} {count} {damage} {block} {} {} {tag}", blocks(&data.can_place), blocks(&data.can_break))
        });
        // Cloudburst only sends the count and the damage of an item whose name is that of air, and ours is what is sent
        let java = match java.split(' ').collect::<Vec<_>>()[..] {
            [id, count, damage, ..] if id.starts_with("minecraft:air#") => {
                format!("minecraft:air#0 {count} {damage} 0 [] [] -")
            }
            _ => java.to_string(),
        };
        report.compare(if first.is_empty() { "plain".to_string() } else { first.join("+") }, &shown, &java, &rust);
    }
    report.finish();
}

/// The bytes without the hash of an item, which is another one after each start of Java. It has a different number of
/// bytes in the data of block entities and trades.
fn without_hash(name: &str, packet: &[u8]) -> Vec<u8> {
    if name == "SpawnParticleEffectPacket" {
        return without_brightness(packet);
    }
    const NAME: &[u8] = b"GeyserHash";
    let is_var_int = ["BlockEntityDataPacket", "UpdateTradePacket"].contains(&name);
    let (mut bytes, mut rest) = (Vec::with_capacity(packet.len()), packet);
    while let Some(at) = rest.windows(NAME.len()).position(|part| part == NAME) {
        let (before, hash) = rest.split_at(at + NAME.len());
        bytes.extend(before);
        bytes.extend(if is_var_int { &[0][..] } else { &[0; 4] });
        let length = if is_var_int { hash.iter().take_while(|byte| **byte >= 0x80).count() + 1 } else { 4 };
        rest = hash.get(length..).unwrap_or_default();
    }
    bytes.extend(rest);
    bytes
}

/// Dust has a random brightness, whose number of digits is random as well. Only whether a part of the color is zero
/// stays. `Oracle.java` does the same with the answers of Java.
fn without_brightness(packet: &[u8]) -> Vec<u8> {
    let (mut bytes, version) = (Bytes::copy_from_slice(packet), DEFAULT_BEDROCK_PROTOCOL);
    let Ok(mut particle) = SpawnParticleEffectPacket::deserialize(&mut bytes, version) else { return packet.to_vec() };
    let Some(molang) = particle.molang_variables_json.as_mut().filter(|it| it.contains("geyseropt_from_color")) else {
        return packet.to_vec();
    };
    let part = Regex::new(r#"("\.[rgb]","value":\{"type":"float","value":)0\.\d*[1-9]\d*"#).unwrap();
    *molang = part.replace_all(molang, "${1}1.0").into_owned();
    let mut written = BytesMut::new();
    particle.serialize(&mut written, version).unwrap();
    written.into()
}

fn sorted(bytes: &[u8]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    bytes.sort_unstable();
    bytes
}

/// A packet as text, without the order that a hash map has in Java
fn show(version: i32, id: i32, bytes: &Bytes) -> String {
    let mut rest = bytes.clone();
    match bedrock_protocol_rs::codec::codec(version).unwrap().try_decode(&mut rest, id as u32) {
        // The other tests of this crate have these two blocks
        Ok(packet) if rest.is_empty() => {
            let mut text =
                canonical::canonical(&format!("{packet:?}")).replace(", \"mymod:crate\": {}, \"mymod:lamp\": {}", "");
            if text.starts_with("CraftingDataPacket") {
                // Each recipe has a random one
                remove_field(&mut text, "uuid: ");
            }
            text
        }
        Ok(packet) => format!("{} and {rest:02x?} after it", canonical::canonical(&format!("{packet:?}"))),
        Err(error) => format!("{} {bytes:02x?} {error}", packet_name(id as u32).unwrap_or("?")),
    }
}

/// The bytes of Java, which has dots instead of the digits that are random
fn without_dots(java: &str) -> Bytes {
    hex(&java.replace('?', "").replace('.', "0"))
}

/// Both without the random digits
fn without_random(name: &str, java: &str, rust: &Bytes) -> (Bytes, Bytes) {
    let mut rust = without_hash(name, rust);
    if name == "ServerboundSetGameRulePacket" {
        // In the order of a map that is another one in each run of Java
        let rules = |mut bytes: Bytes| {
            let mut rules = ServerboundSetGameRulePacket::deserialize(&mut bytes).unwrap().entries;
            rules.sort_unstable();
            format!("{rules:?} {bytes:?}").into()
        };
        return (rules(without_dots(java)), rules(rust.into()));
    }
    for (rust, _) in rust.iter_mut().zip(java.as_bytes().chunks(2)).filter(|(_, java)| java.contains(&b'.')) {
        *rust = 0;
    }
    (without_dots(java), rust.into())
}

fn same(version: i32, id: i32, name: &str, java: &str, rust: &Bytes) -> bool {
    if java == "?" {
        return true;
    }
    // It has a random color, which can be the same in all runs of Java
    const GLOW: &[u8] = b"glow_particle";
    if name == "SpawnParticleEffectPacket" && java.contains(&to_hex(GLOW)) {
        return rust.windows(GLOW.len()).any(|bytes| bytes == GLOW);
    }
    let (java, rust) = without_random(name, java, rust);
    // Another order has the same bytes. Only commands have numbers of their enums, which are others in another order,
    // and forms have JSON, in which Java writes some characters with their number.
    let has_other_bytes =
        ["AvailableCommandsPacket", "ModalFormRequestPacket", "ServerSettingsResponsePacket"].contains(&name);
    if java == rust || !has_other_bytes && sorted(&java) != sorted(&rust) {
        return java == rust;
    }
    if name == "LevelChunkPacket" {
        let (java, rust) = (canonical::chunk(&java), canonical::chunk(&rust));
        return java == rust && java.1.is_some();
    }
    show(version, id, &java) == show(version, id, &rust)
}

/// Gives a session the packets of the Java server and of the client, and compares what it sends because of each.
///
/// `>` and `<` are the packets of the Java server and to Bedrock, `^` and `v` those of the client and to the Java
/// server. The order between the last two isn't compared, as they have nothing to do with each other. The time stands
/// still, as two clicks are one if they are close together, and only goes on with `+`. `~` is a tick, `=` a command of
/// Geyser, and `#` a packet of the Java server while it configures the player.
async fn scenes(topic: &'static str) {
    let mut report = Report::new(topic);
    let answers = read(topic);
    let mut lines = answers.lines().peekable();
    let (mut current, mut scene, mut version) = (None, "", 0);
    let mut before = 0;
    // How many packets of the kind that a scene is about have an answer
    let mut answered: BTreeMap<&str, usize> = BTreeMap::new();
    while let Some(line) = lines.next() {
        let fields: Vec<_> = line.split('\t').collect();
        if let ["scene", number, name] = fields[..] {
            (scene, version) = (name, number.parse().unwrap());
            let session = session(version).await;
            // The others begin with the login
            session.set_spawned(!name.starts_with("world"));
            if session.is_spawned() {
                session.set_dimension_type(session.dimension_type_by_id(0).unwrap());
                session.player_entity().base().set_entity_id(77);
                session.set_sent_spawn_packet(true);
                session.set_levels(["minecraft:overworld", "a:b"].map(String::from).to_vec());
            }
            session.set_logged_in(true);
            let client = PacketHandler::new(session.clone());
            // Nobody asked for the resource packs
            session.sent_packets.lock().clear();
            current = Some((session, client));
            before = 0;
            continue;
        }
        let [way @ (">" | "^" | "#" | "~" | "+" | "="), id, name, bytes] = fields[..] else { panic!("{line}") };
        let (session, client) = current.as_mut().unwrap();
        let packet = RawPacket::new(id.parse().unwrap(), hex(bytes));
        // Otherwise the scoreboard waits for a thread that isn't there
        session.world_cache().scoreboard_session().reset_packets_per_second(u32::MAX);
        if way == "+" {
            // What is due then runs in tasks of its own, one after the other. Those from before start to wait first.
            for milliseconds in [0, id.parse().unwrap()] {
                tokio::time::advance(Duration::from_millis(milliseconds)).await;
                for _ in 0..100 {
                    tokio::task::yield_now().await;
                }
            }
        }
        let result = answer(|| {
            if way == "~" {
                session.tick();
                return String::new();
            }
            if way == "+" {
                return String::new();
            }
            if way == "=" {
                command(session, name);
                return String::new();
            }
            if way == "#" {
                JavaConfigHandler::new(session.clone()).handle_packet(packet.id, packet.data.clone());
                if name == "ClientboundFinishConfigurationPacket" {
                    *session.java_state_for_test.lock() = ProtocolState::Game;
                }
                return String::new();
            }
            if name == "ClientboundStartConfigurationPacket" {
                *session.java_state_for_test.lock() = ProtocolState::Configuration;
            }
            if way == ">" {
                JavaPacketHandler::new(session.clone()).handle_packet(packet.clone());
                return String::new();
            }
            match client.handle_packet_raw(packet.id as u32, packet.data.clone()) {
                PacketResult::Handled => String::new(),
                result => format!("{result:?}"),
            }
        });
        // The server may have changed how often it ticks, but here only `~` does
        session.stop_ticking();
        let (mut java, mut java_to_server) = (Vec::new(), Vec::new());
        let mut fails = false;
        while let Some(line) = lines.next_if(|line| line.starts_with(['<', 'v', '!'])) {
            let fields: Vec<_> = line.split('\t').collect();
            let packets = if fields[0] == "v" { &mut java_to_server } else { &mut java };
            fails |= fields[0] == "!";
            packets.push((fields[1].parse::<i32>().unwrap(), fields[2], fields[3]));
        }
        let mut rust: Vec<_> = std::mem::take(&mut *session.sent_packets.lock())
            .into_iter()
            .map(|mut packet| (packet.read_unsigned_var_int().unwrap() as i32, packet))
            .collect();
        let rust_to_server = std::mem::take(&mut *session.sent_java_packets.lock());
        before += 1;
        if scene == name {
            *answered.entry(scene).or_default() += usize::from(!fails);
        }
        if fails {
            report.skipped += 1;
            continue;
        }
        report.compared += 1;
        let show = |id: i32, bytes: &Bytes| show(version, id, bytes);
        // One for each entity, in the order of a hash map
        const SYNC_ENTITY_PROPERTY: i32 = 165;
        java.sort_by_cached_key(|(id, _, bytes)| {
            (*id == SYNC_ENTITY_PROPERTY).then(|| show(*id, &without_dots(bytes)))
        });
        rust.sort_by_cached_key(|(id, bytes)| (*id == SYNC_ENTITY_PROPERTY).then(|| show(*id, bytes)));
        // Those that go because the whole world does are in the order of a hash map, too
        if ["ClientboundLoginPacket", "ClientboundRespawnPacket"].contains(&name) {
            const REMOVE_ENTITY: i32 = 14;
            // Those who sat on them get other flags in between, and one of them may be the camera
            const SET_ENTITY_DATA: i32 = 39;
            const CAMERA_INSTRUCTION: i32 = 300;
            let is_removed = |id: &i32| [REMOVE_ENTITY, SET_ENTITY_DATA, CAMERA_INSTRUCTION].contains(id);
            for run in java.chunk_by_mut(|(a, ..), (b, ..)| is_removed(a) && is_removed(b)) {
                run.sort_unstable();
            }
            for run in rust.chunk_by_mut(|(a, _), (b, _)| is_removed(a) && is_removed(b)) {
                run.sort_unstable();
            }
        }
        // So are the blocks that the client changed too early
        if name == "ClientboundBlockChangedAckPacket" {
            java.sort_unstable();
            rust.sort_unstable();
        }
        // Everything that ticks is in a hash map in Java
        if way == "~" {
            java.sort_by_cached_key(|(id, _, bytes)| (*id, show(*id, &without_dots(bytes))));
            rust.sort_by_cached_key(|(id, bytes)| (*id, show(*id, bytes)));
        }
        // Java sends some block entities twice, for example that of a flower pot. Only the last one counts.
        const BLOCK_ENTITY_DATA: i32 = 56;
        let is_last = |seen: &mut BTreeSet<String>, id: i32, bytes: &Bytes| {
            id != BLOCK_ENTITY_DATA || seen.insert(show(id, bytes))
        };
        java.reverse();
        rust.reverse();
        let mut seen = BTreeSet::new();
        java.retain(|(id, _, bytes)| is_last(&mut seen, *id, &without_dots(bytes)));
        let mut seen = BTreeSet::new();
        rust.retain(|(id, bytes)| is_last(&mut seen, *id, bytes));
        java.reverse();
        rust.reverse();
        let is_equal = result.is_empty()
            && java.len() == rust.len()
            && java
                .iter()
                .zip(&rust)
                .all(|((id, name, java), (other, rust))| id == other && same(version, *id, name, java, rust))
            && java_to_server.len() == rust_to_server.len()
            && java_to_server.iter().zip(&rust_to_server).all(|((id, name, java), (other, rust))| {
                let (java, rust) = without_random(name, java, rust);
                id == other && java == rust
            });
        if is_equal {
            continue;
        }
        let java = Answer {
            to_client: java.iter().map(|(id, _, bytes)| show(*id, &without_dots(bytes))).collect(),
            to_server: java_to_server.iter().map(|(id, _, bytes)| format!("{id} {bytes}")).collect(),
        };
        let rust = Answer {
            to_client: rust.iter().map(|(id, bytes)| show(*id, bytes)).collect(),
            to_server: rust_to_server.iter().map(|(id, bytes)| format!("{id} {}", to_hex(bytes))).collect(),
        };
        let what = describe(way, &packet);
        let kind = match topic {
            "entities" | "effects" => format!("{scene} {what}"),
            "world" | "client" | "mixed" | "stories" => format!("{scene} {name}"),
            _ => scene.to_string(),
        };
        let example = format!(
            "{version} after {} packets {name} {bytes} {what}\n    Java {java}\n    Rust {rust}{result}",
            before - 1
        );
        if result.is_empty() {
            report.compare_answers(kind, &java, &rust, example);
        } else {
            report.differs(kind, example);
        }
    }
    for (packet, _) in answered.iter().filter(|(packet, count)| **count == 0 && !NEVER_ANSWERED.contains(packet)) {
        report.differs(packet.to_string(), "Java throws each time, so nothing is compared".to_string());
    }
    report.finish();
}

/// It has no tag if Geyser doesn't know the lodestone, which Java fails to write
const NEVER_ANSWERED: [&str; 1] = ["PositionTrackingDBClientRequestPacket"];

/// Which value of an entity a packet changes
fn describe(way: &str, packet: &RawPacket) -> String {
    if way != ">" {
        return String::new();
    }
    let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap();
    let data = &mut packet.data.clone();
    if registry.get_clientbound_id::<ClientboundSetEntityDataPacket>() == Some(packet.id) {
        let packet = ClientboundSetEntityDataPacket::deserialize(data).unwrap();
        return packet.metadata.first().map(|entry| format!("value {}", entry.id)).unwrap_or_default();
    }
    if registry.get_clientbound_id::<ClientboundEntityEventPacket>() == Some(packet.id) {
        return format!("event {}", packet.data[4]);
    }
    if registry.get_clientbound_id::<ClientboundLevelEventPacket>() == Some(packet.id) {
        return format!("event {}", ClientboundLevelEventPacket::deserialize(data).unwrap().event_id);
    }
    String::new()
}

#[tokio::test(start_paused = true)]
async fn entities() {
    scenes("entities").await;
}

#[tokio::test(start_paused = true)]
async fn packets() {
    scenes("packets").await;
}

#[tokio::test(start_paused = true)]
async fn client() {
    scenes("client").await;
}

#[tokio::test(start_paused = true)]
async fn world() {
    scenes("world").await;
}

#[tokio::test(start_paused = true)]
async fn mixed() {
    scenes("mixed").await;
}

#[tokio::test(start_paused = true)]
async fn stories() {
    scenes("stories").await;
}

#[tokio::test(start_paused = true)]
async fn effects() {
    scenes("effects").await;
}

#[tokio::test]
async fn blocks() {
    crate::registry::Registries::load();
    let boxes = |boxes: &[BoundingBox]| {
        let numbers = |it: &BoundingBox| {
            let numbers = [it.middle_x(), it.middle_y(), it.middle_z(), it.size_x(), it.size_y(), it.size_z()];
            numbers.map(|number| format!("{:x}", number.to_bits())).join(",")
        };
        boxes.iter().map(numbers).collect::<Vec<_>>().join(" ")
    };
    let name = |state: i32| BlockState::from_java_id(state).identifier().unwrap_or("?");
    let mut report = Report::new("blocks");
    for line in read("blocks").lines() {
        let [question, state, java] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("{line}") };
        let state = state.parse().unwrap();
        let rust = match question {
            "collision" => BlockRegistries::get_collision(state)
                .map_or_else(|| "none".to_string(), |it| boxes(it.bounding_boxes())),
            "outline" => boxes(&crate::registry::loader::block_boxes::outline(state)),
            "waterlogged" => is_waterlogged(state).to_string(),
            "interactive" => {
                let [always, may_build] = [BlockRegistries::interactive(), BlockRegistries::interactive_may_build()];
                format!("{} {}", always.get().unwrap().contains(&state), may_build.get().unwrap().contains(&state))
            }
            version => {
                BlockRegistries::get_mappings(version.parse().unwrap()).unwrap().get_bedrock_block_id(state).to_string()
            }
        };
        report.compare(format!("{question} {}", name(state)), &format!("state {state}"), java, &rust);
    }
    report.finish();
}

#[tokio::test]
async fn slots() {
    // `ShulkerBox` and `SHULKER_BOX` are the same name, and we left out the end of `DISC_PRESS_DYE_CONTAINER`
    let plain = |name: &str| {
        let name = name.replace('_', "").to_uppercase().replace("CRAFTERBLOCKCONTAINER", "CRAFTER");
        match name.strip_suffix("CONTAINER") {
            Some(short) if short.starts_with("DISCPRESS") || short.starts_with("RECIPE") => short.to_string(),
            _ => name,
        }
    };
    let translators = init_registry();
    let mut report = Report::new("slots");
    for line in read("slots").lines() {
        let [side, window, container, slot, java] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("{line}") };
        if java.starts_with("throws") {
            report.skipped += 1;
            continue;
        }
        let kind = ContainerType::VALUES.iter().find(|it| {
            let name = plain(&format!("{it:?}"));
            name == plain(window) || format!("{name}TABLE") == plain(window)
        });
        let translator =
            kind.and_then(|kind| translators.get(*kind)).unwrap_or_else(|| panic!("no translator for {window}"));
        let slot: i32 = slot.parse().unwrap();
        let rust = if side == "java" {
            let bedrock = translator.java_slot_to_bedrock_container(slot);
            let (container, kind) = (format!("{:?}", bedrock.container), format!("{:?}", translator.slot_type(slot)));
            format!("{} {} {} {}", translator.java_slot_to_bedrock(slot), plain(&container), bedrock.slot, plain(&kind))
        } else {
            let container = ContainerSlotType::ALL.iter().find(|it| plain(&format!("{it:?}")) == plain(container));
            let container = *container.unwrap_or_else(|| panic!("no container {line}"));
            // One answer for each slot from 0 on
            for (slot, java) in java.split(' ').enumerate().filter(|(_, java)| *java != "!") {
                let rust = answer(|| translator.bedrock_slot_to_java(container, slot as i32).to_string());
                report.compare(format!("{side} {window} {container:?}"), &format!("slot {slot}"), java, &rust);
            }
            continue;
        };
        report.compare(format!("{side} {window} {container}"), &format!("slot {slot}"), &plain(java), &rust);
    }
    report.finish();
}

/// A known difference hides nothing but itself.
#[test]
fn everything_but_the_known_part_has_to_be_equal() {
    let answer = |packets: &[&str]| Answer {
        to_client: packets.iter().map(ToString::to_string).collect(),
        to_server: Vec::new(),
    };
    let known = |what: &str| Known {
        group: String::new(),
        what: what.split(',').map(str::to_string).collect(),
        stored: String::new(),
        reason: String::new(),
        count: 0,
        checksum: flate2::Crc::new(),
    };
    let java = answer(&["Add { id: 1, item: { nbt: [1, 2], net_id: 0 }, name: \"a\" }", "Move { id: 1 }"]);
    let other_nbt = answer(&["Add { id: 1, item: { nbt: [], net_id: 0 }, name: \"a\" }", "Move { id: 1 }"]);
    let other_id = answer(&["Add { id: 1, item: { nbt: [], net_id: 1 }, name: \"a\" }", "Move { id: 1 }"]);
    assert!(known("Add.nbt").explains(&java, &other_nbt));
    assert!(!known("Add.nbt").explains(&java, &other_id));
    assert!(known("Add.item").explains(&java, &other_id));
    assert!(!known("Move.nbt").explains(&java, &other_nbt));
    // The first field, and one whose name only ends like it
    let first = answer(&["Add {id: 1, net_id: 0}"]);
    assert!(known("Add.id").explains(&first, &answer(&["Add {id: 2, net_id: 0}"])));
    assert!(!known("Add.id").explains(&first, &answer(&["Add {id: 1, net_id: 1}"])));
    assert!(known("Move").explains(&java, &answer(&[java.to_client[0].as_str()])));
    assert!(!known("").explains(&java, &answer(&[])));

    let mut known = known("Add.nbt");
    known.stored = known.found();
    let report =
        |known| Report { topic: "test", compared: 1, skipped: 0, differences: BTreeMap::new(), known: vec![known] };
    report(known).finish();
    // It is not enough that something differs in a place that is known
    let mut other = report(Known { group: "a".to_string(), ..self::known("packets").remove(0) });
    other.known[0].what = vec!["Add.nbt".to_string()];
    other.compare_answers("a".to_string(), &java, &other_nbt, String::new());
    assert!(other.differences.is_empty());
    assert_eq!(1, other.known[0].count);
    let before = other.known[0].found();
    other.compare_answers(
        "a".to_string(),
        &java,
        &answer(&["Add { id: 1, item: { nbt: [3], net_id: 0 }, name: \"a\" }", "Move { id: 1 }"]),
        String::new(),
    );
    assert_ne!(before, other.known[0].found());
    other.compare_answers("ab".to_string(), &java, &other_nbt, String::new());
    assert_eq!(1, other.differences.len());
}

/// Types of packets that Geyser does something about, but whose answer isn't in what we compare
fn types_without_answer() -> BTreeSet<String> {
    let registries = read("registries");
    let translated = |name: &str| {
        let packets = registries.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix('\t'));
        packets.unwrap().split(' ').map(str::to_string).collect::<Vec<_>>()
    };
    let mut left: BTreeSet<_> =
        ["packets of the server", "packets of the client"].into_iter().flat_map(translated).collect();
    for topic in ["packets", "client", "world", "mixed", "stories", "entities", "effects"] {
        let answers = read(topic);
        let mut asked = None;
        for line in answers.lines() {
            let mut fields = line.split('\t');
            match fields.next().unwrap() {
                ">" | "^" | "#" => asked = fields.nth(1),
                // It may throw after it sent something
                "<" | "v" => {
                    if let Some(name) = asked.take() {
                        left.remove(name);
                    }
                }
                _ => asked = None,
            }
        }
    }
    left
}

/// A type that never has an answer isn't compared, however often it is in the questions. That was so for the chat and
/// for the scoreboard, and nobody saw it.
#[test]
fn every_type_of_packet_has_an_answer_or_a_reason() {
    let file = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/oracle/silent.tsv")).unwrap();
    let reasons = file.lines().skip(1).map(|line| line.split_once('\t').unwrap().0.to_string()).collect();
    let left = types_without_answer();
    let news: Vec<_> = left.difference(&reasons).collect();
    assert!(news.is_empty(), "nothing compares what these do: {news:?}");
    let old: Vec<_> = reasons.difference(&left).collect();
    assert!(old.is_empty(), "these have an answer, or Geyser ignores them: {old:?}");
}

/// The stored answers are those of the Java build that `tools/java-oracle` names, and that is what we port.
#[test]
fn the_answers_are_from_the_geyser_that_we_port() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let json = |file: &str| -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(root.join("../../tools").join(file)).unwrap()).unwrap()
    };
    let commit = std::fs::read_to_string(root.join("tests/oracle/geyser-commit")).unwrap();
    assert_eq!(json("java-oracle/geyser.json")["commit"], commit.trim());
    assert_eq!(json("port-analyzer/data/target.json")["geyser"], commit.trim());
}

#[test]
fn a_difference_in_the_formats_of_a_text_is_seen() {
    // Again after the line break, twice, and with a code that nobody has
    assert_eq!(formatted("§la b\\n§lc"), formatted("§la b\\n§l§l§äc"));
    assert_ne!(formatted("§la b\\n§lc"), formatted("§la b\\nc"));
    assert_ne!(formatted("§ca"), formatted("§da"));
    assert_eq!(formatted("§l§ca"), formatted("§ca"));
}
