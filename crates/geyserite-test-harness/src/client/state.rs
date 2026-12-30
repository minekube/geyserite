//! What a client knows about the game, only from the packets it got

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bedrock_protocol_rs::codec::{codec, PacketRecipient};
use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::{entity_data_id, EntityDataMap, EntityDataValue, Vector3f};
use bytes::{Bytes, BytesMut};
use uuid::Uuid;

use super::body::Body;
use super::chunk::{read_nbt, Chunk, Contents, Height, Palette};
use super::screen::Screen;
use super::Version;

/// The eyes of a player, which is the position Bedrock uses for them
pub const EYES: f32 = 1.62;
/// The same mistake in every packet should not fill the memory
const MAX_PROBLEMS: usize = 50;
/// Geyser keeps these until the end of its tick (`queuedImmediatelyPackets`), so they may come after
/// the packet that removes the entity. Dropped items also move before they appear, because they
/// appear with their metadata. The game ignores both.
const WAIT_FOR_THE_TICK: [&str; 2] = ["MoveEntityDelta", "SetEntityMotion"];
const LATE: Duration = Duration::from_millis(500);

pub const INVENTORY: u32 = 0;
pub const OFFHAND: u32 = 119;
pub const ARMOR: u32 = 120;
/// The cursor and the slots of most workstations
pub const UI: u32 = 124;

pub struct SeenEntity {
    pub unique_id: i64,
    pub identifier: String,
    /// Only of players
    pub player: Option<(Uuid, String)>,
    /// Of the feet
    pub position: Vector3f,
    pub yaw: f32,
    pub metadata: EntityDataMap,
    pub hand: ItemData,
    pub offhand: ItemData,
    /// From the helmet to the boots, and then what animals wear on the body
    pub armor: Vec<ItemData>,
    /// With their maximum
    pub attributes: BTreeMap<String, (f32, f32)>,
    /// The properties the server defined for this type, by name
    pub properties: BTreeMap<String, String>,
}

/// A property of a type of entity
struct Property {
    name: String,
    kind: i32,
    /// The names of the values, if it has some
    values: Vec<String>,
}

impl Property {
    const FLOAT: i32 = 1;
    const BOOLEAN: i32 = 2;

    fn read(nbt: &nbtx::Value) -> Option<Self> {
        let nbtx::Value::Compound(nbt) = nbt else { return None };
        let nbt = nbtx::NbtMap::from_map(nbt.clone());
        let values = nbt.get_list("enum").into_iter().flatten().filter_map(|it| match it {
            nbtx::Value::String(name) => Some(name.clone()),
            _ => None,
        });
        Some(Self { name: nbt.get_string("name")?.clone(), kind: nbt.get_int("type")?, values: values.collect() })
    }

    fn show(&self, value: i32) -> String {
        match usize::try_from(value).ok().and_then(|value| self.values.get(value)) {
            Some(name) => name.clone(),
            None if self.kind == Self::BOOLEAN => (value != 0).to_string(),
            None => value.to_string(),
        }
    }
}

/// Which packets a client remembers
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Keeps {
    #[default]
    Nothing,
    /// What tells that a teleport is over. For many clients that play for minutes, as everything else needs gigabytes
    Teleports,
    AllButChunks,
    Everything,
}

