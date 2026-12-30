//! Keeps the client near the 0/0 of its world, for `extras.fix-distance-jitter`
//!
//! The client has 32 bits for each coordinate, so far away from 0/0 everything jitters (MCPE-101723). With the option
//! it thinks that it is near 0/0: the session has an offset of whole chunks, and what the client knows is where it is
//! in the world of the server minus this offset.
//!
//! The border between both is on the side of the Java server, see [`java`] and [`serverbound`], as only its packets
//! have 64 bits. Everything in the session is where the client has it, and so is what we send to the client. That
//! nothing was forgotten there is written down in [`table`].
//!
//! If the player gets too far away from the 0/0 of the client, the offset moves. Everything the session knows moves
//! with it, and the client gets the world again. When that is, and where to, is in [`choice`].
//!
//! No Java counterpart. That the border has to be on this side was learned from MyHauteur, which moves the height.

pub(crate) mod bedrock;
mod choice;
mod coordinates;
mod java;
mod serverbound;
mod shift;
#[cfg(test)]
mod table;
#[cfg(test)]
mod tests;
mod world;

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};

use bedrock_protocol_rs::packet::{EntityLinkType, MobEffectEvent, MobEffectPacket};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use bytes::Bytes;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::{ClientboundPlayerPositionPacket, PositionElement};
use geyserite_protocol_java::{MinecraftPacket, ProtocolState};
use parking_lot::Mutex;

pub use java::JavaPositions;
pub use shift::Shift;

use self::coordinates::Coordinates;
use self::world::World;
use crate::entity::class::{Cx, TextDisplayEntity};
use crate::entity::{BedrockAttribute, Entity, Vec3f};
use crate::network::java_packet::{self, JavaPacketError};
use crate::session::cache::LodestonePos;
use crate::session::GeyserSession;
use crate::translator::protocol::java::level_chunk_with_light::JavaLevelChunkWithLightTranslator;
use crate::translator::protocol::java::set_default_spawn_position::JavaSetDefaultSpawnPositionTranslator;
use crate::translator::protocol::java::set_entity_data::JavaSetEntityDataTranslator;
use crate::translator::protocol::java::set_passengers::send_entity_link;
use crate::translator::PacketTranslator;
use crate::util::chunk::update_chunk_position;

/// The chunks around the player that come at once after a move, so that there is always something to stand on
const FIRST_CHUNKS: usize = 5 * 5;
/// The others come one after the other, nearest first. With 20 ticks a second a view of 10 chunks takes a second.
const CHUNKS_PER_TICK: usize = 24;
/// No more chunks while so many bytes still wait for the client
const MAX_UNSENT: usize = 512 << 10;
/// After so many inputs from before the move, the client is moved once more. That is one second.
const RESEND_AFTER: u32 = 20;
/// The client itself can only cause a move this many ticks after its last one, which is five seconds. In a vehicle it
/// can claim to be anywhere, and every move costs much more than the packet that causes it. Nobody is fast enough to
/// need two of them earlier.
const MOVE_INTERVAL: u32 = 100;

/// What an entity knows about others. The client may forget it if they aren't there at that moment.
const OTHER_ENTITIES: [u32; 3] = [entity_data_id::LEASH_HOLDER, entity_data_id::TARGET_EID, entity_data_id::OWNER_EID];

/// The offset of a session. There only is one with the option.
#[derive(Default)]
pub struct Origin {
    /// Both numbers of the [`Shift`], so that nobody can see one of them alone
    offset: AtomicU64,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    world: World,
    /// Where the client may still think it is, as it doesn't know of the last moves yet. The oldest one first.
    before: Vec<Before>,
    /// How many inputs came from there since the last move
    old_inputs: u32,
    /// How many ticks the client can't cause another move
    rests_for: u32,
    /// How many ticks a vehicle can't fall through the ground
    holds_for: u32,
    /// How many inputs came from below the ground since the last move
    falls: u32,
    /// The chunks that the client still has to get again, the next one last
    waiting: Vec<(i32, i32)>,
    /// What the client was told about every entity, and nobody else remembers
    entities: HashMap<u64, Known>,
    /// How many ticks the session lasts already
    ticks: u32,
    /// The lodestones that the client knows, where they are for the server
    lodestones: BTreeMap<i32, LodestonePos>,
    coordinates: Coordinates,
}

