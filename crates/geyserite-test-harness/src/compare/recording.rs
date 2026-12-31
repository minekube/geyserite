use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, LazyLock};

use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::{EntityFlag, Vector3f};

use super::blocks::Blocks;
use super::entities::{rounded, Entities};
use super::{diff, Difference, Tree};
use crate::client::{Client, ClientState, Palette};

type Cells = Arc<[u32]>;

/// What a client got while something happened
pub struct Step {
    pub player: String,
    pub name: String,
    packets: Vec<(&'static str, Tree)>,
    /// All packets of the types in [`Recording::shown`]
    pub shown: Vec<(&'static str, Tree)>,
    /// What is known about all entities at the end
    entities: Tree,
    chunks: BTreeMap<(i32, i32), Vec<Chunk>>,
    /// What the server said about the commands of the step
    answers: Tree,
}

struct Chunk {
    /// The names of the blocks in it
    palette: Option<Arc<Palette>>,
    /// Without the blocks and biomes
    fields: Tree,
    sections: BTreeMap<i32, Vec<Cells>>,
    biomes: Vec<Cells>,
}

/// Everything the clients of a proxy got. What another proxy would name differently, such as the ids
/// of entities, is replaced by what it stands for.
#[derive(Default)]
pub struct Recording {
    pub steps: Vec<Step>,
    /// The types of packets that somebody wants to read, also if only their result is compared
    pub shown: Vec<String>,
    answers: Vec<(String, String)>,
    players: HashMap<String, Player>,
    /// Most sections are the same, and all of them together are too much
    cells: HashMap<Cells, Cells>,
}

/// What is known about the things a player sees
#[derive(Default)]
struct Player {
    until: usize,
    /// The names of entities by their ids
    entities: HashMap<String, String>,
    states: Entities,
    changes: Blocks,
    blocks: Option<Arc<Palette>>,
    items: HashMap<String, String>,
    /// The scores and objectives in the order in which they came, by their fields and ids
    counted: HashMap<(String, String), usize>,
}

/// A packet type of a step that is not the same
pub struct Finding {
    pub player: String,
    pub step: String,
    pub packet: &'static str,
    pub difference: Difference,
}

impl Recording {
    /// Ends a step with everything the client got since the last one, without what `is_part` declines.
    pub fn end_step(&mut self, client: &Client, name: &str, is_part: impl Fn(&dyn BedrockPacket) -> bool) {
        let state = client.state();
        let player = self.players.entry(client.name().to_owned()).or_default();
        let mut step = Step {
            player: client.name().to_owned(),
            name: name.to_owned(),
            packets: Vec::new(),
            shown: Vec::new(),
            entities: Tree::default(),
            chunks: BTreeMap::new(),
            answers: Tree::List(
                self.answers
                    .drain(..)
                    .map(|(command, answer)| Tree::Map(command, vec![("answer".to_owned(), Tree::leaf(answer))]))
                    .collect(),
            ),
        };
        for (name, packet) in state.history.iter().skip(player.until).filter(|(_, packet)| is_part(&**packet)) {
            if let Some(packet) = packet.as_any().downcast_ref::<LevelChunkPacket>() {
                // Broken ones are among the problems of the client
                if let Ok(chunk) = chunk(packet, &state, player.blocks.clone(), &mut self.cells) {
                    step.chunks.entry((packet.chunk_x, packet.chunk_z)).or_default().push(chunk);
                }
                continue;
            }
            player.meet(&**packet, &state);
            let mut tree = Tree::of(packet);
            player.count(&mut tree);
            player.name_things(&mut tree, "");
            if self.shown.iter().any(|shown| shown == name) {
                step.shown.push((*name, tree.clone()));
            }
            if player.states.take(name, &mut tree) {
                tidy(name, &mut tree);
                step.packets.push((*name, tree));
            }
        }
        keep_last_weather(&mut step.packets);
        keep_last_radius(&mut step.packets);
        keep_first_cooldown(&mut step.packets);
        player.changes.fold(&mut step.packets);
        step.entities = player.states.tree();
        player.until = state.history.len();
        self.steps.push(step);
    }

    /// If the server answers something else, it isn't the proxy that makes the difference.
    pub fn add_answer(&mut self, command: &str, answer: &str) {
        self.answers.push((command.to_owned(), answer.to_owned()));
    }

    /// Forgets a player who leaves.
    pub fn forget(&mut self, player: &str) {
        self.players.remove(player);
    }
}

fn chunk(
    packet: &LevelChunkPacket,
    state: &ClientState,
    palette: Option<Arc<Palette>>,
    known: &mut HashMap<Cells, Cells>,
) -> anyhow::Result<Chunk> {
    let contents = state.contents(packet)?;
    let mut keep = |cells: Box<[u32]>| {
        let cells = Cells::from(cells);
        known.entry(cells.clone()).or_insert(cells).clone()
    };
    let sections = contents.sections.into_iter().map(|(y, layers)| (y, layers.into_iter().map(&mut keep).collect()));
    let sections = sections.collect();
    let mut biomes: Vec<Cells> = Vec::new();
    for cells in contents.biomes {
        // An empty one is the same as the one below
        let cells = if cells.is_empty() { biomes.last().cloned().unwrap_or_default() } else { keep(cells) };
        biomes.push(cells);
    }
    let nbt = contents.block_entities.into_iter().map(|it| Tree::nbt(&nbtx::Value::Compound(it.into_map()))).collect();
    let mut fields = Tree::of(&LevelChunkPacket { data: Vec::new(), ..packet.clone() });
    if let Tree::Map(_, fields) = &mut fields {
        fields.push(("block_entities".to_owned(), Tree::List(nbt)));
    }
    Ok(Chunk { palette, fields, sections, biomes })
}

/// Rain and thunder become stronger and weaker with every tick, so only what became of them counts.
fn keep_last_weather(packets: &mut Vec<(&'static str, Tree)>) {
    use level_events::{START_RAIN, START_THUNDER, STOP_RAIN, STOP_THUNDER};
    let mut seen = [false; 2];
    let mut kept: Vec<_> = std::mem::take(packets).into_iter().rev().collect();
    kept.retain_mut(|(name, tree)| {
        let event = tree.get("event_type").and_then(Tree::as_leaf).and_then(|it| it.parse().ok());
        let kind = match event {
            Some(START_RAIN | STOP_RAIN) if *name == "LevelEvent" => 0,
            Some(START_THUNDER | STOP_THUNDER) if *name == "LevelEvent" => 1,
            _ => return true,
        };
        tree.get_mut("data").map(std::mem::take);
        !std::mem::replace(&mut seen[kind], true)
    });
    kept.reverse();
    *packets = kept;
}

/// The bar that shows how long an attack has to wait is a text for each tick.
fn keep_first_cooldown(packets: &mut Vec<(&'static str, Tree)>) {
    const COOLDOWN: &str = "\"geyseropt:cooldown:";
    let mut is_first = true;
    packets.retain_mut(|(name, tree)| match tree.get_mut("message") {
        Some(Tree::Leaf(text)) if *name == "Text" && text.starts_with(COOLDOWN) => {
            *text = COOLDOWN.to_owned();
            std::mem::take(&mut is_first)
        }
        _ => true,
    });
}

impl Player {
    /// Takes note of the things a packet introduces.
    fn meet(&mut self, packet: &dyn BedrockPacket, state: &ClientState) {
        let any = packet.as_any();
        let mut entity = |unique: i64, runtime: u64, name: String| {
            for id in [unique.to_string(), runtime.to_string()] {
                self.entities.insert(id, format!("<{name}>"));
            }
        };
        let at = |identifier: &str, at: Vector3f| format!("{identifier} at {:.1} {:.1} {:.1}", at.x, at.y, at.z);
        let tuple = |(x, y, z): (f32, f32, f32)| Vector3f::new(x, y, z);
        if let Some(packet) = any.downcast_ref::<StartGamePacket>() {
            entity(packet.unique_entity_id, packet.runtime_entity_id, "the player".to_owned());
            self.blocks = state.palette.clone().map(Arc::new);
        } else if let Some(packet) = any.downcast_ref::<AddEntityPacket>() {
            entity(packet.unique_entity_id, packet.runtime_entity_id, at(&packet.identifier, tuple(packet.position)));
        } else if let Some(packet) = any.downcast_ref::<AddPlayerPacket>() {
            entity(packet.abilities.unique_entity_id, packet.runtime_entity_id, packet.username.clone());
        } else if let Some(packet) = any.downcast_ref::<AddItemEntityPacket>() {
            // The server throws them to a random place in the block
            let name = format!("item {}", state.item_name(&packet.item_in_hand));
            let (x, y, z) = packet.position;
            entity(
                packet.unique_entity_id,
                packet.runtime_entity_id,
                at(&name, tuple((x.floor(), y.floor(), z.floor()))),
            );
        } else if let Some(packet) = any.downcast_ref::<AddPaintingPacket>() {
            entity(packet.unique_entity_id, packet.runtime_entity_id, at("painting", packet.position));
        } else if let Some(packet) = any.downcast_ref::<ItemComponentPacket>() {
            let names = packet.items.iter().map(|it| (it.runtime_id.to_string(), it.identifier.clone()));
            self.items.extend(names);
        }
    }

    /// The ids of scores and objectives count up, also for those that no client ever gets.
    fn count(&mut self, tree: &mut Tree) {
        match tree {
            Tree::Map(_, fields) => {
                for (field, value) in fields {
                    match value {
                        Tree::Leaf(id) if matches!(&**field, "scoreboard_id" | "objective_id") => {
                            let next = self.counted.len();
                            *id = self.counted.entry((field.clone(), std::mem::take(id))).or_insert(next).to_string();
                        }
                        value => self.count(value),
                    }
                }
            }
            Tree::List(values) => values.iter_mut().for_each(|value| self.count(value)),
            Tree::Leaf(_) => {}
        }
    }

    /// Replaces numbers that only this session knows.
    fn name_things(&self, tree: &mut Tree, field: &str) {
        let is_entity = field.contains("entity") && field.contains("id");
        match tree {
            Tree::Leaf(value) => {
                let name = if is_entity {
                    let known = |id: &str| self.entities.get(id).cloned();
                    known(value).or_else(|| (!matches!(&**value, "0" | "-1")).then(|| "<unknown>".to_owned()))
                } else if field.ends_with("block_runtime_id")
                    || matches!(field, "definition_runtime_id" | "changed_block")
                {
                    value.parse().ok().and_then(|id| Some(self.blocks.as_ref()?.describe(id)))
                } else {
                    // Those who can open a vault
                    let long = (field == "connected_players").then(|| value.strip_suffix(" long")).flatten();
                    long.and_then(|id| self.entities.get(id).cloned())
                };
                if let Some(name) = name {
                    *value = name;
                }
            }
            Tree::List(values) => values.iter_mut().for_each(|value| self.name_things(value, field)),
            Tree::Map(name, fields) => {
                match &**name {
                    "SubChunkBlockChangeEntry" => {
                        for (_, block) in fields.iter_mut().filter(|(field, _)| field == "runtime_id") {
                            self.name_things(block, "changed_block");
                        }
                        return;
                    }
                    "ItemData" => {
                        for (_, id) in fields.iter_mut().filter(|(field, _)| field == "runtime_id") {
                            if let Some(item) = id.as_leaf().and_then(|id| self.items.get(id)) {
                                *id = Tree::leaf(item);
                            }
                        }
                    }
                    // The shapes of Geyser have the id of the entity they are for
                    "DebugShape" => {
                        for (_, id) in fields.iter_mut().filter(|(field, _)| field == "id") {
                            self.name_things(id, "entity_id");
                        }
                    }
                    "EntityLinkData" => {
                        for (_, id) in fields.iter_mut().filter(|(field, _)| matches!(&**field, "from" | "to")) {
                            self.name_things(id, "entity_id");
                        }
                    }
                    "EntityDataMap" => return self.name_metadata(fields),
                    _ => {}
                }
                fields.iter_mut().for_each(|(field, value)| self.name_things(value, field));
            }
        }
    }

    fn name_metadata(&self, fields: &mut [(String, Tree)]) {
        for (field, value) in fields {
            if field == "flags" {
                let bits = |field: &str| {
                    value.get(field).and_then(Tree::as_leaf).and_then(|it| it.parse::<u128>().ok()).unwrap_or_default()
                };
                let (known, on) = (bits("known"), bits("on"));
                let known = (0..EntityFlag::COUNT.min(128)).filter(|bit| known >> bit & 1 == 1);
                let flags = known.filter_map(|bit| Some((EntityFlag::from_bit_index(bit)?, on >> bit & 1 == 1)));
                *value = Tree::Map(
                    String::new(),
                    flags.map(|(flag, is_on)| (format!("{flag:?}"), Tree::leaf(is_on))).collect(),
                );
            } else if let Tree::Map(_, entries) = value {
                for (id, value) in entries {
                    if let Some(name) = id.parse().ok().and_then(|id: u32| METADATA.get(&id)) {
                        *id = (*name).to_owned();
                    }
                    // Only ids of entities are that long, except for these two
                    let is_number = matches!(&**id, "VISIBLE_MOB_EFFECTS" | "WITHER_SKULL_DANGEROUS");
                    if let Tree::Map(kind, value) = value {
                        if kind == "Long" && !is_number {
                            value.iter_mut().for_each(|(_, value)| self.name_things(value, "entity_id"));
                        }
                    }
                }
            }
        }
    }
}

/// The names of the metadata, which only the source code has
static METADATA: LazyLock<HashMap<u32, &'static str>> = LazyLock::new(|| {
    let source = include_str!("../../../bedrock-protocol-rs/src/types/entity_data.rs");
    let ids = source.lines().filter_map(|line| line.trim().strip_prefix("pub const ")?.split_once(": u32 = "));
    ids.filter_map(|(name, id)| Some((id.trim_end_matches(';').parse().ok()?, name))).collect()
});

/// Brings what the Java Geyser takes out of hash maps into the same order, and what is only a number
/// for something else into a form that does not change with everything before it.
fn tidy(packet: &str, tree: &mut Tree) {
    let list = |tree: &mut Tree, field: &str| match tree.get_mut(field) {
        Some(Tree::List(values)) => std::mem::take(values),
        _ => Vec::new(),
    };
    let (field, sorted) = match packet {
        "AvailableCommands" => ("commands", sorted_commands(list(tree, "commands"))),
        "ItemComponent" => ("items", sorted_by_name(list(tree, "items"))),
        "CraftingData" => {
            let sorted = sorted_recipes(list(tree, "crafting_data"));
            if let Some(recipes) = tree.get_mut("crafting_data") {
                *recipes = Tree::List(sorted);
            }
            ("potion_mix_data", sorted_by_name(list(tree, "potion_mix_data")))
        }
        "ModalFormRequest" => {
            let Some(data) = tree.get_mut("form_data") else { return };
            let json = data.as_leaf().and_then(|json| serde_json::from_str::<String>(json).ok());
            let Some(form) = json.and_then(|json| serde_json::from_str(&json).ok()) else { return };
            *data = Tree::json(&form);
            // What a player did so far is more for the second proxy
            let is_statistics = data.to_string().contains("textures/gui/newgui/undo");
            if let (true, Some(Tree::Leaf(content))) = (is_statistics, data.get_mut("content")) {
                content.retain(|character| !character.is_ascii_digit());
            }
            return;
        }
        "SpawnParticleEffect" => {
            let identifier = tree.get("identifier").and_then(Tree::as_leaf).unwrap_or_default().to_owned();
            if let Some(Tree::Leaf(json)) = tree.get_mut("molang_variables_json") {
                if is_random_color(&identifier, json) {
                    // The same color at another place would look like another order
                    *json = "one of its colors".to_owned();
                }
                // It is JSON, which the Java Geyser writes with spaces
                json.retain(|character| character != ' ');
            }
            return;
        }
        "DebugDrawer" => {
            let mut shapes = list(tree, "shapes");
            for shape in &mut shapes {
                for field in ["rotation", "scale"] {
                    if let Some(value) = shape.get_mut(field) {
                        *value = rounded(value);
                    }
                }
            }
            ("shapes", shapes)
        }
        "AddItemEntity" => {
            // Both are random, and the name says in which block it is
            for field in ["position", "motion"] {
                tree.get_mut(field).map(std::mem::take);
            }
            return;
        }
        "SetHud" => ("elements", sorted_by_name(list(tree, "elements"))),
        "SetTime" => {
            // How many days passed depends on how long the server runs
            if let Some(Tree::Leaf(time)) = tree.get_mut("time") {
                if let Ok(number) = time.parse::<i32>() {
                    *time = number.rem_euclid(24000).to_string();
                }
            }
            return;
        }
        "BiomeDefinitionList" => {
            // The same as bytes
            tree.get_mut("biomes_data").map(std::mem::take);
            let Some(biomes) = tree.get_mut("biomes") else { return };
            let sorted = sorted_by_name(list(biomes, "definitions"));
            if let Some(definitions) = biomes.get_mut("definitions") {
                *definitions = Tree::List(sorted);
            }
            return;
        }
        "CreativeContent" => {
            let mut contents = list(tree, "contents");
            for (index, item) in (1..).zip(contents.iter_mut()) {
                // They count up, so one more or less changes all that follow
                if item.get("net_id").and_then(Tree::as_leaf) == Some(&*format!("{index}")) {
                    item.get_mut("net_id").map(std::mem::take);
                }
            }
            ("contents", contents)
        }
        _ => return,
    };
    if let Some(field) = tree.get_mut(field) {
        *field = Tree::List(sorted);
    }
}

/// Whether a particle has one of the colors that `particles.json` lets both proxies choose from. Other particles
/// have the same effect with a color that is always the same.
fn is_random_color(identifier: &str, molang: &str) -> bool {
    let colors: [u32; 2] = match identifier.trim_matches('"') {
        "minecraft:glow_particle" => [10_092_492, 1_336_934],
        "minecraft:wax_particle" => [4_821_890, 7_193_758],
        _ => return false,
    };
    let json = serde_json::from_str::<String>(molang).ok();
    let Some(variables) = json.and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok()) else {
        return false;
    };
    let part = |at: usize| variables[0]["value"]["value"][at]["value"]["value"].as_f64();
    let color = (0..3).try_fold(0, |color, at| Some(color << 8 | (part(at)? * 255.0).round() as u32));
    color.is_some_and(|color| colors.contains(&color))
}

/// The server begins with a small view distance until it knows what the client wants, and tells it once more or less
/// often depending on when it hears of that. Only the last one counts.
fn keep_last_radius(packets: &mut Vec<(&'static str, Tree)>) {
    let is_radius = |(name, _): &(&str, Tree)| *name == "ChunkRadiusUpdated";
    let last = packets.iter().rposition(is_radius);
    let mut at = 0;
    packets.retain(|packet| {
        at += 1;
        !is_radius(packet) || Some(at - 1) == last
    });
}

fn sorted_by_name(mut values: Vec<Tree>) -> Vec<Tree> {
    values.sort_by_cached_key(Tree::to_string);
    values
}

fn sorted_recipes(mut recipes: Vec<Tree>) -> Vec<Tree> {
    for recipe in &mut recipes {
        let is = |field: &str, value: &str| recipe.get(field).and_then(Tree::as_leaf).is_some_and(|it| it == value);
        let (is_multi, is_stonecutter) =
            (is("recipe_type", "Multi"), is("tag", "\"stonecutter\"") || is("tag", "stonecutter"));
        // The others have a random one
        if !is_multi {
            recipe.get_mut("uuid").map(std::mem::take);
        }
        // They count up in the order of a hash map
        if is_stonecutter {
            recipe.get_mut("net_id").map(std::mem::take);
        }
    }
    let mut variants: BTreeMap<String, Vec<Tree>> = BTreeMap::new();
    for recipe in recipes {
        let id = recipe.get("recipe_id").map(Tree::to_string).unwrap_or_default();
        let id = id.rsplit_once('_').map_or(&*id, |(id, _)| id).to_owned();
        variants.entry(id).or_default().push(recipe);
    }
    variants.into_values().flat_map(sorted_variants).collect()
}

/// A recipe has one variant for each item that can be used. The items come out of a hash set.
fn sorted_variants(mut variants: Vec<Tree>) -> Vec<Tree> {
    const IDS: [&str; 2] = ["recipe_id", "net_id"];
    let ids = variants.iter_mut().map(|recipe| IDS.map(|field| recipe.get_mut(field).map(std::mem::take)));
    let mut ids: Vec<_> = ids.collect();
    ids.sort_by_cached_key(|ids| ids.each_ref().map(|id| id.as_ref().map(Tree::to_string)));
    let mut variants = sorted_by_name(variants);
    for (recipe, ids) in variants.iter_mut().zip(ids) {
        for (field, id) in IDS.into_iter().zip(ids) {
            if let (Some(field), Some(id)) = (recipe.get_mut(field), id) {
                *field = id;
            }
        }
    }
    variants
}

fn sorted_commands(mut commands: Vec<Tree>) -> Vec<Tree> {
    for command in &mut commands {
        // Any of the aliases can be the name
        let names = match command.get("aliases").and_then(|it| it.get("values")) {
            Some(Tree::Map(_, names)) => names.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>().join(" "),
            _ => String::new(),
        };
        if let Some(name) = command.get_mut("name") {
            *name = Tree::Leaf(names);
        }
        command.get_mut("aliases").and_then(|it| it.get_mut("name")).map(std::mem::take);
    }
    sorted_by_name(commands)
}

/// Packets about things that do not depend on each other: entities come in the order in which the
/// server sends its chunks, for example
const UNORDERED: [&str; 5] = ["AddEntity", "AddItemEntity", "RemoveEntity", "SyncEntityProperty", "ToastRequest"];

/// Compares the steps of two recordings of the same scenario. The order of packets of different types
/// does not count.
pub fn compare_steps(java: &Recording, rust: &Recording) -> Vec<Finding> {
    let mut findings = Vec::new();
    // An entity that differs still does so in the next step
    let mut differed: HashMap<&str, HashSet<Difference>> = HashMap::new();
    // Whoever fails before the first step may have others
    let is_same = |(java, rust): &(&Step, &Step)| (&java.player, &java.name) == (&rust.player, &rust.name);
    for (java, rust) in java.steps.iter().zip(&rust.steps).take_while(is_same) {
        let mut add = |packet: &'static str, differences: Vec<Difference>| {
            findings.extend(differences.into_iter().map(|difference| Finding {
                player: java.player.clone(),
                step: java.name.clone(),
                packet,
                difference,
            }));
        };
        add("the answer to a command", diff("", &java.answers, &rust.answers));
        let types: BTreeSet<&str> = java.packets.iter().chain(&rust.packets).map(|(name, _)| *name).collect();
        for packet in types {
            let of = |step: &Step| {
                let packets =
                    step.packets.iter().filter(|(name, _)| *name == packet).map(|(_, tree)| tree.clone()).collect();
                Tree::List(if UNORDERED.contains(&packet) { sorted_by_name(packets) } else { packets })
            };
            add(packet, diff("", &of(java), &of(rust)));
        }
        let entities = diff("", &java.entities, &rust.entities);
        let before = differed.insert(&java.player, entities.iter().cloned().collect()).unwrap_or_default();
        add("Entity", entities.into_iter().filter(|it| !before.contains(it)).collect());
        add("LevelChunk", compare_chunks(&java.chunks, &rust.chunks));
    }
    findings
}

type Chunks = BTreeMap<(i32, i32), Vec<Chunk>>;

fn compare_chunks(java: &Chunks, rust: &Chunks) -> Vec<Difference> {
    let mut differences = Vec::new();
    let mut different = |path: String, java: String, rust: String| {
        differences.push(Difference { path, java: Some(java), rust: Some(rust) });
    };
    let mut fields = Vec::new();
    for place in java.keys().chain(rust.keys()).collect::<BTreeSet<_>>() {
        let (x, z) = place;
        let (java, rust) = (java.get(place), rust.get(place));
        // A chunk can be sent more than once, depending on how fast it is loaded
        let (Some(java), Some(rust)) = (java.and_then(|it| it.last()), rust.and_then(|it| it.last())) else {
            let is_there = |chunk: Option<&Vec<Chunk>>| chunk.is_some().to_string();
            different(format!("[{x} {z}].sent"), is_there(java), is_there(rust));
            continue;
        };
        fields.extend(diff(&format!("[{x} {z}]"), &java.fields, &rust.fields));
        let (java_palette, rust_palette) = (&java.palette, &rust.palette);
        let nothing = Vec::new();
        for y in java.sections.keys().chain(rust.sections.keys()).collect::<BTreeSet<_>>() {
            let layers = |chunk: &'_ Chunk| chunk.sections.get(y).unwrap_or(&nothing).clone();
            let (java, rust) = (layers(java), layers(rust));
            for layer in 0..java.len().max(rust.len()) {
                compare_cells(java.get(layer), rust.get(layer), |cell, java, rust| {
                    let [at_x, at_y, at_z] = [(cell >> 8) as i32, (cell & 15) as i32, (cell >> 4 & 15) as i32];
                    let at = [(x << 4) + at_x, (y << 4) + at_y, (z << 4) + at_z];
                    // A layer that was not sent is empty
                    let name = |id: Option<u32>, palette: &Option<Arc<Palette>>| {
                        id.and_then(|id| Some(palette.as_ref()?.describe(id))).unwrap_or("minecraft:air[]".to_owned())
                    };
                    let (java, rust) = (name(java, java_palette), name(rust, rust_palette));
                    if java != rust {
                        different(format!(".blocks.{layer}[{} {} {}]", at[0], at[1], at[2]), java, rust);
                    }
                });
            }
        }
        for (index, (java, rust)) in java.biomes.iter().zip(&rust.biomes).enumerate() {
            compare_cells(Some(java), Some(rust), |cell, java, rust| {
                let name = |id: Option<u32>| id.map_or("nothing".to_owned(), |id| id.to_string());
                different(format!(".biomes[{x} {z} section {index} cell {cell}]"), name(java), name(rust));
            });
        }
    }
    differences.extend(fields);
    differences
}

fn compare_cells(
    java: Option<&Cells>,
    rust: Option<&Cells>,
    mut different: impl FnMut(usize, Option<u32>, Option<u32>),
) {
    if java == rust {
        return;
    }
    let count = java.or(rust).map_or(0, |cells| cells.len());
    for cell in 0..count {
        let of = |cells: Option<&Cells>| cells.and_then(|it| it.get(cell)).copied();
        let (java, rust) = (of(java), of(rust));
        if java != rust {
            different(cell, java, rust);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn particle(identifier: &str, color: u32) -> Tree {
        let part = |name: &str, shift: u32| {
            let value = f32::from((color >> shift) as u8) / 255.0;
            format!(r#"{{"name": "{name}", "value": {{"type": "float", "value": {value}}}}}"#)
        };
        let parts = [part(".r", 16), part(".g", 8), part(".b", 0)].join(", ");
        let json =
            format!(r#"[{{"name": "variable.color", "value": {{"type": "member_array", "value": [{parts}]}}}}]"#);
        let mut tree = Tree::Map(
            "SpawnParticleEffectPacket".to_owned(),
            vec![
                ("identifier".to_owned(), Tree::leaf(format!("{identifier:?}"))),
                ("molang_variables_json".to_owned(), Tree::leaf(format!("{json:?}"))),
            ],
        );
        tidy("SpawnParticleEffect", &mut tree);
        tree
    }

    #[test]
    fn only_the_last_view_distance_counts() {
        let of = |radii: &[u32]| {
            let radius = |it: &u32| ("ChunkRadiusUpdated", Tree::leaf(it.to_string()));
            let mut packets: Vec<_> = radii.iter().map(radius).collect();
            packets.insert(1, ("SetTime", Tree::leaf("1".to_owned())));
            keep_last_radius(&mut packets);
            packets
        };
        assert_eq!(of(&[8, 5, 8, 8]), of(&[8, 5, 5, 8]));
        assert_ne!(of(&[8, 5, 8]), of(&[8, 8, 5]));
    }

    #[test]
    fn only_random_colors_are_the_same() {
        let (glow, wax) = ("minecraft:glow_particle", "minecraft:wax_particle");
        // glow and scrape
        assert_eq!(particle(glow, 10_092_492), particle(glow, 1_336_934));
        assert_eq!(particle(wax, 4_821_890), particle(wax, 7_193_758));
        // wax_on and wax_off always have the same one
        let (on, off) = (particle(wax, 15_240_212), particle(wax, 16_770_559));
        assert_ne!(on, off);
        assert_ne!(on, particle(wax, 15_240_213));
        for other in [on, off, particle(wax, 10_092_492)] {
            assert_ne!(other, particle(wax, 4_821_890));
        }
        assert_ne!(particle("minecraft:falling_dust", 4_821_890), particle("minecraft:falling_dust", 7_193_758));
    }
}