#[derive(Default)]
pub struct ClientState {
    version: Version,
    pub runtime_id: u64,
    pub unique_id: i64,
    pub spawned: bool,
    /// Whether a dimension is being loaded
    pub changes_dimension: bool,
    pub dimension: i32,
    /// If the server said that it is another one than usual
    overworld: Option<Height>,
    /// Of the eyes
    pub position: Vector3f,
    pub yaw: f32,
    /// Not answered yet
    pub teleported: bool,
    pub body: Option<Body>,
    /// The unique id of what the player rides
    pub vehicle: Option<i64>,
    /// How often the server has put the player somewhere
    pub teleports: u64,
    /// How many inputs the client has made
    pub ticks: u64,
    /// When it made the last one
    pub last_tick: Option<Instant>,
    pub game_type: i32,
    pub screen: Screen,
    pub attributes: HashMap<String, f32>,
    pub abilities: Option<UpdateAbilitiesPacket>,
    pub item_names: HashMap<i32, String>,
    pub containers: HashMap<u32, Vec<ItemData>>,
    pub open_container: Option<ContainerOpenPacket>,
    pub hotbar_slot: u8,
    pub(super) last_request: i32,
    pub recipes: Vec<RecipeData>,
    pub potion_mixes: Vec<PotionMixData>,
    /// The numbers of the open window, such as how far it has brewed
    pub window_data: HashMap<i32, i32>,
    pub entities: HashMap<u64, SeenEntity>,
    /// What the entities were that are gone, to explain packets that still are about them
    gone: HashMap<u64, (String, Instant)>,
    /// Entities that moved but have not appeared so far, with the packet that said so
    early: HashMap<u64, String>,
    /// Who rides on what, by their unique ids
    pub vehicles: HashMap<i64, i64>,
    /// The properties of every type of entity in the order the server gave them
    properties: HashMap<String, Vec<Property>>,
    pub metadata: EntityDataMap,
    pub players: HashMap<Uuid, PlayerListEntry>,
    pub chunks: HashMap<(i32, i32), Chunk>,
    pub palette: Option<Palette>,
    /// Block entities that were sent on their own, by where they are
    pub block_entities: HashMap<(i32, i32, i32), nbtx::NbtMap>,
    /// Everything received. Empty if nobody wants to look at it.
    pub history: Vec<(&'static str, Arc<dyn BedrockPacket>)>,
    pub keeps: Keeps,
    keeps_blocks: bool,
    pub(super) is_original: bool,
    pub received: BTreeMap<&'static str, usize>,
    /// Why the connection ended
    pub ended: Option<String>,
    /// What a real client could not have understood
    problems: Vec<String>,
}

impl ClientState {
    pub(super) fn new(version: Version, keeps: Keeps, keeps_blocks: bool, is_original: bool) -> Self {
        Self { version, keeps, keeps_blocks, is_original, last_request: 1, ..Self::default() }
    }

    /// The client removes its own hook as soon as it uses the rod again.
    pub(super) fn take_back_hook(&mut self) {
        let is_own = |entity: &SeenEntity| {
            entity.identifier == "minecraft:fishing_hook"
                && entity.metadata.entries.get(&entity_data_id::OWNER_EID)
                    == Some(&EntityDataValue::Long(self.unique_id))
        };
        let hooks: Vec<u64> = self.entities.iter().filter(|(_, it)| is_own(it)).map(|(id, _)| *id).collect();
        for id in hooks {
            self.entities.remove(&id);
            self.gone.insert(id, ("hook of their own".to_owned(), Instant::now()));
        }
    }

    fn problem(&mut self, problem: String) {
        if self.problems.len() < MAX_PROBLEMS && !self.problems.contains(&problem) {
            self.problems.push(problem);
        }
    }

    /// Everything that was wrong until now
    pub fn problems(&self) -> Vec<String> {
        let early =
            self.early.iter().map(|(id, packet)| format!("{packet} is for the entity {id}, which never appeared"));
        self.problems.iter().cloned().chain(early).collect()
    }

