//! What Bedrock is told for the scoreboard packets of a Java server.
//!
//! `Test::expect` compares every packet in order, and nothing may be left at the end of a test. Entity
//! ids are the ones of Java.
//!
//! Ported from: the Java tests in org/geysermc/geyser/scoreboard/network

mod belowname;
mod cubecraft;
mod names;
mod playerlist;
mod sidebar;
mod sidebar_order;
mod spawning;
mod updates;

use std::collections::BTreeMap;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    AddEntityPacket, AddPlayerPacket, RemoveObjectivePacket, ScorerType, SetDisplayObjectivePacket,
    SetEntityDataPacket, SetScorePacket, UpdateSoftEnumPacket, VersionedPacket,
};
use bedrock_protocol_rs::types::entity_data_id::{NAME, NAMETAG_ALWAYS_SHOW, SCALE, SCORE};
use bedrock_protocol_rs::types::EntityDataValue::{self, Byte, Float};
use bedrock_protocol_rs::types::{EntityDataMap, VarIntRead};
use bytes::Bytes;
use geyserite_protocol_java::data::EntityType;
use geyserite_protocol_java::packets::clientbound::{
    ClientboundAddEntityPacket, ClientboundPlayerInfoRemovePacket, ClientboundPlayerInfoUpdatePacket,
    ClientboundRemoveEntitiesPacket, ClientboundResetScorePacket, ClientboundSetDisplayObjectivePacket,
    ClientboundSetEntityDataPacket, ClientboundSetObjectivePacket, ClientboundSetPassengersPacket,
    ClientboundSetPlayerTeamPacket, ClientboundSetScorePacket, EntityMetadataEntry, EntityMetadataValue,
    NameTagVisibility::{self, *},
    NumberFormat::{self, Fixed},
    ObjectData,
    ObjectiveAction::{self, Add, Remove, Update},
    PlayerListEntry, PlayerListEntryAction, ScoreType,
    ScoreboardPosition::{self, *},
    TeamAction,
    TeamColor::{self, *},
};
use parking_lot::Mutex;
use uuid::Uuid;

use crate::entity::{Entity, JavaEntityType, NetworkEntity, SpawnContext, Vec3f, ENTITY_DEFINITIONS};
use crate::session::GeyserSession;
use crate::translator::protocol::java::add_entity::JavaAddEntityTranslator;
use crate::translator::protocol::java::player_info_remove::JavaPlayerInfoRemoveTranslator;
use crate::translator::protocol::java::player_info_update::JavaPlayerInfoUpdateTranslator;
use crate::translator::protocol::java::remove_entities::JavaRemoveEntitiesTranslator;
use crate::translator::protocol::java::scoreboard::{
    JavaResetScoreTranslator, JavaSetDisplayObjectiveTranslator, JavaSetObjectiveTranslator,
    JavaSetPlayerTeamTranslator, JavaSetScoreTranslator,
};
use crate::translator::protocol::java::set_entity_data::JavaSetEntityDataTranslator;
use crate::translator::protocol::java::set_passengers::JavaSetPassengersTranslator;
use crate::translator::PacketTranslator;

const EMPTY: &str = r#"{"text":""}"#;
const VERSION: i32 = crate::network::DEFAULT_BEDROCK_PROTOCOL;
/// The entity id of the session's own player
const SELF: i32 = 1;

