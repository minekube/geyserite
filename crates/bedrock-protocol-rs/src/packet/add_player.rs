//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AddPlayerPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AddPlayerPacket.java

use crate::wire::prelude::*;
use uuid::Uuid;

use crate::packet::add_entity::{EntityProperties, PassengerOfBlockArguments};
use crate::packet::player_list::BUILD_PLATFORM_UNKNOWN;
use crate::packet::set_entity_link::EntityLinkData;
use crate::packet::update_abilities::UpdateAbilitiesPacket;
use crate::types::{EntityDataMap, ItemData};

wire_enum! {
    pub enum GameType {
        Survival = 0,
        Creative = 1,
        Adventure = 2,
        SurvivalViewer = 3,
        CreativeViewer = 4,
        Default = 5,
        Spectator = 6,
    }
}

/// Spawns another player
#[derive(BedrockPacket, Debug, Clone)]
#[packet(id = 12, internal = true)]
pub struct AddPlayerPacket {
    pub uuid: Uuid,
    pub username: String,
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
    pub platform_chat_id: String,
    pub position: (f32, f32, f32),
    pub motion: (f32, f32, f32),
    pub rotation: (f32, f32, f32),
    pub hand: ItemData,
    #[wire(VarInt)]
    pub game_type: GameType,
    pub metadata: EntityDataMap,
    pub properties: EntityProperties,
    /// Has the unique entity id
    pub abilities: UpdateAbilitiesPacket,
    pub entity_links: Vec<EntityLinkData>,
    #[since(2225)]
    pub passenger_of_block_arguments: Option<PassengerOfBlockArguments>,
    pub device_id: String,
    #[wire(I32Le)]
    pub build_platform: i32,
}

impl Default for AddPlayerPacket {
    fn default() -> Self {
        Self::new(Uuid::nil(), "", 0)
    }
}

impl AddPlayerPacket {
    pub fn new(uuid: Uuid, username: impl Into<String>, runtime_entity_id: u64) -> Self {
        Self {
            uuid,
            username: username.into(),
            runtime_entity_id,
            platform_chat_id: String::new(),
            position: Default::default(),
            motion: Default::default(),
            rotation: Default::default(),
            hand: ItemData::AIR,
            game_type: GameType::Survival,
            metadata: EntityDataMap::default(),
            properties: EntityProperties::default(),
            abilities: UpdateAbilitiesPacket { unique_entity_id: runtime_entity_id as i64, ..Default::default() },
            entity_links: Vec::new(),
            passenger_of_block_arguments: None,
            device_id: String::new(),
            build_platform: BUILD_PLATFORM_UNKNOWN,
        }
    }
}