/// What the client knows of an entity
#[derive(Clone, Default)]
pub struct Known {
    pub attributes: Vec<BedrockAttribute>,
    /// The duration ends in the tick with this number
    pub effects: Vec<MobEffectPacket>,
    /// How it sits on its vehicle. Not every passenger is there on the client, so the first one there may not steer.
    link: Option<EntityLinkType>,
}

struct Before {
    offset: Shift,
    /// Where the player was then
    position: [f64; 2],
}

impl Origin {
    /// What is subtracted from every position of the server
    pub fn offset(&self) -> Shift {
        let bits = self.offset.load(Ordering::Acquire);
        Shift::of_chunks((bits >> 32) as i32, bits as i32)
    }

    pub(crate) fn set_offset(&self, offset: Shift) {
        let (x, z) = offset.chunks();
        self.offset.store(u64::from(x as u32) << 32 | u64::from(z as u32), Ordering::Release);
    }

    /// From the world of the server to the one of the client
    pub fn to_client(&self) -> Shift {
        self.offset().inverse()
    }

    fn receive(&self, packet: &mut impl JavaPositions) {
        let by = self.to_client();
        if !by.is_none() {
            packet.shift(by);
        }
        packet.remember(&mut self.state.lock().world);
    }

    /// The player goes to another world
    pub fn forget_world(&self) {
        let mut state = self.state.lock();
        state.world.clear();
        state.before.clear();
        state.waiting = Vec::new();
    }

    pub fn attributes_sent(&self, geyser_id: u64, attributes: &[BedrockAttribute]) {
        let mut state = self.state.lock();
        let known = &mut state.entities.entry(geyser_id).or_default().attributes;
        for attribute in attributes {
            match known.iter_mut().find(|known| known.name == attribute.name) {
                Some(known) => *known = *attribute,
                None => known.push(*attribute),
            }
        }
    }

    pub fn effect_sent(&self, packet: &MobEffectPacket) {
        let mut state = self.state.lock();
        let ticks = state.ticks;
        let known = &mut state.entities.entry(packet.runtime_entity_id).or_default().effects;
        known.retain(|known| known.effect_id != packet.effect_id);
        if packet.event != MobEffectEvent::Remove {
            // Less than 0 is forever
            let ends = if packet.duration < 0 { -1 } else { packet.duration.saturating_add_unsigned(ticks) };
            known.push(MobEffectPacket { duration: ends, event: MobEffectEvent::Add, ..packet.clone() });
        }
    }

    pub fn sits_as(&self, passenger: u64, link: EntityLinkType) {
        self.state.lock().entities.entry(passenger).or_default().link = Some(link);
    }

    /// What the client has to be told again about an entity. The effects have the duration that is left.
    pub fn known(&self, geyser_id: u64) -> Known {
        let state = self.state.lock();
        let mut known = state.entities.get(&geyser_id).cloned().unwrap_or_default();
        known.effects.retain_mut(|effect| {
            if effect.duration < 0 {
                return true;
            }
            effect.duration = effect.duration.saturating_sub_unsigned(state.ticks);
            effect.duration > 0
        });
        known
    }

    pub fn entity_removed(&self, geyser_id: u64) {
        self.state.lock().entities.remove(&geyser_id);
    }

    pub fn lodestone_sent(&self, tracking_id: i32, position: &LodestonePos) {
        self.state.lock().lodestones.insert(tracking_id, position.clone());
    }