    /// Reads a packet and takes note of what it says. The packet has to be exactly what our own
    /// codec writes, byte for byte.
    pub(super) fn receive(&mut self, id: u32, payload: Bytes) -> Option<Arc<dyn BedrockPacket>> {
        let codec = codec(self.version.codec).expect("every version has a codec");
        // The other bits say which player of a splitscreen it is for
        let Some(definition) = codec.definition(id & 0x3FF) else {
            self.problem(format!("got a packet with the id {id}, which {} does not have", self.version.name));
            return None;
        };
        let name = definition.name;
        *self.received.entry(name).or_default() += 1;
        if definition.recipient == PacketRecipient::Server {
            self.problem(format!("got {name}, which only clients send"));
        }
        let mut remaining = payload.clone();
        let packet = match codec.try_decode(&mut remaining, id & 0x3FF) {
            Ok(packet) => packet,
            Err(error) => {
                self.problem(format!("{name} of {} bytes can not be decoded: {error}", payload.len()));
                return None;
            }
        };
        if !remaining.is_empty() {
            self.problem(format!("{name} of {} bytes has {} bytes too many", payload.len(), remaining.len()));
        }
        let mut encoded = BytesMut::new();
        match codec.try_encode(&mut encoded, packet.as_ref()) {
            Err(error) => self.problem(format!("{name} can not be encoded again: {error}")),
            // Java writes metadata in another order, which means the same
            Ok(())
                if encoded != payload
                    && !(self.is_original && encoded.len() == payload.len())
                    && !self.is_same_event(id, packet.as_ref(), &encoded) =>
            {
                let at = encoded.iter().zip(&payload).take_while(|(ours, theirs)| ours == theirs).count();
                self.problem(format!(
                    "{name} of {} bytes gets {} bytes when it is encoded again, the first difference is at {at}",
                    payload.len(),
                    encoded.len()
                ));
            }
            Ok(()) => {}
        }
        let packet: Arc<dyn BedrockPacket> = packet.into();
        self.apply(name, packet.as_ref());
        // Chunks are big, and the world has them
        let is_kept = match self.keeps {
            Keeps::Nothing => false,
            Keeps::Teleports => [MovePlayerPacket::packet_id(), NetworkStackLatencyPacket::packet_id()].contains(&id),
            Keeps::AllButChunks => id != LevelChunkPacket::packet_id(),
            Keeps::Everything => true,
        };
        if is_kept {
            self.history.push((name, packet.clone()));
        }
        Some(packet)
    }

    /// Its NBT has no order for us, so its bytes may have another one.
    fn is_same_event(&self, id: u32, packet: &dyn BedrockPacket, encoded: &BytesMut) -> bool {
        let Some(event) = packet.as_any().downcast_ref::<LevelEventGenericPacket>() else {
            return false;
        };
        let codec = codec(self.version.protocol).expect("every version has a codec");
        let again = codec.try_decode(&mut encoded.clone().freeze(), id & 0x3FF);
        again.is_ok_and(|it| it.as_any().downcast_ref::<LevelEventGenericPacket>() == Some(event))
    }