fn text(text: &str) -> String {
    format!(r#"{{"text":"{text}"}}"#)
}

fn colored(text: &str, color: &str) -> String {
    format!(r#"{{"text":"{text}","color":"{color}"}}"#)
}

fn string(text: &str) -> EntityDataValue {
    EntityDataValue::String(text.to_string())
}

#[derive(Debug, Clone, PartialEq)]
enum Sent {
    Show {
        slot: String,
        id: String,
        name: String,
        sort_order: i32,
    },
    Hide(String),
    /// Score id, objective, score and line
    Lines(Vec<(i64, String, i32, String)>),
    /// Score id, objective, score and entity
    Players(Vec<(i64, String, i32, i32)>),
    Remove(Vec<(i64, String)>),
    /// The changed data of an entity, without the flags
    Data(i32, BTreeMap<u32, EntityDataValue>),
    /// The name and the text below it of an entity that was just spawned
    Spawn(i32, Option<EntityDataValue>, Option<EntityDataValue>),
    /// The id of any other packet
    Other(u32),
}

fn show(slot: &str, id: &str, name: &str, sort_order: i32) -> Sent {
    Sent::Show { slot: slot.to_string(), id: id.to_string(), name: name.to_string(), sort_order }
}

fn hide(id: &str) -> Sent {
    Sent::Hide(id.to_string())
}

fn set(objective: &str, lines: &[(i64, i32, &str)]) -> Sent {
    let line = |&(id, score, line): &(i64, i32, &str)| (id, objective.to_string(), score, line.to_string());
    Sent::Lines(lines.iter().map(line).collect())
}

fn players(objective: &str, scores: &[(i64, i32, i32)]) -> Sent {
    Sent::Players(scores.iter().map(|&(id, score, entity)| (id, objective.to_string(), score, entity)).collect())
}

fn remove(objective: &str, ids: &[i64]) -> Sent {
    Sent::Remove(ids.iter().map(|&id| (id, objective.to_string())).collect())
}

fn data(entity: i32, values: &[(u32, EntityDataValue)]) -> Sent {
    Sent::Data(entity, values.iter().cloned().collect())
}

struct Test {
    session: Arc<GeyserSession>,
    /// The Java ids by the ids of Geyser
    entity_ids: Mutex<BTreeMap<u64, i32>>,
}

impl Test {
    async fn new() -> Self {
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_username("Tim203".to_string());
        session.player_entity().base().set_uuid(uuid(SELF));
        session.player_entity().base().set_entity_id(SELF);
        let entity_ids = [(session.player_entity().geyser_id(), SELF)].into();
        Self { session, entity_ids: Mutex::new(entity_ids) }
    }

    /// Always below the threshold from which on the updater sends the scoreboard
    fn translate<P>(&self, translator: impl PacketTranslator<P>, packet: P) {
        self.session.world_cache().scoreboard_session().reset_packets_per_second(u32::MAX);
        translator.translate(&self.session, packet);
    }

    fn objective(&self, action: ObjectiveAction, name: &str, display_name: &str, format: Option<NumberFormat>) {
        self.translate(
            JavaSetObjectiveTranslator,
            ClientboundSetObjectivePacket {
                name: name.to_string(),
                action,
                display_name: Some(display_name.to_string()),
                score_type: Some(ScoreType::Integer),
                number_format: format,
            },
        );
    }

    fn remove_objective(&self, name: &str) {
        self.translate(
            JavaSetObjectiveTranslator,
            ClientboundSetObjectivePacket {
                name: name.to_string(),
                action: Remove,
                display_name: None,
                score_type: None,
                number_format: None,
            },
        );
    }

    fn display(&self, position: ScoreboardPosition, name: &str) {
        self.translate(
            JavaSetDisplayObjectiveTranslator,
            ClientboundSetDisplayObjectivePacket { position, name: name.to_string() },
        );
    }

    fn score(&self, owner: &str, objective: &str, value: i32) {
        self.score_with(owner, objective, value, None, None);
    }

    fn score_with(
        &self,
        owner: &str,
        objective: &str,
        value: i32,
        display: Option<&str>,
        number_format: Option<NumberFormat>,
    ) {
        self.translate(
            JavaSetScoreTranslator,
            ClientboundSetScorePacket {
                owner: owner.to_string(),
                objective: objective.to_string(),
                value,
                display: display.map(str::to_string),
                number_format,
            },
        );
    }

    fn reset(&self, owner: &str, objective: &str) {
        self.reset_score(owner, Some(objective));
    }

    fn reset_score(&self, owner: &str, objective: Option<&str>) {
        self.translate(
            JavaResetScoreTranslator,
            ClientboundResetScorePacket { owner: owner.to_string(), objective: objective.map(str::to_string) },
        );
    }

    fn team_packet(
        &self,
        action: TeamAction,
        name: &str,
        style: Option<(&str, &str, NameTagVisibility, Option<TeamColor>)>,
        players: &[&str],
    ) {
        self.translate(
            JavaSetPlayerTeamTranslator,
            ClientboundSetPlayerTeamPacket {
                team_name: name.to_string(),
                action,
                display_name: style.map(|_| text("displayName")),
                player_prefix: style.map(|style| style.0.to_string()),
                player_suffix: style.map(|style| style.1.to_string()),
                friendly_fire: false,
                see_friendly_invisibles: false,
                name_tag_visibility: style.map(|style| style.2),
                collision_rule: None,
                color: style.and_then(|style| style.3),
                players: players.iter().map(ToString::to_string).collect(),
            },
        );
    }

    fn team(
        &self,
        name: &str,
        prefix: &str,
        suffix: &str,
        visibility: NameTagVisibility,
        color: Option<TeamColor>,
        players: &[&str],
    ) {
        self.team_packet(TeamAction::Create, name, Some((prefix, suffix, visibility, color)), players);
    }

    fn update_team(
        &self,
        name: &str,
        prefix: &str,
        suffix: &str,
        visibility: NameTagVisibility,
        color: Option<TeamColor>,
    ) {
        self.team_packet(TeamAction::Update, name, Some((prefix, suffix, visibility, color)), &[]);
    }

    fn remove_team(&self, name: &str) {
        self.team_packet(TeamAction::Remove, name, None, &[]);
    }

    fn join(&self, team: &str, players: &[&str]) {
        self.team_packet(TeamAction::AddPlayer, team, None, players);
    }

    fn leave(&self, team: &str, players: &[&str]) {
        self.team_packet(TeamAction::RemovePlayer, team, None, players);
    }

    fn update_scoreboard(&self) {
        self.session.scoreboard().on_update(&self.session);
    }

    /// Adds a player to the player list
    fn list_player(&self, name: &str, id: i32) {
        let mut entry = PlayerListEntry::new(uuid(id));
        entry.name = Some(name.to_string());
        self.translate(
            JavaPlayerInfoUpdateTranslator,
            ClientboundPlayerInfoUpdatePacket {
                actions: PlayerListEntryAction::new(PlayerListEntryAction::ADD_PLAYER),
                entries: vec![entry],
            },
        );
    }

    fn unlist_player(&self, id: i32) {
        self.translate(
            JavaPlayerInfoRemoveTranslator,
            ClientboundPlayerInfoRemovePacket { profile_ids: vec![uuid(id)] },
        );
    }

    /// Spawns a player that is in the player list
    fn spawn_listed_player(&self, id: i32) {
        self.translate(
            JavaAddEntityTranslator,
            ClientboundAddEntityPacket {
                entity_id: id,
                uuid: uuid(id),
                entity_type: EntityType::Player as i32,
                x: 1.0,
                y: 2.0,
                z: 3.0,
                velocity_x: 0.0,
                velocity_y: 0.0,
                velocity_z: 0.0,
                pitch: 0.0,
                yaw: 0.0,
                head_yaw: 0.0,
                data: ObjectData::None,
            },
        );
        self.learn_id(id);
    }

    fn spawn_player(&self, name: &str, id: i32) {
        self.list_player(name, id);
        self.spawn_listed_player(id);
    }

    fn spawn_player_silently(&self, name: &str, id: i32) {
        self.spawn_player(name, id);
        assert!(matches!(self.next_packet(), Some(Sent::Spawn(spawned, ..)) if spawned == id));
    }

    fn spawn_armor_stand(&self, id: i32) {
        let context = SpawnContext {
            java_id: id,
            uuid: uuid(id),
            ..SpawnContext::new(ENTITY_DEFINITIONS.get(JavaEntityType::ArmorStand).unwrap(), Vec3f::zero())
        };
        let entity: Arc<dyn Entity> = NetworkEntity::new(&self.session, context);
        assert!(self.session.spawn_entity(&entity));
        self.learn_id(id);
        assert!(matches!(self.next_packet(), Some(Sent::Spawn(spawned, ..)) if spawned == id));
    }

    fn remove_entity(&self, id: i32) {
        self.translate(JavaRemoveEntitiesTranslator, ClientboundRemoveEntitiesPacket { entity_ids: vec![id] });
    }

    fn learn_id(&self, id: i32) {
        let entity = self.session.entity_cache().read().get_entity_by_java_id(id);
        self.entity_ids.lock().insert(entity.expect("the entity was spawned").geyser_id(), id);
    }

    fn metadata(&self, entity_id: i32, id: u8, value: EntityMetadataValue) {
        let metadata = vec![EntityMetadataEntry { id, value }];
        self.translate(JavaSetEntityDataTranslator, ClientboundSetEntityDataPacket { entity_id, metadata });
    }

    fn custom_name(&self, entity_id: i32, name: &str) {
        self.metadata(entity_id, 2, EntityMetadataValue::OptionalComponent(Some(text(name))));
    }

    fn passengers(&self, entity_id: i32, passengers: &[i32]) {
        let packet = ClientboundSetPassengersPacket { entity_id, passenger_ids: passengers.to_vec() };
        self.translate(JavaSetPassengersTranslator, packet);
    }

    /// `Entity.updateBedrockMetadata`
    fn update_metadata(&self, id: i32) {
        let entity = self.session.get_entity_by_java_id(id).expect("the entity was spawned");
        entity.cx(&self.session).update_bedrock_metadata();
    }

    fn sent(&self) -> Vec<Bytes> {
        std::mem::take(&mut *self.session.sent_packets.lock())
    }

    /// The next packet, except the suggestions for commands
    fn next_packet(&self) -> Option<Sent> {
        loop {
            let packet = {
                let mut sent = self.session.sent_packets.lock();
                if sent.is_empty() {
                    return None;
                }
                sent.remove(0)
            };
            let packet = self.decode(packet);
            if packet != Sent::Other(UpdateSoftEnumPacket::PACKET_ID) {
                return Some(packet);
            }
        }
    }

    fn expect(&self, packet: Sent) {
        assert_eq!(self.next_packet(), Some(packet));
    }

    fn expect_unordered(&self, mut packets: Vec<Sent>) {
        while !packets.is_empty() {
            let packet = self.next_packet();
            let index = packets.iter().position(|expected| Some(expected) == packet.as_ref());
            packets.remove(index.unwrap_or_else(|| panic!("expected one of {packets:?}, got {packet:?}")));
        }
    }

    fn expect_other<P: VersionedPacket>(&self) {
        self.expect(Sent::Other(P::packet_id()));
    }

    /// Whatever changed of an entity, for example where it sits
    fn expect_data(&self, id: i32) {
        assert!(matches!(self.next_packet(), Some(Sent::Data(changed, _)) if changed == id));
    }

    fn expect_none(&self) {
        assert_eq!(self.next_packet(), None);
    }

    /// The name and the text below it that an entity was spawned with
    fn expect_spawn(&self, id: i32) -> (Option<EntityDataValue>, Option<EntityDataValue>) {
        match self.next_packet() {
            Some(Sent::Spawn(spawned, name, score)) if spawned == id => (name, score),
            packet => panic!("expected the spawn of {id}, got {packet:?}"),
        }
    }

    fn decode(&self, mut bytes: Bytes) -> Sent {
        let entity = |id: u64| self.entity_ids.lock()[&id];
        let id = bytes.read_unsigned_var_int().unwrap();
        let packet = match id {
            SetDisplayObjectivePacket::PACKET_ID => {
                let packet: SetDisplayObjectivePacket = read(&mut bytes);
                assert_eq!(packet.criteria, "dummy");
                show(&packet.display_slot, &packet.objective_id, &packet.display_name, packet.sort_order)
            }
            RemoveObjectivePacket::PACKET_ID => Sent::Hide(read::<RemoveObjectivePacket>(&mut bytes).objective_id),
            SetScorePacket::PACKET_ID => {
                let packet: SetScorePacket = read(&mut bytes);
                let kind = packet.infos[0].scorer_type;
                assert!(packet.infos.iter().all(|info| info.scorer_type == kind));
                let infos = packet.infos.into_iter().map(|info| (info.scoreboard_id, info.objective_id.clone(), info));
                match kind {
                    ScorerType::Invalid => Sent::Remove(infos.map(|(id, objective, _)| (id, objective)).collect()),
                    ScorerType::Fake => {
                        Sent::Lines(infos.map(|(id, objective, info)| (id, objective, info.score, info.name)).collect())
                    }
                    ScorerType::Player | ScorerType::Entity => Sent::Players(
                        infos
                            .map(|(id, objective, info)| (id, objective, info.score, entity(info.entity_id as u64)))
                            .collect(),
                    ),
                }
            }
            SetEntityDataPacket::PACKET_ID => {
                let packet: SetEntityDataPacket = read(&mut bytes);
                Sent::Data(entity(packet.runtime_entity_id), packet.metadata.entries.into_iter().collect())
            }
            AddPlayerPacket::PACKET_ID => {
                let packet: AddPlayerPacket = read(&mut bytes);
                self.spawned(packet.runtime_entity_id, &packet.metadata)
            }
            AddEntityPacket::PACKET_ID => {
                let packet: AddEntityPacket = read(&mut bytes);
                self.spawned(packet.runtime_entity_id, &packet.metadata)
            }
            _ => return Sent::Other(id),
        };
        assert!(bytes.is_empty(), "the packet has more than it should");
        packet
    }

    fn spawned(&self, id: u64, metadata: &EntityDataMap) -> Sent {
        let id = self.entity_ids.lock()[&id];
        Sent::Spawn(id, metadata.get(NAME).cloned(), metadata.get(SCORE).cloned())
    }
}

impl Drop for Test {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.expect_none();
        }
    }
}

fn read<P: VersionedPacket>(bytes: &mut Bytes) -> P {
    P::deserialize(bytes, VERSION).unwrap()
}

fn uuid(id: i32) -> Uuid {
    Uuid::from_u128(id as u128)
}