    /// Moves the positions in a packet for the Java server to where they are there
    pub fn send(&self, session: &GeyserSession, packet: &mut RawPacket) {
        let offset = self.offset();
        if !offset.is_none() && session.java_state() == Some(ProtocolState::Game) {
            serverbound::shift(packet, offset);
        }
    }

    /// Somebody else uses the action bar, so the coordinates are not shown for a while
    pub fn action_bar_is_used(&self) {
        self.state.lock().coordinates.wait();
    }
}

/// Reads a packet of the Java server, with every position where the client has it
#[inline]
pub fn read<P: MinecraftPacket + JavaPositions>(
    session: &GeyserSession,
    data: &mut Bytes,
) -> Result<P, JavaPacketError> {
    let mut packet = java_packet::read::<P>(data)?;
    if let Some(origin) = session.origin() {
        origin.receive(&mut packet);
    }
    Ok(packet)
}

/// Translates a teleport of the server, which can move the offset
pub fn teleport(
    session: &GeyserSession,
    mut packet: ClientboundPlayerPositionPacket,
    translate: impl FnOnce(ClientboundPlayerPositionPacket),
) {
    let Some(origin) = session.origin() else { return translate(packet) };
    let player = session.player_entity();
    // Java ignores it in a vehicle
    let new = (!player.is_in_vehicle()).then(|| offset_for_teleport(session, origin, &packet)).flatten();
    if let Some(new) = new {
        move_offset(session, origin, new);
    }
    packet.shift(origin.to_client());
    translate(packet);
    if new.is_some() {
        show_world(session, origin);
    }
}

fn offset_for_teleport(
    session: &GeyserSession,
    origin: &Origin,
    packet: &ClientboundPlayerPositionPacket,
) -> Option<Shift> {
    let offset = origin.offset();
    let from = session.player_entity().position().to_f64();
    let real = offset.point(from);
    let target = |element, value: f64, real: f64| if packet.relatives.contains(element) { value + real } else { value };
    let real = [
        target(PositionElement::X, packet.position.x, real[0]),
        target(PositionElement::Z, packet.position.z, real[2]),
    ];
    if !session.is_spawned() {
        // The client has nothing yet, so every place is free
        return choice::choose(real, &[]).filter(|new| *new != offset);
    }
    let [x, _, z] = origin.to_client().point([real[0], 0.0, real[1]]);
    let (from, to) = ([from[0], from[2]], [x, z]);
    if !choice::is_too_far(to) && !choice::is_worth_it(offset, from, to) {
        return None;
    }
    choose(session, origin, real)
}

/// Another offset for a player at this position of the server
fn choose(session: &GeyserSession, origin: &Origin, real: [f64; 2]) -> Option<Shift> {
    let mut taken: Vec<_> = origin.state.lock().before.iter().map(|before| before.position).collect();
    let position = session.player_entity().position().to_f64();
    taken.push([position[0], position[2]]);
    choice::choose(real, &taken).filter(|new| *new != origin.offset())
}

/// Called after every input of the client
fn after_input(session: &GeyserSession, origin: &Origin) {
    let player = session.player_entity();
    let position = player.position().to_f64();
    if !choice::is_too_far([position[0], position[2]]) || !can_move(session, origin) {
        return;
    }
    let real = origin.offset().point(position);
    let Some(new) = choose(session, origin, [real[0], real[2]]) else { return };
    move_offset(session, origin, new);
    origin.state.lock().rests_for = MOVE_INTERVAL;
    show_player(session);
    show_world(session, origin);
}

/// Whether nothing would end that the player is doing. A few blocks more don't matter.
fn can_move(session: &GeyserSession, origin: &Origin) -> bool {
    let is_settled = {
        let state = origin.state.lock();
        state.before.is_empty() && state.rests_for == 0
    };
    is_settled
        && session.is_spawned()
        && session.unconfirmed_teleport().is_none()
        && session.open_inventory().is_none()
        && !session.is_closing_inventory()
        && session.player_entity().bed_position().is_none()
        && !crate::entity::spectate::EntitySpectateHelper::is_spectating(session)
}

