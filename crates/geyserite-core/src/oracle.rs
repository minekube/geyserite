//! Compares our answers with those of the Java Geyser's own classes
//!
//! `tools/java-oracle` asks Java, and its README tells how to do that again. Each line of a file has a question and
//! what Java says. Without `ORACLE_ANSWERS`, which names a directory with new answers, the stored ones are read.
//! `ORACLE_REPORT` names a directory that gets a file with everything that differs.

use std::collections::BTreeMap;
use std::io::Read;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bedrock_protocol_rs::codec::packet_name;
use bedrock_protocol_rs::types::{ContainerSlotType, VarIntRead};
use bedrock_protocol_rs::Connection;
use bytes::Bytes;
use geyserite_protocol_java::data::read_data_component_patch;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::minecraft_codec::MINECRAFT_CODEC;
use geyserite_protocol_java::packets::clientbound::{ClientboundEntityEventPacket, ClientboundLevelEventPacket, ClientboundSetEntityDataPacket, ClientboundSystemChatPacket, ContainerType};
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::state::ProtocolState;
use nbtx::Value;

use crate::inventory::GeyserItemStack;
use crate::level::block::block_state_values::is_waterlogged;
use crate::level::block::BlockState;
use crate::level::physics::BoundingBox;
use crate::network::handler::{PacketHandler, PacketResult};
use crate::network::java_handler::JavaPacketHandler;
use crate::registry::java::JavaRegistries;
use crate::registry::BlockRegistries;
use crate::session::GeyserSession;
use crate::translator::inventory::init_registry;
use crate::translator::item::ItemTranslator;
use crate::translator::text;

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

/// A difference that somebody looked at: the start of its group, and why it is there
struct Known {
    group: String,
    reason: String,
}

/// Reads `tests/oracle/known.tsv`, where each line has a topic, the start of a group, the Java class, and the reason
fn known(topic: &str) -> Vec<Known> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/oracle/known.tsv");
    std::fs::read_to_string(file)
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .filter(|fields| fields[0] == topic)
        .map(|fields| Known { group: fields[1].to_string(), reason: fields[3].to_string() })
        .collect()
}

/// Collects what differs. The shortest question of each group says the most.
struct Report {
    topic: &'static str,
    compared: usize,
    groups: BTreeMap<String, (usize, String)>,
    known: Vec<Known>,
}

impl Report {
    fn new(topic: &'static str) -> Self {
        Self { topic, compared: 0, groups: BTreeMap::new(), known: known(topic) }
    }

    fn compare(&mut self, group: impl Into<String>, question: &str, java: &str, rust: &str) {
        self.compared += 1;
        if java != rust {
            self.differs(group.into(), format!("{question}\n    Java {java}\n    Rust {rust}"));
        }
    }

    fn differs(&mut self, group: String, example: String) {
        let (count, shortest) = self.groups.entry(group).or_insert_with(|| (0, example.clone()));
        *count += 1;
        if example.len() < shortest.len() {
            *shortest = example;
        }
    }