    fn apply(&mut self, name: &'static str, packet: &dyn BedrockPacket) {
        self.screen.apply(packet, self.runtime_id);
        let any = packet.as_any();
        macro_rules! on {
            ($($type:ty => |$packet:ident| $body:expr;)*) => {
                #[allow(dead_code, reason = "only the first arm for a packet would run, so a second one does not compile")]
                trait HasOneArm {}
                $(impl HasOneArm for $type {})*
                $(if let Some($packet) = any.downcast_ref::<$type>() {
                    $body;
                    return;
                })*
            };
        }
        on! {
            StartGamePacket => |p| {
                match Palette::vanilla(self.version).with(&p.block_properties) {
                    Ok(palette) => self.palette = Some(palette),
                    Err(error) => self.problem(format!("StartGame has broken blocks: {error:#}")),
                }
                self.runtime_id = p.runtime_entity_id;
                self.unique_id = p.unique_entity_id;
                self.position = p.player_position;
                self.dimension = p.dimension_id;
                self.game_type = p.player_game_type as i32;
            };
            ItemComponentPacket => |p| {
                self.item_names = p.items.iter().map(|it| (i32::from(it.runtime_id), it.identifier.clone())).collect();
            };
            SyncEntityPropertyPacket => |p| match read_nbt(&p.data) {
                Ok(nbt) => {
                    let properties = nbt.get_list("properties").into_iter().flatten().map(Property::read).collect();
                    match (nbt.get_string("type"), properties) {
                        (Some(entity), Some(properties)) => {
                            self.properties.insert(entity.clone(), properties);
                        }
                        _ => self.problem(format!("SyncEntityProperty is incomplete: {nbt:?}")),
                    }
                }
                Err(error) => self.problem(format!("SyncEntityProperty is broken NBT: {error:#}")),
            };
            PlayStatusPacket => |p| if p.status == PlayStatus::PlayerSpawn {
                self.changes_dimension = false;
            };
            DimensionDataPacket => |p| for it in p.definitions.iter().filter(|it| it.id == "minecraft:overworld") {
                let (lowest, highest) = (it.minimum_height >> 4, it.maximum_height >> 4);
                self.overworld = Some(Height { lowest, count: (highest - lowest) as usize });
            };
            ChangeDimensionPacket => |p| {
                self.dimension = p.dimension;
                self.position = p.position;
                self.changes_dimension = true;
                self.chunks.clear();
                self.block_entities.clear();
                self.entities.clear();
                // The loading screen takes the place of a chest, and nobody sits on what is gone
                self.open_container = None;
                self.vehicle = None;
                self.vehicles.clear();
            };
            NetworkChunkPublisherUpdatePacket => |p| {
                // A client only keeps chunks within this distance
                let (x, z, radius) = (p.position.x >> 4, p.position.z >> 4, p.radius as i32 >> 4);
                self.chunks.retain(|(chunk_x, chunk_z), _| (chunk_x - x).abs().max((chunk_z - z).abs()) <= radius);
            };
            LevelChunkPacket => |p| self.on_chunk(p);
            UpdateBlockPacket => |p| {
                let at = (p.block_position_x, p.block_position_y, p.block_position_z);
                self.set_block(at, p.data_layer as usize, p.definition_runtime_id);
            };
            UpdateSubChunkBlocksPacket => |p| for (layer, blocks) in [&p.standard_blocks, &p.extra_blocks].into_iter().enumerate() {
                for block in blocks {
                    self.set_block((block.position_x, block.position_y, block.position_z), layer, block.runtime_id);
                }
            };
            BlockEntityDataPacket => |p| {
                let at = p.block_position;
                match read_nbt(&p.data) {
                    Ok(nbt) => {
                        let said = (nbt.get_int("x"), nbt.get_int("y"), nbt.get_int("z"));
                        // Vaults do not say what they are, and nobody says where a crafter is, neither
                        // Mojang's server nor Geyser
                        let says_it = nbt.get("id").is_some() && nbt.get("disabled_slots").is_none();
                        if says_it && said != (Some(at.x), Some(at.y), Some(at.z)) {
                            self.problem(format!("BlockEntityData for {} {} {} says it is at {said:?}", at.x, at.y, at.z));
                        }
                        self.block_entities.insert((at.x, at.y, at.z), nbt);
                    }
                    Err(error) => self.problem(format!("BlockEntityData is broken NBT: {error:#}")),
                }
            };
            MovePlayerPacket => |p| if p.runtime_entity_id == self.runtime_id {
                self.position = p.position;
                self.yaw = p.rotation.y;
                self.teleported = true;
                if let Some(body) = &mut self.body {
                    body.velocity = Vector3f::default();
                    body.pitch = p.rotation.x;
                }
                self.teleports += 1;
            } else if let Some(entity) = self.entity(name, p.runtime_entity_id) {
                entity.position = Vector3f::new(p.position.x, p.position.y - EYES, p.position.z);
                entity.yaw = p.rotation.y;
            };
            SetPlayerGameTypePacket => |p| self.game_type = p.game_type;
            UpdateAbilitiesPacket => |p| if p.unique_entity_id == self.unique_id {
                self.abilities = Some(p.clone());
            } else if !self.entities.values().any(|entity| entity.unique_id == p.unique_entity_id) {
                self.problem(format!("UpdateAbilities is for the entity {}, which nobody knows", p.unique_entity_id));
            };
            UpdateAttributesPacket => |p| if p.runtime_entity_id == self.runtime_id {
                self.attributes.extend(p.attributes.iter().map(|it| (it.name.clone(), it.value)));
            } else if let Some(entity) = self.entity(name, p.runtime_entity_id) {
                entity.attributes.extend(p.attributes.iter().map(|it| (it.name.clone(), (it.value, it.maximum))));
            };
            SetEntityLinkPacket => |p| {
                let link = &p.entity_link;
                self.link(link);
                if link.to == self.unique_id {
                    self.vehicle = (link.link_type != EntityLinkType::Remove).then_some(link.from);
                }
            };
            SetEntityDataPacket => |p| {
                let known = if p.runtime_entity_id == self.runtime_id {
                    Some(&mut self.metadata)
                } else {
                    self.entity(name, p.runtime_entity_id).map(|entity| &mut entity.metadata)
                };
                if let Some(metadata) = known {
                    merge(metadata, &p.metadata);
                }
                self.set_properties(p.runtime_entity_id, &p.properties);
            };
            InventoryContentPacket => |p| { self.containers.insert(p.container_id, p.contents.clone()); };
            InventorySlotPacket => |p| {
                let slots = self.containers.entry(p.container_id).or_default();
                let slot = p.slot as usize;
                if slots.len() <= slot {
                    slots.resize(slot + 1, ItemData::AIR);
                }
                slots[slot] = p.item.clone();
            };
            ItemStackResponsePacket => |p| p.entries.iter().for_each(|entry| self.on_item_response(entry));
            CraftingDataPacket => |p| {
                if p.clean_recipes {
                    self.recipes.clear();
                    self.potion_mixes.clear();
                }
                self.recipes.extend(p.crafting_data.iter().cloned());
                self.potion_mixes.extend(p.potion_mix_data.iter().cloned());
            };
            ContainerOpenPacket => |p| {
                self.window_data.clear();
                self.open_container = Some(p.clone());
            };
            ContainerSetDataPacket => |p| { self.window_data.insert(p.property, p.value); };
            // Opens the screen of a merchant
            UpdateTradePacket => |p| self.open_container =
                Some(ContainerOpenPacket::for_entity(p.container_id, p.container_type, p.trader_unique_entity_id));
            // and that of an animal
            UpdateEquipPacket => |p| if let Some(kind) = ContainerType::from_id(p.window_type as i8) {
                self.window_data.clear();
                self.open_container = Some(ContainerOpenPacket::for_entity(p.window_id as i8, kind, p.unique_entity_id));
            } else {
                self.problem(format!("UpdateEquip opens a window of the type {}", p.window_type));
            };
            ContainerClosePacket => |_p| self.open_container = None;
            PlayerHotbarPacket => |p| self.hotbar_slot = p.selected_hotbar_slot as u8;
            MobEquipmentPacket => |p| if p.runtime_entity_id == self.runtime_id {
                self.hotbar_slot = p.hotbar_slot;
            } else if let Some(entity) = self.entity(name, p.runtime_entity_id) {
                match u32::try_from(p.container_id) {
                    Ok(INVENTORY) => entity.hand = p.item.clone(),
                    Ok(OFFHAND) => entity.offhand = p.item.clone(),
                    _ => {}
                }
            };
            MobArmorEquipmentPacket => |p| if p.runtime_entity_id != self.runtime_id {
                if let Some(entity) = self.entity(name, p.runtime_entity_id) {
                    entity.armor = [&p.helmet, &p.chestplate, &p.leggings, &p.boots, &p.body].map(ItemData::clone).into();
                }
            };
            PlayerListPacket => |p| match &p.action {
                PlayerListAction::Add(added) => {
                    self.players.extend(added.iter().map(|player| (player.uuid, player.clone())));
                }
                PlayerListAction::Remove(removed) => self.players.retain(|uuid, _| !removed.contains(uuid)),
            };
            PlayerSkinPacket => |p| match self.players.get_mut(&p.uuid) {
                Some(player) => player.skin = p.skin.clone(),
                None => self.problem(format!("PlayerSkin is for {}, who is not in the player list", p.uuid)),
            };
            AddPlayerPacket => |p| {
                let feet = Vector3f::new(p.position.0, p.position.1, p.position.2);
                self.add_entity(name, p.runtime_entity_id, SeenEntity {
                    player: Some((p.uuid, p.username.clone())),
                    yaw: p.rotation.1,
                    metadata: p.metadata.clone(),
                    hand: p.hand.clone(),
                    ..plain(p.abilities.unique_entity_id, "minecraft:player", feet)
                });
            };
            AddEntityPacket => |p| {
                self.add_entity(name, p.runtime_entity_id, SeenEntity {
                    metadata: p.metadata.clone(),
                    yaw: p.rotation.1,
                    attributes: p.attributes.iter().map(|it| (it.name.clone(), (it.value, it.maximum))).collect(),
                    ..plain(p.unique_entity_id, &p.identifier, Vector3f::new(p.position.0, p.position.1, p.position.2))
                });
                self.set_properties(p.runtime_entity_id, &p.properties);
                p.entity_links.iter().for_each(|link| self.link(link));
            };
            AddItemEntityPacket => |p| self.add_entity(name, p.runtime_entity_id, SeenEntity {
                metadata: p.metadata.clone(),
                hand: p.item_in_hand.clone(),
                ..plain(p.unique_entity_id, "minecraft:item", Vector3f::new(p.position.0, p.position.1, p.position.2))
            });
            AddPaintingPacket => |p| {
                self.add_entity(name, p.runtime_entity_id, plain(p.unique_entity_id, "minecraft:painting", p.position));
            };
            RemoveEntityPacket => |p| {
                self.get_off(|_, vehicle| vehicle == p.unique_entity_id);
                self.entities.retain(|id, entity| {
                    let stays = entity.unique_id != p.unique_entity_id;
                    if !stays {
                        self.gone.insert(*id, (entity.identifier.clone(), Instant::now()));
                    }
                    stays
                });
            };
            MoveEntityAbsolutePacket => |p| if p.runtime_entity_id != self.runtime_id && !self.is_item_frame(p.position) {
                if let Some(entity) = self.entity(name, p.runtime_entity_id) {
                    entity.position = p.position;
                    entity.yaw = p.rotation.y;
                }
            };
            // The server repeats the position of an entity now and then. Geyser passes that on as a move
            // without any change, also for an item frame, which is a block and no entity for Bedrock.
            MoveEntityDeltaPacket => |p| if p.flags != 0 {
                if let Some(entity) = self.entity(name, p.runtime_entity_id) {
                    use MoveEntityDeltaFlag as Flag;
                    let has = |flag: Flag| p.flags & flag.bit() != 0;
                    for (flag, value, new) in [
                        (Flag::HasX, &mut entity.position.x, p.x),
                        (Flag::HasY, &mut entity.position.y, p.y),
                        (Flag::HasZ, &mut entity.position.z, p.z),
                        (Flag::HasYaw, &mut entity.yaw, p.yaw),
                    ] {
                        if has(flag) {
                            *value = new;
                        }
                    }
                }
            };
            SetEntityMotionPacket => |p| if p.runtime_entity_id != self.runtime_id {
                self.check_entity(name, p.runtime_entity_id);
            } else if let Some(body) = &mut self.body {
                body.velocity = p.motion;
            };
            EntityEventPacket => |p| self.check_entity(name, p.runtime_entity_id);
            MobEffectPacket => |p| self.check_entity(name, p.runtime_entity_id);
            DisconnectPacket => |p| self.ended = Some(format!("the server said: {}", p.kick_message));
        }
    }

