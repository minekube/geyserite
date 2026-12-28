//! What a player and a Java server send until the player is in the world
//!
//! The registries and tags are the real ones of a vanilla server. The recipes and commands are made
//! up, but there are as many of them and they have the same shapes.

use std::path::Path;
use std::sync::{Arc, LazyLock};

use bytes::BytesMut;
use geyserite_core::auth::{ClientData, SkinAnimation, SkinData};
use geyserite_core::network::downstream::DownstreamReader;
use geyserite_core::network::{DownstreamSession, JavaConfigHandler, JavaLoginHandler};
use geyserite_core::registry::java::JavaRegistries;
use geyserite_core::session::cache::registry::RegistryDefaults;
use geyserite_core::session::GeyserSession;
use geyserite_protocol_java::data::{CommandNode, EntityType, ItemStackTemplate, ResourceKey};
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::packets::login::ClientboundLoginFinishedPacket;
use geyserite_protocol_java::{MinecraftPacket, ProtocolState, MINECRAFT_CODEC};
use nbtx::Value;
use uuid::Uuid;

use super::peer::Place;
use super::peer::START;
use super::traffic::{packet, spawn_as};

/// The recipes that every player gets for the stonecutter
const STONECUTTER_RECIPES: i32 = 382;
const ADVANCEMENTS: i32 = 60;
const COMMANDS: usize = 150;
/// How many players see each other
const GROUP: usize = 10;
const FIRST_PLAYER: i32 = 500;

fn raw<P: MinecraftPacket>(state: ProtocolState, packet: P) -> RawPacket {
    let id =
        MINECRAFT_CODEC.get_registry(state).and_then(geyserite_protocol_java::PacketRegistry::get_clientbound_id::<P>);
    let mut data = BytesMut::new();
    packet.serialize(&mut data);
    RawPacket::new(id.expect("a packet of the server"), data.freeze())
}

fn gzipped_nbt(bytes: &[u8]) -> std::collections::HashMap<String, Value> {
    let value = nbtx::from_be_bytes(&mut flate2::read::GzDecoder::new(bytes)).expect("valid NBT");
    let Value::Compound(compound) = value else { panic!("not a compound") };
    compound
}

/// The names of the entries of each registry, in the order of their ids
static REGISTRIES: LazyLock<Vec<(&str, Vec<String>)>> = LazyLock::new(|| {
    let codec = gzipped_nbt(include_bytes!("../../resources/networkCodec.nbt"));
    let names = |registry: &str| {
        let Value::Compound(registry) = &codec[registry] else { panic!("no registry") };
        let Value::List(entries) = &registry["value"] else { panic!("no entries") };
        let name = |entry: &Value| match entry {
            Value::Compound(entry) => match &entry["name"] {
                Value::String(name) => name.clone(),
                other => panic!("{other:?} is no name"),
            },
            other => panic!("{other:?} is no entry"),
        };
        entries.iter().map(name).collect()
    };
    JavaRegistries::NETWORKED.iter().map(|registry| (*registry, names(registry))).collect()
});

/// Everything up to the end of the configuration, for a client that said that it knows the vanilla data pack
pub static CONFIGURATION: LazyLock<Vec<RawPacket>> = LazyLock::new(|| configuration(None));

/// A client that doesn't know it gets the entries with their data
pub fn configuration(data: Option<&RegistryDefaults>) -> Vec<RawPacket> {
    let state = ProtocolState::Configuration;
    let mut packets =
        vec![raw(state, ClientboundUpdateEnabledFeaturesPacket { features: vec!["minecraft:vanilla".into()] })];
    for (registry, names) in REGISTRIES.iter() {
        let data = |id| data.map(|data| data.get(registry, id).expect("every entry has data").clone());
        let entries = names.iter().map(|id| RegistryEntry { id: id.clone(), data: data(id) }).collect();
        packets.push(raw(state, ClientboundRegistryDataPacket { registry_id: registry.to_string(), entries }));
    }
    let tags = gzipped_nbt(include_bytes!("../../resources/networkTags.nbt"));
    let tags = tags.into_iter().map(|(registry, tags)| {
        let Value::Compound(tags) = tags else { panic!("no tags") };
        let tags = tags.into_iter().map(|(tag, ids)| match ids {
            Value::IntArray(ids) => (ResourceKey::parse(&tag), ids),
            ids => panic!("{tag} is {ids:?}"),
        });
        (ResourceKey::parse(&registry), tags.collect())
    });
    packets.push(raw(state, ClientboundUpdateTagsPacket { tags: tags.collect() }));
    packets.push(raw(state, ClientboundFinishConfigurationPacket));
    packets
}