    #[track_caller]
    fn finish(self) {
        let known = |group: &str| self.known.iter().find(|it| group.starts_with(&it.group));
        let (mut differences, mut known_ones) = (Vec::new(), Vec::new());
        for (group, (count, example)) in &self.groups {
            match known(group) {
                Some(Known { reason, .. }) => known_ones.push(format!("known: {group} x{count}: {reason}\n    {example}\n")),
                None => differences.push(format!("{group} x{count}: {example}\n")),
            }
        }
        let summary = format!(
            "{}: {} compared, {} kinds of differences, {} known ones\n",
            self.topic, self.compared, differences.len(), known_ones.len()
        );
        if let Some(directory) = std::env::var_os("ORACLE_REPORT") {
            let report = summary.clone() + &differences.concat() + &known_ones.concat();
            std::fs::write(PathBuf::from(directory).join(self.topic).with_extension("txt"), report).unwrap();
        }
        assert!(self.compared > 0, "{} has no questions", self.topic);
        assert!(differences.is_empty(), "{summary}{}", differences.concat());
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

/// A tag as `Oracle.nbt` writes it
fn nbt(tag: &Value) -> String {
    fn list<T: ToString>(kind: &str, numbers: &[T]) -> String {
        format!("{kind}[{}]", numbers.iter().map(T::to_string).collect::<Vec<_>>().join(","))
    }
    match tag {
        Value::Byte(number) => format!("{number}b"),
        Value::Short(number) => format!("{number}s"),
        Value::Int(number) => format!("{number}i"),
        Value::Long(number) => format!("{number}l"),
        Value::Float(number) => format!("{:x}f", number.to_bits()),
        Value::Double(number) => format!("{:x}d", number.to_bits()),
        Value::String(text) => quote(text),
        Value::ByteArray(numbers) => list("B", &numbers.iter().map(|it| *it as i8).collect::<Vec<_>>()),
        Value::IntArray(numbers) => list("I", numbers),
        Value::LongArray(numbers) => list("L", numbers),
        Value::List(tags) => format!("[{}]", tags.iter().map(nbt).collect::<Vec<_>>().join(",")),
        Value::Compound(tags) => {
            let sorted: BTreeMap<_, _> = tags.iter().collect();
            let tags: Vec<_> = sorted.iter().map(|(key, tag)| match key.as_str() {
                // The same item has another hash after each start of Java
                "GeyserHash" => "\"GeyserHash\":hash".to_string(),
                key => format!("{}:{}", quote(key), nbt(tag)),
            }).collect();
            format!("{{{}}}", tags.join(","))
        }
    }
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
    session.sent_packets.lock().clear();
    session
}

#[tokio::test]
async fn texts() {
    let _session = session(crate::network::DEFAULT_BEDROCK_PROTOCOL).await;
    let mut report = Report::new("texts");
    for line in read("texts").lines() {
        let [question, input, java] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("{line}") };
        if java.starts_with("throws") {
            continue;
        }
        let input = hex(input);
        let (rust, shown) = match question {
            "message" | "raw" | "no-color" | "plain" => {
                // The reader of the text itself is private, and this packet has a flag after it
                let bytes: Bytes = [&input[..], &[0]].concat().into();
                let json = ClientboundSystemChatPacket::deserialize(&mut bytes.clone()).unwrap().content;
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
        report.compare(if group == "no" { question } else { group }, &shown, java, &rust);
    }
    report.finish();
}

#[tokio::test]
async fn items() {
    let mut report = Report::new("items");
    let answers = read("items");
    let mut current: Option<(&str, Arc<GeyserSession>)> = None;
    for line in answers.lines() {
        let [version, tooltips, item, count, patch, java] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("{line}") };
        if current.as_ref().is_none_or(|(before, _)| *before != version) {
            current = Some((version, session(version.parse().unwrap()).await));
        }
        if java.starts_with("throws") {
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
                mut bytes => nbt(&nbtx::from_le_bytes(&mut bytes).unwrap()),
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
        report.compare(if first.is_empty() { "plain".to_string() } else { first.join("+") }, &shown, java, &rust);
    }
    report.finish();
}

/// Java writes the entries of these in the order of a hash map
const UNORDERED: [&str; 22] = [
    "AvailableEntityIdentifiersPacket", "CreativeContentPacket",
    "StructureTemplateDataResponsePacket",
    "ItemComponentPacket", "JigsawStructureDataPacket", "SetHudPacket", "StartGamePacket", "SyncEntityPropertyPacket", "VoxelShapesPacket",
    "ItemStackResponsePacket", "AddEntityPacket", "AddItemEntityPacket", "AddPlayerPacket", "SetEntityDataPacket", "BlockEntityDataPacket", "LevelEventGenericPacket",
    "InventoryContentPacket", "InventorySlotPacket", "MobEquipmentPacket", "MobArmorEquipmentPacket", "UpdateAttributesPacket",
    "UpdateEquipPacket",
];

/// The bytes without the hash of an item, which is another one after each start of Java
fn without_hash(packet: &[u8]) -> Vec<u8> {
    const NAME: &[u8] = b"GeyserHash";
    let mut bytes = packet.to_vec();
    for at in 0..packet.len().saturating_sub(NAME.len() + 3) {
        if packet[at..].starts_with(NAME) {
            bytes[at + NAME.len()..][..4].fill(0);
        }
    }
    bytes
}

/// Where the block entities of a chunk begin. They are at its end, and only the order in them is left to a hash map.
fn block_entities(chunk: &[u8]) -> usize {
    // A compound without a name, and the type and name of its first entry
    let starts = |rest: &[u8]| match rest {
        [10, 0, 3, 1, b'x' | b'y' | b'z', ..] => true,
        [10, 0, 1..=10, length @ 2..=30, name @ ..] => name.iter().take(*length as usize).all(u8::is_ascii_alphabetic),
        _ => false,
    };
    (0..chunk.len()).find(|&at| starts(&chunk[at..])).unwrap_or(chunk.len())
}

fn sorted(bytes: &[u8]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    bytes.sort_unstable();
    bytes
}

/// Java has dots instead of numbers that are random
fn same(name: &str, java: &str, rust: &[u8]) -> bool {
    if java == "?" {
        return true;
    }
    // It has a random color, which can be the same in all runs of Java
    const GLOW: &[u8] = b"glow_particle";
    if name == "SpawnParticleEffectPacket" && java.contains(&to_hex(GLOW)) {
        return rust.windows(GLOW.len()).any(|bytes| bytes == GLOW);
    }
    let rust = without_hash(rust);
    if java.contains('.') {
        let known = java.as_bytes().chunks(2).zip(&rust).filter(|(java, _)| !java.contains(&b'.'));
        let (java_known, rust_known): (Vec<_>, Vec<_>) = known.map(|(java, rust)| (java.to_vec(), to_hex(&[*rust]).into_bytes())).unzip();
        let (mut java_sorted, mut rust_sorted) = (java_known.clone(), rust_known.clone());
        java_sorted.sort();
        rust_sorted.sort();
        return java.len() == rust.len() * 2
            && (java_known == rust_known || UNORDERED.contains(&name) && java_sorted == rust_sorted);
    }
    let java = hex(java);
    if name == "LevelChunkPacket" {
        let ((java, java_end), (rust, rust_end)) = (java.split_at(block_entities(&java)), rust.split_at(block_entities(&rust)));
        return java == rust && sorted(java_end) == sorted(rust_end);
    }
    *java == *rust || UNORDERED.contains(&name) && sorted(&java) == sorted(&rust)
}

/// Gives a session the packets of the Java server and of the client, and compares what it sends because of each.
///
/// `>` and `<` are the packets of the Java server and to Bedrock, `^` and `v` those of the client and to the Java
/// server. The order between the last two isn't compared, as they have nothing to do with each other.
async fn scenes(topic: &'static str) {
    let mut report = Report::new(topic);
    let answers = read(topic);
    let mut lines = answers.lines().peekable();
    let (mut current, mut scene, mut version) = (None, "", 0);
    let mut before = 0;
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
            }
            session.set_logged_in(true);
            let client = PacketHandler::new(session.clone());
            // Nobody asked for the resource packs
            session.sent_packets.lock().clear();
            current = Some((session, client));
            before = 0;
            continue;
        }
        let [way @ (">" | "^"), id, name, bytes] = fields[..] else { panic!("{line}") };
        let (session, client) = current.as_mut().unwrap();
        let packet = RawPacket::new(id.parse().unwrap(), hex(bytes));
        let result = answer(|| {
            if way == ">" {
                JavaPacketHandler::new(session.clone()).handle_packet(packet.clone());
                return String::new();
            }
            match futures::FutureExt::now_or_never(client.handle_packet_raw(packet.id as u32, packet.data.clone())) {
                Some(PacketResult::Handled) => String::new(),
                result => format!("{result:?}"),
            }
        });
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
        if fails {
            continue;
        }
        report.compared += 1;
        // One for each entity, in the order of a hash map
        const SYNC_ENTITY_PROPERTY: i32 = 165;
        java.sort_by_key(|(id, _, bytes)| (*id == SYNC_ENTITY_PROPERTY).then(|| sorted(&hex(bytes))));
        rust.sort_by_key(|(id, bytes)| (*id == SYNC_ENTITY_PROPERTY).then(|| sorted(bytes)));
        // Java sends some block entities twice, for example that of a flower pot
        const BLOCK_ENTITY_DATA: i32 = 56;
        let is_first = |seen: &mut Vec<Vec<u8>>, bytes: &[u8]| {
            let bytes = sorted(bytes);
            let is_first = !seen.contains(&bytes);
            seen.push(bytes);
            is_first
        };
        java.reverse();
        rust.reverse();
        let mut seen = Vec::new();
        java.retain(|(id, _, bytes)| *id != BLOCK_ENTITY_DATA || is_first(&mut seen, bytes.as_bytes()));
        let mut seen = Vec::new();
        rust.retain(|(id, bytes)| *id != BLOCK_ENTITY_DATA || is_first(&mut seen, bytes));
        java.reverse();
        rust.reverse();
        let equal = |java: &[(i32, &str, &str)], rust: &[(i32, Bytes)]| {
            java.len() == rust.len()
                && java.iter().zip(rust).all(|((id, name, java), (other, rust))| id == other && same(name, java, rust))
        };
        if result.is_empty() && equal(&java, &rust) && equal(&java_to_server, &rust_to_server) {
            continue;
        }
        let codec = bedrock_protocol_rs::codec::codec(version).unwrap();
        let show = |id: i32, bytes: &Bytes| match codec.try_decode(&mut bytes.clone(), id as u32) {
            Ok(packet) => format!("\n      {packet:?}"),
            Err(error) => format!("\n      {} {bytes:02x?} {error}", packet_name(id as u32).unwrap_or("?")),
        };
        let mut java_shown: String = java.iter().map(|(id, _, bytes)| show(*id, &hex(&bytes.replace('?', "").replace('.', "0")))).collect();
        java_shown.extend(java_to_server.iter().map(|(_, name, bytes)| format!("\n      {name} {bytes}")));
        let mut rust_shown: String = rust.iter().map(|(id, bytes)| show(*id, bytes)).collect();
        rust_shown.extend(rust_to_server.iter().map(|(id, bytes)| format!("\n      {id} {}", to_hex(bytes))));
        let kind = match topic {
            "entities" | "effects" => format!("{scene} {}", describe(way, &packet)),
            "world" | "client" => format!("{scene} {name}"),
            _ => scene.to_string(),
        };
        report.differs(kind, format!("{version} after {} packets {name} {bytes} {}\n    Java {java_shown}\n    Rust {rust_shown}{result}", before - 1, describe(way, &packet)));
    }
    report.finish();
}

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

