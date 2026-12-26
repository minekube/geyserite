//! What the client gets if the player changes the world, dies, or if the weather changes

use std::sync::Arc;

use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue, VarIntRead};
use bytes::Bytes;
use geyserite_api::network::message::{ByteBufMessageBuffer, HandlerState, Message};
use geyserite_api::{AuthType, BoxError, DefineNetworkChannelsState, NetworkChannel};
use geyserite_protocol_java::packets::clientbound::{
    BlockPos, ClientboundGameEventPacket, ClientboundLoginPacket, ClientboundRespawnPacket,
    ClientboundUpdateAttributesPacket, EntityAttribute, GlobalPos, PlayerSpawnInfo,
};
use geyserite_protocol_java::packets::common::GameMode;
use geyserite_protocol_java::packets::serverbound::ServerboundCustomPayloadPacket;
use nbtx::Value;

use super::update_attributes::JavaUpdateAttributesTranslator;
use super::{JavaGameEventTranslator, JavaLoginTranslator, JavaRespawnTranslator};
use crate::entity::class::{AvatarEntity, Cx, PlayerClass};
use crate::entity::{EntityFlag, Vec3f};
use crate::level::bedrock_dimension::{DEFAULT_NETHER_ID, END_ID, OVERWORLD_ID};
use crate::network::api::define_event;
use crate::registry::java::JavaRegistries;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

const OVERWORLD: i32 = 0;
const NETHER: i32 = 1;
const SECOND_OVERWORLD: i32 = 2;
const END: i32 = 3;

/// A session of a player in the overworld
async fn session() -> GeyserSession {
    let session = GeyserSession::for_test().await;
    join(&session);
    session
}

fn join(session: &GeyserSession) {
    let own_overworld = [("min_y", Value::Int(0)), ("height", Value::Int(128))];
    let own_overworld = own_overworld.map(|(key, value)| (key.to_string(), value)).into();
    session.java_registry_cache().set_for_test(&[(
        JavaRegistries::DIMENSION_TYPE.name,
        &[
            ("minecraft:overworld", None),
            ("minecraft:the_nether", None),
            ("custom:overworld", Some(Value::Compound(own_overworld))),
            ("minecraft:the_end", None),
        ],
    )]);
    let overworld = session.dimension_type_by_id(OVERWORLD).unwrap();
    session.set_dimension_type(overworld);
    session.set_world_name("minecraft:overworld".to_string());
    session.set_spawned(true);
    session.sent_packets.lock().clear();
}

fn spawn_info(dimension: i32, world_name: &str) -> PlayerSpawnInfo {
    PlayerSpawnInfo {
        dimension,
        world_name: world_name.to_string(),
        game_mode: GameMode::Survival,
        previous_gamemode: None,
        is_flat: false,
        last_death_pos: None,
        portal_cooldown: 0,
        sea_level: 63,
    }
}

fn respawn(session: &GeyserSession, spawn_info: PlayerSpawnInfo) -> Vec<(u32, Bytes)> {
    let packet = ClientboundRespawnPacket {
        spawn_info,
        keep_metadata: false,
        keep_attribute_modifiers: false,
    };
    JavaRespawnTranslator.translate(session, packet);
    sent(session)
}

/// What a server sends to a player who comes from another one
fn login_packet(spawn_info: PlayerSpawnInfo) -> ClientboundLoginPacket {
    ClientboundLoginPacket {
        entity_id: 42,
        is_hardcore: false,
        world_names: vec!["minecraft:overworld".to_string()],
        max_players: 20,
        view_distance: 7,
        simulation_distance: 7,
        reduced_debug_info: true,
        enable_respawn_screen: false,
        do_limited_crafting: false,
        spawn_info,
        enforces_secure_chat: false,
        online_mode: true,
    }
}

fn login(session: &GeyserSession) -> Vec<(u32, Bytes)> {
    let info = spawn_info(OVERWORLD, "minecraft:overworld");
    let packet = login_packet(PlayerSpawnInfo { game_mode: GameMode::Creative, ..info });
    JavaLoginTranslator.translate(session, packet);
    sent(session)
}

fn sent(session: &GeyserSession) -> Vec<(u32, Bytes)> {
    let packets = std::mem::take(&mut *session.sent_packets.lock());
    packets.into_iter().map(|mut data| (data.read_unsigned_var_int().unwrap(), data)).collect()
}