/// Moves everything in the session, but tells the client nothing about it
fn move_offset(session: &GeyserSession, origin: &Origin, new: Shift) {
    // They belong to the old one
    session.flush_queued_immediately_packets();
    let old = origin.offset();
    let position = session.player_entity().position().to_f64();
    let by = old.then(new.inverse());
    {
        let mut state = origin.state.lock();
        if session.is_spawned() {
            state.before.push(Before { offset: old, position: [position[0], position[2]] });
        } else {
            state.before.clear();
        }
        state.old_inputs = 0;
        state.world.shift(by);
    }
    origin.set_offset(new);
    tracing::debug!("The client gets another 0/0");

    session.shift_positions(by);
    let entities = session.entity_cache().read().all_entities();
    for entity in entities {
        let cx = Cx::new(session, entity.as_ref());
        cx.class().shift(cx, by);
        entity.base().shift_parked_vehicle(by);
    }
    let player = session.player_entity();
    player.base().set_position(by.vec(player.position()));
    if let Some(mut teleport) = session.unconfirmed_teleport() {
        teleport.position = by.vec(teleport.position);
        teleport.adjusted_position = by.vec(teleport.adjusted_position);
        session.set_unconfirmed_teleport(Some(teleport));
    }
}

/// Tells the client where the player is, who goes on as before
///
/// A vehicle only glides there, and takes the player with it. So they get off, until [`show_vehicle`] or
/// [`show_entities`]. The server doesn't notice.
fn show_player(session: &GeyserSession) {
    let player = session.player_entity();
    if let Some(vehicle) = player.vehicle_entity(session) {
        send_entity_link(session, vehicle.geyser_id(), player.geyser_id(), EntityLinkType::Remove);
    }
    let base = player.base();
    player.move_absolute(
        session,
        player.position(),
        base.yaw(),
        base.pitch(),
        base.head_yaw(),
        base.is_on_ground(),
        true,
    );
    // The client stops in a teleport
    player.send_motion(session);
}

/// Shows what the player sits on where it is now, with everybody on it
fn show_vehicle(session: &GeyserSession) {
    if let Some(vehicle) = session.player_entity().vehicle_entity(session) {
        show_again(session, vehicle.as_ref());
        show_passengers(session, vehicle.as_ref());
        // It can be a passenger itself
        if let Some(below) = vehicle.base().vehicle() {
            session.with_entity(below, |below| show_passengers(session, below));
        }
        let id = EntityDataValue::Long(vehicle.geyser_id() as i64);
        let entities = session.entity_cache().read().all_entities();
        for entity in entities {
            let its = OTHER_ENTITIES.map(|data| entity.base().get_entity_data(data));
            if its.iter().flatten().any(|it| *it == id) {
                show_relations(session, entity.as_ref());
            }
        }
    }
}

fn show_again(session: &GeyserSession, entity: &dyn Entity) {
    let cx = Cx::new(session, entity);
    cx.class().show_again(cx);
    session.camera_view().on_entity_respawned(entity);
    crate::entity::spectate::EntitySpectateHelper::on_entity_respawned(session, entity);
}

fn show_relations(session: &GeyserSession, entity: &dyn Entity) {
    entity.base().repeat_entity_data(&OTHER_ENTITIES);
    Cx::new(session, entity).update_bedrock_metadata();
}

fn show_passengers(session: &GeyserSession, vehicle: &dyn Entity) {
    for passenger in vehicle.base().passengers() {
        let link = session.origin().and_then(|origin| origin.known(passenger).link);
        send_entity_link(session, vehicle.geyser_id(), passenger, link.unwrap_or(EntityLinkType::Passenger));
        session.with_entity(passenger, |passenger| {
            let cx = Cx::new(session, passenger);
            // The text is attached to the vehicle, which wasn't there for a moment
            if let Some(text) = cx.class().find::<TextDisplayEntity>() {
                text.mark_dirty();
                cx.update_bedrock_metadata();
            }
        });
    }
}