pub fn client_data(index: usize) -> ClientData {
    // Half of the players made a character in the game, the others chose a classic skin
    let is_persona = index % 2 == 1;
    let size = if is_persona { 256 } else { 64 };
    let pixels = |size: u32| (0..size * size * 4).map(|pixel| (pixel as usize * (index + 3) / 7) as u8).collect();
    let animation = SkinAnimation { image_data: pixels(32), image_width: 32, image_height: 32, ..Default::default() };
    ClientData {
        device_model: "SAMSUNG SM-G998B".into(),
        device_id: Uuid::new_v4().to_string(),
        game_version: "26.50".into(),
        language_code: "en_US".into(),
        server_address: "play.example.com:19132".into(),
        self_signed_id: Uuid::new_v4().to_string(),
        skin: SkinData {
            skin_id: format!("{}.CustomSkin{index}", Uuid::new_v4()),
            skin_resource_patch: r#"{"geometry":{"default":"geometry.humanoid.custom"}}"#.into(),
            skin_data: pixels(size),
            skin_image_width: size,
            skin_image_height: size,
            geometry_data: include_str!("../../resources/bedrock/geometries/geo.json").into(),
            persona_skin: is_persona,
            animations: if is_persona { vec![animation] } else { Vec::new() },
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn profile_id(index: usize) -> Uuid {
    // Not a linked account
    Uuid::from_u64_pair(0, 0x0009_0000_0000_0000 + index as u64)
}

/// The login and the configuration, through the handlers that the connection to a server uses
pub async fn log_in(
    session: &Arc<GeyserSession>,
    downstream: DownstreamSession,
    reader: &mut DownstreamReader,
    index: usize,
) {
    let name = format!("Player{index}");
    session.set_client_data(client_data(index));
    downstream.set_state_sync(ProtocolState::Login);
    let mut login = JavaLoginHandler::new(session.clone(), downstream, name.clone());
    let finished = ClientboundLoginFinishedPacket {
        profile_id: profile_id(index),
        username: name,
        properties: Vec::new(),
        session_id: Uuid::nil(),
        options: Default::default(),
    };
    login.handle_packet(raw(ProtocolState::Login, finished), reader).await;

    let configuration = Arc::new(JavaConfigHandler::new(session.clone()));
    for packet in CONFIGURATION.iter() {
        let (configuration, packet) = (configuration.clone(), packet.clone());
        session.execute_in_event_loop(move |_| configuration.handle_packet(packet.id, packet.data));
    }
    session.wait_for_event_loop().await;
}

/// The number of a dimension type
pub fn dimension(name: &str) -> i32 {
    let (_, dimensions) = REGISTRIES.iter().find(|(name, _)| *name == "minecraft:dimension_type").expect("a registry");
    dimensions.iter().position(|dimension| dimension == name).expect("a dimension") as i32
}

/// What the server sends right after the configuration, before the world
/// With `own_recipes` no two players know the same ones
pub fn game(player: usize, place: Place, recipes: i32, own_recipes: bool) -> Vec<RawPacket> {
    let worlds = ["overworld", "the_nether", "the_end"].map(|name| format!("minecraft:{name}"));
    let login = ClientboundLoginPacket {
        entity_id: 1,
        is_hardcore: false,
        world_names: worlds.to_vec(),
        max_players: 100,
        view_distance: 8,
        simulation_distance: 8,
        reduced_debug_info: false,
        enable_respawn_screen: true,
        do_limited_crafting: false,
        spawn_info: PlayerSpawnInfo {
            dimension: dimension("minecraft:overworld"),
            world_name: worlds[0].clone(),
            game_mode: GameMode::Survival,
            // A byte 0. Java 26.4 means nobody had another one by that, and ViaProxy reads it like that. Our codec writes -1 for
            // None, as MCProtocolLib does, and with that ViaProxy loses the byte after it.
            previous_gamemode: Some(GameMode::Survival),
            is_flat: false,
            last_death_pos: None,
            portal_cooldown: 0,
            sea_level: 63,
        },
        online_mode: false,
        enforces_secure_chat: false,
    };
    let mut packets = vec![
        packet(login),
        packet(stonecutter()),
        packet(commands()),
        packet(recipe_book(recipes, own_recipes.then_some(player as i32))),
        packet(player_list(player)),
        packet(advancements()),
    ];
    packets.push(packet(inventory()));
    // Spawns the player
    packets.push(packet(ClientboundPlayerPositionPacket {
        id: 1,
        position: Vec3d { x: place.position(START.0), y: START.1, z: START.2 },
        delta_movement: Vec3d { x: 0.0, y: 0.0, z: 0.0 },
        y_rot: 0.0,
        x_rot: 0.0,
        relatives: PositionFlags::new(0),
    }));
    packets.extend((1..GROUP as i32).map(|player| {
        spawn_as(
            FIRST_PLAYER + player,
            EntityType::Player,
            (place.position(f64::from(player)), 65.0, 3.0),
            other_player(player),
        )
    }));
    packets
}

fn other_player(player: i32) -> Uuid {
    Uuid::from_u128(0x5000_0000 + player as u128)
}

fn item(id: i32) -> SlotDisplayData {
    // Blocks and usual items come first
    SlotDisplayData::Item(1 + id.rem_euclid(1200))
}

fn stack(id: i32, count: i32) -> SlotDisplayData {
    SlotDisplayData::ItemStack(ItemStackTemplate {
        item_id: 1 + id.rem_euclid(1200),
        count,
        data_components: Default::default(),
    })
}

fn stonecutter() -> ClientboundUpdateRecipesPacket {
    let recipe = |index| StonecutterRecipeEntry {
        input: HolderSet::Direct(vec![1 + index / 6]),
        result: stack(300 + index, 1 + index % 2),
    };
    let sets = ["smithing_base", "smithing_template", "smithing_addition", "furnace_input", "brewing_input"];
    ClientboundUpdateRecipesPacket {
        item_sets: sets.iter().map(|set| (format!("minecraft:{set}"), (800..840).collect())).collect(),
        stonecutter_recipes: (0..STONECUTTER_RECIPES).map(recipe).collect(),
    }
}

fn recipe_book(recipes: i32, player: Option<i32>) -> ClientboundRecipeBookAddPacket {
    let planks = || SlotDisplayData::Tag(HolderSet::Tag("minecraft:planks".into()));
    let display = |id: i32| match id % 5 {
        0 | 1 => RecipeDisplayData::Shaped {
            width: 3,
            height: 3,
            ingredients: (0..9)
                .map(|slot| if slot % 3 == 1 { SlotDisplayData::Empty } else { item(id * 3 + slot / 4) })
                .collect(),
            result: stack(id * 7, 1),
            crafting_station: item(200),
        },
        2 => RecipeDisplayData::Shaped {
            width: 2,
            height: 2,
            ingredients: vec![planks(), item(id), item(id), SlotDisplayData::Empty],
            result: stack(id * 7, 3),
            crafting_station: item(200),
        },
        3 => RecipeDisplayData::Shapeless {
            ingredients: vec![item(id), item(id + 1)],
            result: stack(id * 7, 4),
            crafting_station: item(200),
        },
        _ => RecipeDisplayData::Furnace {
            ingredient: item(id),
            fuel: SlotDisplayData::AnyFuel,
            result: stack(id * 7, 1),
            crafting_station: item(201),
            duration: 200,
            experience: 0.1,
        },
    };
    let entry = |id| RecipeBookEntry {
        id,
        display: display(id),
        group: None,
        category: if id % 5 == 4 { 4 } else { 0 },
        crafting_requirements: None,
        notify: false,
        highlight: false,
    };
    // Everybody lacks another few
    let known = (0..recipes).filter(|id| player.is_none_or(|player| id % 50 != player % 50));
    ClientboundRecipeBookAddPacket { entries: known.map(entry).collect(), replace: true }
}

/// Every command has two words to choose from, and one of them takes a text
fn commands() -> ClientboundCommandsPacket {
    let mut nodes = vec![CommandNode::root()];
    for command in 0..COMMANDS {
        let index = nodes.len() as i32;
        nodes[0].child_indices.push(index);
        let node = |name: String, children: Vec<i32>| CommandNode {
            child_indices: children,
            executable: true,
            ..CommandNode::literal(&name)
        };
        nodes.push(node(format!("command{command}"), vec![index + 1, index + 2]));
        nodes.push(node("list".into(), Vec::new()));
        nodes.push(node(format!("set{command}"), vec![index + 3]));
        nodes.push(node("value".into(), Vec::new()));
    }
    ClientboundCommandsPacket { nodes, first_node_index: 0 }
}

fn skin_url(player: i32) -> String {
    format!("textures.minecraft.net/texture/player{player}")
}

/// Puts the skins where Geyser keeps those that it downloaded, because there may be no internet
pub fn save_skins(folder: &Path) {
    use md5::{Digest, Md5};

    let folder = folder.join("cache/images");
    std::fs::create_dir_all(&folder).expect("a folder for the skins");
    for player in 0..GROUP as i32 {
        let hash = Md5::digest(format!("https://{}", skin_url(player)));
        let name = uuid::Builder::from_md5_bytes(hash.into()).into_uuid();
        let color = |x: u32, y: u32| image::Rgba([x as u8, y as u8, player as u8, u8::MAX]);
        image::RgbaImage::from_fn(64, 64, color).save(folder.join(format!("{name}.png"))).expect("the skin is saved");
    }
}

/// The player and the others of the group, with skins that Mojang has signed
fn player_list(player: usize) -> ClientboundPlayerInfoUpdatePacket {
    use base64::Engine;
    use PlayerListEntryAction as Action;

    let entry = |id: Uuid, name: String, skin: i32| {
        let textures = format!(
            r#"{{"timestamp":1790000000000,"profileId":"{}","profileName":"{name}","signatureRequired":true,"textures":{{"SKIN":{{"url":"http://{}"}}}}}}"#,
            id.simple(),
            skin_url(skin),
        );
        PlayerListEntry {
            name: Some(name),
            properties: vec![GameProfileProperty {
                name: "textures".into(),
                value: base64::engine::general_purpose::STANDARD.encode(textures),
                signature: Some("A".repeat(684)),
            }],
            listed: true,
            latency: 20,
            ..PlayerListEntry::new(id)
        }
    };
    let others = (1..GROUP as i32).map(|other| entry(other_player(other), format!("Other{other}"), other));
    ClientboundPlayerInfoUpdatePacket {
        actions: Action::new(
            Action::ADD_PLAYER | Action::UPDATE_LISTED | Action::UPDATE_LATENCY | Action::UPDATE_GAME_MODE,
        ),
        entries: std::iter::once(entry(profile_id(player), format!("Player{player}"), 0)).chain(others).collect(),
    }
}

fn inventory() -> ClientboundContainerSetContentPacket {
    let item = |slot: i32| match slot % 3 {
        0 => ItemStackJava::empty(),
        _ => ItemStackJava { item_id: 1 + slot * 7, count: 1 + slot, data_components: Default::default() },
    };
    ClientboundContainerSetContentPacket {
        container_id: 0,
        state_id: 1,
        items: (0..46).map(item).collect(),
        carried_item: ItemStackJava::empty(),
    }
}

/// As many as a player sees after some hours, in the five tabs of vanilla
fn advancements() -> ClientboundUpdateAdvancementsPacket {
    const TABS: i32 = 5;
    let id = |index: i32| format!("minecraft:tab{}/advancement{index}", index % TABS);
    let advancement = |index: i32| AdvancementData {
        id: id(index),
        parent: (index >= TABS).then(|| id(index - TABS)),
        display: Some(AdvancementDisplayDataProto {
            title: format!(r#"{{"translate":"advancements.story.title{index}.title"}}"#),
            description: format!(r#"{{"translate":"advancements.story.title{index}.description"}}"#),
            icon: ItemStackTemplate { item_id: 1 + index * 9, count: 1, data_components: Default::default() },
            frame_type: index % 3,
            flags: i32::from(index < TABS),
            background: (index < TABS).then(|| "minecraft:gui/advancements/backgrounds/stone".into()),
        }),
        requirements: (0..1 + index % 4).map(|criterion| vec![format!("criterion{criterion}")]).collect(),
        sends_telemetry: true,
        x: (index / TABS) as f32,
        y: (index % TABS) as f32,
    };
    let progress = |index: i32| {
        let criterion = |criterion| CriterionProgress {
            criterion: format!("criterion{criterion}"),
            achieved: (index % 2 == 0).then_some(1_790_000_000_000),
        };
        (id(index), (0..1 + index % 4).map(criterion).collect())
    };
    ClientboundUpdateAdvancementsPacket {
        reset: true,
        advancements: (0..ADVANCEMENTS).map(advancement).collect(),
        removed: Vec::new(),
        progress: (0..ADVANCEMENTS).map(progress).collect(),
        show_advancements: false,
    }
}