    fn on_chunk(&mut self, packet: &LevelChunkPacket) {
        let place = format!("the chunk {} {} of dimension {}", packet.chunk_x, packet.chunk_z, packet.dimension_id);
        if packet.dimension_id != self.dimension {
            self.problem(format!("{place} came while the player was in {}", self.dimension));
            return;
        }
        let Some(palette) = &self.palette else {
            self.problem(format!("{place} came before the blocks were known"));
            return;
        };
        match Chunk::read(packet, self.height_of(packet.dimension_id), palette) {
            Ok(mut chunk) => {
                let at = (packet.chunk_x, packet.chunk_z);
                // It has the block entities as they are now
                self.block_entities.retain(|(x, _, z), _| (x >> 4, z >> 4) != at);
                if !self.keeps_blocks {
                    chunk.forget_blocks();
                }
                self.chunks.insert(at, chunk);
            }
            Err(error) => self.problem(format!("{place} is broken: {error:#}")),
        }
    }

    fn set_block(&mut self, (x, y, z): (i32, i32, i32), layer: usize, block: u32) {
        if layer > 1 {
            self.problem(format!("the block at {x} {y} {z} is in the layer {layer}"));
        } else if !self.keeps_blocks {
            // Nobody asks for it
        } else if let (Some(chunk), Some(palette)) = (self.chunks.get_mut(&(x >> 4, z >> 4)), &self.palette) {
            let name = |id| palette.name(id);
            if layer == 0 && chunk.block(x, y, z).is_none_or(|[old, _]| name(old) != name(block)) {
                // The client forgets what belonged to the old block
                self.block_entities.remove(&(x, y, z));
            }
            chunk.set_block((x, y, z), layer, block, palette);
        }
    }