/// All packets of a type
fn all<P: VersionedPacket>(packets: &[(u32, Bytes)], id: u32) -> Vec<P> {
    let version = crate::network::DEFAULT_BEDROCK_PROTOCOL;
    let of_type = packets.iter().filter(|packet| packet.0 == id);
    of_type.map(|(_, data)| P::deserialize(&mut data.clone(), version).unwrap()).collect()
}

fn changed_dimensions(packets: &[(u32, Bytes)]) -> Vec<i32> {
    let packets = all::<ChangeDimensionPacket>(packets, ChangeDimensionPacket::PACKET_ID);
    packets.iter().map(|packet| packet.dimension).collect()
}

/// The type and data of all weather events
fn weather(session: &GeyserSession) -> Vec<(i32, i32)> {
    let events = all::<LevelEventPacket>(&sent(session), 25);
    events.iter().map(|event| (event.event_type, event.data)).collect()
}

#[tokio::test]
async fn a_portal_brings_the_client_into_the_nether() {
    let session = session().await;
    session.update_rain(1.0);
    sent(&session);
    let packets = respawn(&session, spawn_info(NETHER, "minecraft:the_nether"));

    assert_eq!(changed_dimensions(&packets), [DEFAULT_NETHER_ID]);
    // The client waits for the acknowledgement before it takes the chunks
    let position = |id| packets.iter().position(|packet| packet.0 == id).unwrap();
    let change = position(ChangeDimensionPacket::PACKET_ID);
    let success = position(36);
    assert!(change < success && success < position(LevelChunkPacket::packet_id()));
    let chunks = all::<LevelChunkPacket>(&packets, LevelChunkPacket::packet_id());
    assert_eq!(chunks.len(), 7 * 7);
    assert!(chunks.iter().all(|chunk| chunk.dimension_id == DEFAULT_NETHER_ID));

    assert!(!session.is_spawned());
    assert!(!session.is_raining());
    assert_eq!(session.bedrock_dimension(), DEFAULT_NETHER_ID);
    assert_eq!(session.dimension().as_deref(), Some("minecraft:the_nether"));
    assert_eq!(session.world_name(), "minecraft:the_nether");
    assert_eq!(session.player_entity().position(), Vec3f::new(0.0, 32767.0, 0.0));
    assert_eq!(session.chunk_cache().read().min_y(), 0);
}

#[tokio::test]
async fn a_respawn_in_the_same_world_is_not_a_dimension_change() {
    let session = session().await;
    let packets = respawn(&session, spawn_info(OVERWORLD, "minecraft:overworld"));
    assert!(changed_dimensions(&packets).is_empty());
    assert!(!session.is_spawned());
}

/// Those that a new player has too
#[tokio::test]
async fn a_respawn_resets_the_flags_of_the_player() {
    use EntityFlag::*;
    let session = session().await;
    session.player_entity().base().set_flag(OnFire, true);
    let packets = respawn(&session, spawn_info(OVERWORLD, "minecraft:overworld"));

    let metadata = all::<SetEntityDataPacket>(&packets, SetEntityDataPacket::PACKET_ID);
    let flags = metadata.iter().rev().map(|packet| packet.metadata.flags).find(|flags| !flags.is_empty()).unwrap();
    for flag in [HasCollision, HasGravity, CanShowName, CanClimb, HiddenWhenInvisible, PushTowardsClosestSpace] {
        assert!(flags.has(flag), "{flag:?}");
    }
    // The player hears their own steps
    assert!(!flags.has(Silent) && !flags.has(OnFire));
}