#[tokio::test]
async fn entities() {
    scenes("entities").await;
}

#[tokio::test]
async fn packets() {
    scenes("packets").await;
}

#[tokio::test]
async fn client() {
    scenes("client").await;
}

#[tokio::test]
async fn world() {
    scenes("world").await;
}

#[tokio::test]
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
            "collision" => BlockRegistries::get_collision(state).map_or_else(|| "none".to_string(), |it| boxes(it.bounding_boxes())),
            "outline" => boxes(&crate::registry::loader::block_boxes::outline(state)),
            "waterlogged" => is_waterlogged(state).to_string(),
            "interactive" => {
                let [always, may_build] = [BlockRegistries::interactive(), BlockRegistries::interactive_may_build()];
                format!("{} {}", always.get().unwrap().contains(&state), may_build.get().unwrap().contains(&state))
            }
            version => BlockRegistries::get_mappings(version.parse().unwrap()).unwrap().get_bedrock_block_id(state).to_string(),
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
            continue;
        }
        let kind = ContainerType::VALUES.iter().find(|it| {
            let name = plain(&format!("{it:?}"));
            name == plain(window) || format!("{name}TABLE") == plain(window)
        });
        let translator = kind.and_then(|kind| translators.get(*kind)).unwrap_or_else(|| panic!("no translator for {window}"));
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