    fn add_entity(&mut self, name: &str, runtime_id: u64, entity: SeenEntity) {
        if runtime_id == self.runtime_id {
            self.problem(format!("{name} has the id of the player itself"));
        }
        let unique_id = entity.unique_id;
        if self.entities.values().any(|other| other.unique_id == unique_id) {
            self.problem(format!("{name} adds {}, but its id already belongs to another entity", entity.identifier));
        }
        self.early.remove(&runtime_id);
        self.entities.insert(runtime_id, entity);
    }

    /// The name of a property with a whole number, and of its value
    pub fn show_property(&self, entity: &str, index: u32, value: i32) -> String {
        match self.properties.get(entity).and_then(|known| known.get(index as usize)) {
            Some(property) => format!("{}={}", property.name, property.show(value)),
            None => format!("{index}={value}"),
        }
    }

    fn set_properties(&mut self, runtime_id: u64, changed: &EntityProperties) {
        let Some(entity) = self.entities.get_mut(&runtime_id) else { return };
        let known = self.properties.get(&entity.identifier).map_or(&[][..], Vec::as_slice);
        let ints = changed.int_properties.iter().map(|it| (it.index, it.value, it.value.to_string()));
        let floats = changed.float_properties.iter().map(|it| (it.index, 0, it.value.to_string()));
        let mut unknown = Vec::new();
        for (index, int, shown) in ints.chain(floats) {
            match known.get(index as usize) {
                Some(property) if property.kind == Property::FLOAT => {
                    entity.properties.insert(property.name.clone(), shown)
                }
                Some(property) => entity.properties.insert(property.name.clone(), property.show(int)),
                None => {
                    unknown.push(format!("{} has no property with the number {index}", entity.identifier));
                    None
                }
            };
        }
        unknown.into_iter().for_each(|problem| self.problem(problem));
    }