/// Neither after a death nor on another server behind the same proxy
#[tokio::test]
async fn a_new_body_has_no_size_and_no_parrots_from_before() {
    for is_other_server in [false, true] {
        let session = GeyserSession::shared_for_test().await;
        join(&session);
        session.set_sent_spawn_packet(true);
        let player = session.player_entity();
        let cx = Cx::new(&session, player);
        let scale = EntityAttribute { attribute_id: 30, value: 2.0, modifiers: Vec::new() };
        let packet = ClientboundUpdateAttributesPacket { entity_id: player.entity_id(), attributes: vec![scale] };
        JavaUpdateAttributesTranslator.translate(&session, packet);
        let class = cx.class().find::<PlayerClass>().unwrap();
        class.set_left_parrot(cx, Some(1));
        class.set_right_parrot(cx, Some(2));
        cx.class().find::<AvatarEntity>().unwrap().set_skin_visibility(cx, 0x7f);
        player.update_bedrock_metadata(&session);
        let height = || session.collision_manager().player_bounding_box().size_y();
        assert!((height() - 3.6).abs() < 0.001, "{}", height());
        let packets = sent(&session);
        let parrots = all::<AddEntityPacket>(&packets, AddEntityPacket::PACKET_ID);
        let parrots: Vec<_> = parrots.iter().map(|parrot| parrot.unique_entity_id).collect();
        assert_eq!(parrots.len(), 2);

        let packets = if is_other_server {
            login(&session)
        } else {
            respawn(&session, spawn_info(OVERWORLD, "minecraft:overworld"))
        };
        let removed = all::<RemoveEntityPacket>(&packets, RemoveEntityPacket::PACKET_ID);
        assert_eq!(removed.iter().map(|packet| packet.unique_entity_id).collect::<Vec<_>>(), parrots);
        let metadata = all::<SetEntityDataPacket>(&packets, SetEntityDataPacket::PACKET_ID);
        let last = |id| metadata.iter().rev().find_map(|packet| packet.metadata.get(id).cloned());
        assert_eq!(last(entity_data_id::SCALE), Some(EntityDataValue::Float(1.0)));
        assert_eq!(last(entity_data_id::HEIGHT), Some(EntityDataValue::Float(1.8)));
        assert_eq!(last(entity_data_id::MARK_VARIANT), Some(EntityDataValue::Int(0xff)));
        assert!((height() - 1.8).abs() < 0.001, "{}", height());
    }
}

#[tokio::test]
async fn a_world_of_the_same_bedrock_dimension_needs_another_one_in_between() {
    let session = session().await;
    let packets = respawn(&session, spawn_info(SECOND_OVERWORLD, "minecraft:overworld"));
    assert_eq!(changed_dimensions(&packets), [DEFAULT_NETHER_ID, OVERWORLD_ID]);
    let packets = respawn(&session, spawn_info(SECOND_OVERWORLD, "custom:second_world"));
    assert_eq!(changed_dimensions(&packets), [DEFAULT_NETHER_ID, OVERWORLD_ID]);
}

#[tokio::test]
async fn the_compass_points_to_the_last_death() {
    let session = session().await;
    let death = GlobalPos {
        dimension: "custom:second_world".to_string(),
        position: BlockPos { x: 100, y: -5, z: -30_000 },
    };
    let info = PlayerSpawnInfo { last_death_pos: Some(death), ..spawn_info(OVERWORLD, "minecraft:overworld") };
    let packets = respawn(&session, info.clone());

    let metadata = all::<SetEntityDataPacket>(&packets, SetEntityDataPacket::PACKET_ID);
    let value = |id| metadata.iter().find_map(|packet| packet.metadata.get(id)).cloned();
    let position = EntityDataValue::Vector3i(100, -5, -30_000);
    assert_eq!(value(entity_data_id::PLAYER_LAST_DEATH_POS), Some(position));
    // Not the world the player is in, although it is an overworld, too
    let dimension = EntityDataValue::Int(OVERWORLD_ID + 1);
    assert_eq!(value(entity_data_id::PLAYER_LAST_DEATH_DIMENSION), Some(dimension));
    assert_eq!(value(entity_data_id::PLAYER_HAS_DIED), Some(EntityDataValue::Byte(1)));

    let info = PlayerSpawnInfo { world_name: "custom:second_world".into(), ..info };
    respawn(&session, info);
    let dimension = session.player_entity().base().get_entity_data(entity_data_id::PLAYER_LAST_DEATH_DIMENSION);
    assert_eq!(dimension, Some(EntityDataValue::Int(OVERWORLD_ID)));
}

#[tokio::test]
async fn another_server_leads_through_another_dimension() {
    let session = session().await;
    session.set_sent_spawn_packet(true);
    let between = |from, to| {
        let mut changed = Vec::new();
        for dimension in [from, to] {
            session.set_spawned(true);
            JavaLoginTranslator.translate(&session, login_packet(spawn_info(dimension, "minecraft:world")));
            changed = changed_dimensions(&sent(&session));
        }
        changed
    };
    assert_eq!(between(OVERWORLD, OVERWORLD), [DEFAULT_NETHER_ID, OVERWORLD_ID]);
    assert_eq!(between(OVERWORLD, NETHER), [DEFAULT_NETHER_ID]);
    assert_eq!(between(OVERWORLD, END), [DEFAULT_NETHER_ID, END_ID]);
    assert_eq!(between(NETHER, OVERWORLD), [OVERWORLD_ID]);
    assert_eq!(between(NETHER, NETHER), [OVERWORLD_ID, DEFAULT_NETHER_ID]);
    assert_eq!(between(NETHER, END), [OVERWORLD_ID, END_ID]);
    assert_eq!(between(END, OVERWORLD), [OVERWORLD_ID]);
    assert_eq!(between(END, NETHER), [OVERWORLD_ID, DEFAULT_NETHER_ID]);
    assert_eq!(between(END, END), [OVERWORLD_ID, END_ID]);
}