/// Shows all entities where they are now. The chunk around the player has to be there already, because the client moves
/// what the player steers by itself, and lets it fall as long as there is no ground.
fn show_entities(session: &GeyserSession) {
    let mut entities = session.entity_cache().read().all_entities();
    entities.retain(|entity| entity.base().is_valid());
    for entity in &entities {
        show_again(session, entity.as_ref());
    }
    // Now that all of them are there again, they can belong together
    for entity in &entities {
        show_relations(session, entity.as_ref());
        show_passengers(session, entity.as_ref());
    }
    let player = session.player_entity();
    show_passengers(session, player);
    player.show_shoulder_parrots_again(session);
}

/// Sends everything to the client that it had before the move
fn show_world(session: &GeyserSession, origin: &Origin) {
    let player = session.player_entity();
    let (x, y, z) = player.position().block();
    update_chunk_position(session, x, y, z);

    let center = (x >> 4, z >> 4);
    // The server tells us to forget everything that is farther away
    let view = session.server_render_distance().max(2) + 2;
    let distance = |(x, z): (i32, i32)| x.abs_diff(center.0).max(z.abs_diff(center.1));
    let mut waiting: Vec<_> = session.chunk_cache().read().positions().collect();
    waiting.retain(|chunk| distance(*chunk) <= view as u32);
    waiting.sort_by_key(|chunk| std::cmp::Reverse(distance(*chunk)));
    origin.state.lock().waiting = waiting;
    send_chunks(session, origin, FIRST_CHUNKS);

    show_entities(session);

    let (spawn, last_death, metadata) = {
        let world = &origin.state.lock().world;
        (world.spawn.clone(), world.last_death.clone(), world.metadata())
    };
    if let Some(spawn) = spawn {
        JavaSetDefaultSpawnPositionTranslator.translate(session, spawn);
    }
    if last_death.is_some() {
        player.set_last_death_position(session, last_death.as_ref());
        player.update_bedrock_metadata(session);
    }
    for packet in metadata {
        JavaSetEntityDataTranslator.translate(session, packet);
    }
    session.waypoint_cache().show_again(session);
    let lodestones = origin.state.lock().lodestones.clone();
    for (tracking_id, position) in lodestones {
        session.send_lodestone_update(tracking_id, &position);
    }
    session.update_show_coordinates();
}

/// Sends the next chunks that wait
fn send_chunks(session: &GeyserSession, origin: &Origin, most: usize) {
    for _ in 0..most {
        let Some(position) = origin.state.lock().waiting.pop() else { return };
        let (chunk, min_y) = {
            let cache = session.chunk_cache().read();
            (cache.chunk(position), cache.chunk_min_y())
        };
        // The server can have taken it back
        let Some(chunk) = chunk else { continue };
        let packet = origin.state.lock().world.chunk(position, &chunk, min_y);
        JavaLevelChunkWithLightTranslator.translate(session, packet);
    }
}

/// Called every tick
pub fn tick(session: &GeyserSession, origin: &Origin) {
    let is_waiting = {
        let mut state = origin.state.lock();
        state.rests_for = state.rests_for.saturating_sub(1);
        state.holds_for = state.holds_for.saturating_sub(1);
        state.ticks = state.ticks.wrapping_add(1);
        !state.waiting.is_empty()
    };
    if is_waiting && session.upstream().read().unsent_bytes() < MAX_UNSENT {
        send_chunks(session, origin, CHUNKS_PER_TICK);
    }
    coordinates::tick(session, origin);
}

/// Where the client has something that is at this position for the server
pub fn seen_position(session: &GeyserSession, position: Vec3f) -> Vec3f {
    session.origin().map_or(position, |origin| origin.to_client().vec(position))
}

/// Where something is in the world of the server
pub fn real_position(session: &GeyserSession, position: Vec3f) -> Vec3f {
    session.origin().map_or(position, |origin| origin.offset().vec(position))
}