    fn link(&mut self, link: &EntityLinkData) {
        let rides = link.link_type != EntityLinkType::Remove;
        // The proxy repeats the links of all passengers when one of them changes, as Java does. Nobody gets off then.
        self.get_off(|rider, vehicle| rider == link.to && !(rides && vehicle == link.from));
        if rides {
            self.vehicles.insert(link.to, link.from);
        }
    }

    /// Riders are drawn on their vehicle, so they are where it was when they get off. The server does not have
    /// to tell that.
    fn get_off(&mut self, gets_off: impl Fn(i64, i64) -> bool) {
        let entities = &mut self.entities;
        self.vehicles.retain(|rider, vehicle| {
            let stays = !gets_off(*rider, *vehicle);
            let place = entities.values().find(|it| it.unique_id == *vehicle).map(|it| it.position);
            if let (false, Some(place)) = (stays, place) {
                entities.values_mut().filter(|it| it.unique_id == *rider).for_each(|it| it.position = place);
            }
            stays
        });
    }

    /// The entity a packet is about. That it exists finds packets with an id that means something else.
    fn entity(&mut self, packet: &str, runtime_id: u64) -> Option<&mut SeenEntity> {
        if !self.entities.contains_key(&runtime_id) {
            let waits = WAIT_FOR_THE_TICK.contains(&packet);
            let why = match self.gone.get(&runtime_id) {
                Some((_, gone)) if waits && gone.elapsed() < LATE => return None,
                Some((entity, _)) => format!("was a {entity} and is gone"),
                None if waits => {
                    self.early.insert(runtime_id, packet.to_owned());
                    return None;
                }
                None => "never appeared".to_owned(),
            };
            self.problem(format!("{packet} is for the entity {runtime_id}, which {why}"));
        }
        self.entities.get_mut(&runtime_id)
    }

    /// They are blocks for Bedrock, but Geyser also passes their movements on, which the game ignores.
    fn is_item_frame(&self, at: Vector3f) -> bool {
        let block = self.block(at.x.floor() as i32, at.y.floor() as i32, at.z.floor() as i32);
        matches!(block, Some("minecraft:frame" | "minecraft:glow_frame"))
    }