#[tokio::test]
async fn floodgate_gets_its_channels_if_the_server_of_the_player_has_it() {
    let session = session().await;
    session.set_sent_spawn_packet(true);
    for (auth_type, expected) in [(AuthType::Offline, false), (AuthType::Floodgate, true)] {
        session.remote_server.write().auth_type = auth_type;
        JavaLoginTranslator.translate(&session, login_packet(spawn_info(OVERWORLD, "minecraft:overworld")));
        let messages = std::mem::take(&mut *session.sent_java_packets.lock());
        let registers = messages.iter().any(|(_, data)| String::from_utf8_lossy(data).contains("floodgate:skin"));
        assert_eq!(registers, expected);
    }
}

/// A plugin message of an extension
struct Text;

impl Message for Text {
    fn encode(&self, _: &mut ByteBufMessageBuffer) -> Result<(), BoxError> {
        Ok(())
    }
}

#[tokio::test]
async fn another_server_clears_the_world_of_the_previous_one() {
    let session = Arc::new(session().await);
    session.set_sent_spawn_packet(true);
    let event = define_event(&session, DefineNetworkChannelsState::LoggedIn);
    let channel = NetworkChannel::of::<Text>("extension", "channel").unwrap();
    event.define(&channel, |_| Ok(Text)).clientbound(|_| Ok(HandlerState::Unhandled)).register().unwrap();
    let packets = login(&session);

    // Every server is told that we know Erosion, and only the ones that do answer
    let register = [&[18], &b"minecraft:registererosion:msg"[..]].concat();
    let messages = session.sent_java_packets.lock();
    let messages: Vec<_> =
        messages.iter().filter(|it| it.0 == ServerboundCustomPayloadPacket::PACKET_ID).collect();
    // ... and which plugin messages extensions want
    let extension = [&[18], &b"minecraft:registerextension:channel"[..]].concat();
    let messages: Vec<_> = messages.iter().map(|(_, data)| &data[..]).collect();
    assert_eq!(messages, [register, extension]);

    assert_eq!(changed_dimensions(&packets), [DEFAULT_NETHER_ID, OVERWORLD_ID]);
    let game_types = all::<SetPlayerGameTypePacket>(&packets, SetPlayerGameTypePacket::PACKET_ID);
    assert_eq!(game_types[0].game_type, 1);
    let rules = all::<GameRulesChangedPacket>(&packets, GameRulesChangedPacket::PACKET_ID);
    let immediate_respawn = GameRuleData::bool_rule("doimmediaterespawn", true);
    assert!(rules.iter().any(|packet| packet.game_rules == [immediate_respawn.clone()]));
    assert_eq!(session.player_entity().entity_id(), 42);
    assert_eq!(session.server_render_distance(), 7);
}

#[tokio::test]
async fn the_rain_events_do_the_opposite_of_their_names() {
    let session = session().await;
    let event = |event, value| {
        JavaGameEventTranslator.translate(&session, ClientboundGameEventPacket { event, value });
        weather(&session)
    };
    assert_eq!(event(2, 0.0), [(level_events::START_RAIN, 65535)]);
    assert_eq!(event(7, 0.5), [(level_events::START_RAIN, 32767)]);
    assert_eq!(event(8, 1.0), [(level_events::START_THUNDER, 65535)]);
    // The thunder ends together with the rain
    let stop = [(level_events::STOP_RAIN, 0), (level_events::STOP_THUNDER, 0)];
    assert_eq!(event(1, 0.0), stop);
    // Thunder without rain would make the client rain
    assert_eq!(event(8, 0.5), []);
}

#[tokio::test]
async fn the_air_bubbles_only_show_if_the_player_does_not_breathe() {
    let session = session().await;
    let player = session.player_entity();
    let is_breathing = || player.base().get_flag(EntityFlag::Breathing);
    assert!(is_breathing());
    player.set_air_supply(299);
    assert!(!is_breathing());
    player.set_air_supply(-20);
    assert!(!is_breathing());
    assert_eq!(player.base().air_supply(), 0);
    player.set_air_supply(4);
    assert!(is_breathing());
}