    fn check_entity(&mut self, packet: &str, runtime_id: u64) {
        if runtime_id != self.runtime_id {
            self.entity(packet, runtime_id);
        }
    }

    pub fn feet(&self) -> Vector3f {
        Vector3f::new(self.position.x, self.position.y - EYES, self.position.z)
    }

    pub fn knows_chunk_of_player(&self) -> bool {
        let chunk = (self.position.x.floor() as i32 >> 4, self.position.z.floor() as i32 >> 4);
        self.chunks.contains_key(&chunk)
    }

    /// The name of a block, or nothing where no chunk is loaded
    pub fn block(&self, x: i32, y: i32, z: i32) -> Option<&str> {
        Some(self.palette.as_ref()?.name(self.block_id(x, y, z)?))
    }

    pub fn block_id(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        self.layers(x, y, z).map(|[block, _]| block)
    }

    /// The runtime ids of a block and of the water in it
    pub fn layers(&self, x: i32, y: i32, z: i32) -> Option<[u32; 2]> {
        self.chunks.get(&(x >> 4, z >> 4))?.block(x, y, z)
    }

    /// Everything that is in a chunk
    pub fn contents(&self, packet: &LevelChunkPacket) -> anyhow::Result<Contents> {
        let palette = self.palette.as_ref().ok_or_else(|| anyhow::anyhow!("the blocks are not known"))?;
        Contents::read(packet, self.height_of(packet.dimension_id), palette)
    }

    /// Which heights the client has in a dimension
    pub fn height_of(&self, dimension: i32) -> Height {
        Height::of(dimension, self.overworld.unwrap_or(Height::OVERWORLD))
    }

    pub fn item_name(&self, item: &ItemData) -> &str {
        if item.is_air() {
            return "minecraft:air";
        }
        self.item_names.get(&item.runtime_id).map_or("an unknown item", String::as_str)
    }

    pub fn item(&self, container: u32, slot: usize) -> Option<&ItemData> {
        self.containers.get(&container)?.get(slot)
    }

    /// What is in a slot, as its name and count
    pub fn slot(&self, container: u32, slot: usize) -> (&str, u16) {
        self.item(container, slot).map_or(("minecraft:air", 0), |item| (self.item_name(item), item.count))
    }

    pub fn player(&self, name: &str) -> Option<&SeenEntity> {
        self.entities.values().find(|entity| entity.player.as_ref().is_some_and(|(_, other)| other == name))
    }

    /// Entities of a type, such as `minecraft:horse`
    pub fn entities_of<'a>(&'a self, identifier: &'a str) -> impl Iterator<Item = &'a SeenEntity> {
        self.entities.values().filter(move |entity| entity.identifier == identifier)
    }

    pub fn has_ability(&self, ability: Ability) -> bool {
        let layers = self.abilities.iter().flat_map(|it| &it.ability_layers);
        let bit = 1 << ability as u32;
        layers.fold(
            false,
            |has, layer| if layer.abilities_set & bit != 0 { layer.ability_values & bit != 0 } else { has },
        )
    }
}

fn plain(unique_id: i64, identifier: &str, position: Vector3f) -> SeenEntity {
    SeenEntity {
        unique_id,
        identifier: identifier.to_owned(),
        player: None,
        position,
        yaw: 0.0,
        metadata: EntityDataMap::default(),
        hand: ItemData::AIR,
        offhand: ItemData::AIR,
        armor: Vec::new(),
        attributes: BTreeMap::new(),
        properties: BTreeMap::new(),
    }
}

/// An update only has what changed
fn merge(known: &mut EntityDataMap, update: &EntityDataMap) {
    known.entries.extend(update.entries.iter().map(|(id, value)| (*id, value.clone())));
    known.flags.extend(update.flags);
}

impl SeenEntity {
    pub fn name_tag(&self) -> &str {
        match self.metadata.get(entity_data_id::NAME) {
            Some(EntityDataValue::String(name)) => name,
            _ => "",
        }
    }
}
