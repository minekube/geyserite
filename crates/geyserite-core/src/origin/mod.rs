//! Lets the client think that it is somewhere else, for `extras.fix-distance-jitter` and `extras.show-tall-worlds`
//!
//! The client has 32 bits for each coordinate, so far away from 0/0 everything jitters (MCPE-101723). With the option
//! it thinks that it is near 0/0: the session has an offset of whole chunks, and what the client knows is where it is
//! in the world of the server minus this offset.
//!
//! It also can only show some heights of a world, at most those from -512 to 512. In a world that is taller, the offset
//! has a height too, of whole sections. So the heights that the client sees go up and down with the player.
//!
//! The border between both is on the side of the Java server, see [`java`] and [`serverbound`], as only its packets
//! have 64 bits. Everything in the session is where the client has it, and so is what we send to the client. That
//! nothing was forgotten there is written down in [`table`].
//!
//! If the player gets too far away from the 0/0 of the client, or near the end of the heights that it sees, the offset
//! moves. Everything the session knows moves with it, and the client gets the world again. When that is, and where to,
//! is in [`choice`].
//!
//! Every move also goes to another x or z, even if only the height has to change. So nothing in the world of the client
//! has to be replaced by something else, and what it sent before it knew of the move can be told from what it sent after.
//!
//! No Java counterpart. That the border has to be on this side was learned from MyHauteur, which moves the height.
//!
//! No Java counterpart: Geyser always shows the client the real positions.

pub(crate) mod bedrock;
mod budget;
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

use self::budget::Budget;
use self::choice::{Heights, Need};
use self::coordinates::Coordinates;
use self::world::World;
use crate::config::ExtrasConfig;
use crate::entity::class::{Cx, TextDisplayEntity};
use crate::entity::{BedrockAttribute, Entity, Vec3f};
use crate::level::{BedrockDimension, JavaDimension};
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
/// need two of them earlier, except for other heights, which have a [`Budget`].
const MOVE_INTERVAL: u32 = 100;

/// What an entity knows about others. The client may forget it if they aren't there at that moment.
const OTHER_ENTITIES: [u32; 3] = [entity_data_id::LEASH_HOLDER, entity_data_id::TARGET_EID, entity_data_id::OWNER_EID];

/// The offset of a session. There only is one with one of the options.
pub struct Origin {
    /// All numbers of the [`Shift`], so that nobody can see one of them alone
    offset: AtomicU64,
    /// With `extras.fix-distance-jitter`
    keeps_near: bool,
    /// With `extras.show-tall-worlds`
    shows_tall_worlds: bool,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// Only if this world is taller than what the client can show
    heights: Option<Heights>,
    world: World,
    /// Where the client may still think it is, as it doesn't know of the last moves yet. The oldest one first.
    before: Vec<Before>,
    /// How many inputs came from there since the last move
    old_inputs: u32,
    /// How many ticks the client can't cause another move
    rests_for: u32,
    /// What the client can cause before that
    budget: Budget,
    /// Whether the last move was such an early one
    was_early: bool,
    /// The server sends the player to another world, or to another server behind a proxy. The old one doesn't come again.
    leaves_world: bool,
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

/// How many bits of the offset are for x and for z. The others are for the height.
const CHUNK_BITS: u32 = 24;

impl Origin {
    /// Nothing without one of the options
    pub fn new(config: &ExtrasConfig) -> Option<Self> {
        let (keeps_near, shows_tall_worlds) = (config.fix_distance_jitter, config.show_tall_worlds);
        let mut state = State::default();
        state.world.is_kept = keeps_near;
        let origin = Self { offset: AtomicU64::new(0), keeps_near, shows_tall_worlds, state: Mutex::new(state) };
        (keeps_near || shows_tall_worlds).then_some(origin)
    }

    /// What is subtracted from every position of the server
    pub fn offset(&self) -> Shift {
        let bits = self.offset.load(Ordering::Acquire) as i64;
        // The sign has to come along
        let number = |start: u32, length: u32| (bits << (u64::BITS - start - length) >> (u64::BITS - length)) as i32;
        Shift::of_chunks(number(0, CHUNK_BITS), number(CHUNK_BITS, CHUNK_BITS))
            .with_sections(number(2 * CHUNK_BITS, u64::BITS - 2 * CHUNK_BITS))
    }

    /// A world is far smaller than what fits into it, and [`choice`] never gives more
    pub(crate) fn set_offset(&self, offset: Shift) {
        let (x, z) = offset.chunks();
        let number = |number: i32| u64::from(number as u32) & ((1 << CHUNK_BITS) - 1);
        let bits = number(x) | number(z) << CHUNK_BITS | (offset.sections() as u64) << (2 * CHUNK_BITS);
        self.offset.store(bits, Ordering::Release);
        debug_assert_eq!(self.offset(), offset);
    }

    /// The player is in this world now. Whether the client can't show all of it.
    pub fn enter_world(&self, world: &JavaDimension, client: BedrockDimension) -> bool {
        let heights = Heights::new(world, client).filter(|_| self.shows_tall_worlds);
        let mut state = self.state.lock();
        state.heights = heights;
        state.leaves_world = false;
        state.world.is_kept = self.can_move_in(&state);
        heights.is_some()
    }

    /// Whether something in this world can have to come again. As long as there still is an offset, the next teleport can
    /// end that.
    fn can_move_in(&self, state: &State) -> bool {
        self.keeps_near || state.heights.is_some() || !self.offset().is_none()
    }

    fn heights(&self) -> Option<Heights> {
        self.state.lock().heights
    }

    /// Whether the client can have a block at this height, where the client has it. Without the options it gets all of
    /// them, as in Geyser.
    pub fn shows(&self, y: i32) -> bool {
        self.heights().is_none_or(|heights| heights.shows(y))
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

    /// The connection goes back to the configuration, and another world follows
    pub fn leave_world(&self) {
        let mut state = self.state.lock();
        state.leaves_world = true;
        state.waiting = Vec::new();
    }

    /// The player goes to another world
    pub fn forget_world(&self) {
        let mut state = self.state.lock();
        state.heights = None;
        state.world.clear();
        state.before.clear();
        state.waiting = Vec::new();
    }

    pub fn attributes_sent(&self, geyser_id: u64, attributes: &[BedrockAttribute]) {
        let mut state = self.state.lock();
        if !state.world.is_kept {
            return;
        }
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
        if !state.world.is_kept {
            return;
        }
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
        let mut state = self.state.lock();
        if state.world.is_kept {
            state.entities.entry(passenger).or_default().link = Some(link);
        }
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
        origin.state.lock().was_early = false;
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
        target(PositionElement::Y, packet.position.y, real[1]),
        target(PositionElement::Z, packet.position.z, real[2]),
    ];
    let heights = origin.heights();
    if !session.is_spawned() {
        // After a death in the same world the client still has it, and only other heights are something else there
        let has_other_heights = heights.is_some_and(|it| it.best(real[1]) != offset.sections());
        let is_taken = has_other_heights && !session.chunk_cache().read().is_empty();
        // Otherwise it has nothing yet, so every place is free
        let taken: &[_] = if is_taken { &[[from[0], from[2]]] } else { &[] };
        return choose_from(origin, real, taken);
    }
    let [x, _, z] = origin.to_client().point(real);
    let (from, to) = ([from[0], from[2]], [x, z]);
    let is_far = origin.keeps_near && (choice::is_too_far(to) || choice::is_worth_it(offset, from, to));
    let is_out = heights.is_some_and(|it| it.need(offset.sections(), real[1]) != Need::No);
    // The client needs all chunks again anyway
    let could_go_home = !origin.keeps_near
        && !offset.is_none()
        && choice::distance(from, to) >= choice::SEPARATION
        && heights.is_none_or(|it| it.best(real[1]) == 0);
    if is_far || is_out || could_go_home {
        choose(session, origin, real)
    } else {
        None
    }
}

/// Another offset for a player at this position of the server
fn choose(session: &GeyserSession, origin: &Origin, real: [f64; 3]) -> Option<Shift> {
    let mut taken: Vec<_> = origin.state.lock().before.iter().map(|before| before.position).collect();
    let position = session.player_entity().position().to_f64();
    taken.push([position[0], position[2]]);
    let new = choose_from(origin, real, &taken);
    let needs_heights = || origin.heights().is_some_and(|it| it.need(origin.offset().sections(), real[1]) != Need::No);
    if new.is_some() || !needs_heights() {
        return new;
    }
    // Without the right heights there would be nothing to stand on. That is worse than a packet from before so many moves
    // at a wrong place, so the oldest ones don't count anymore.
    let (forgotten, new) = (1..taken.len()).find_map(|it| Some((it, choose_from(origin, real, &taken[it..])?)))?;
    origin.state.lock().before.drain(..forgotten);
    Some(new)
}

fn choose_from(origin: &Origin, [x, y, z]: [f64; 3], taken: &[[f64; 2]]) -> Option<Shift> {
    let sections = origin.heights().map_or(0, |heights| heights.best(y));
    let choose = if origin.keeps_near { choice::choose } else { choice::choose_beside };
    // Whoever comes back to the usual heights should find their real x and z free, to have everything as usual again. That
    // is where they are or at the spawn.
    let beside = (sections != 0).then(|| choose([x, z], &[taken, &[[x, z], [0.0, 0.0]]].concat())).flatten();
    let place = beside.or_else(|| choose([x, z], taken))?;
    Some(place.with_sections(sections)).filter(|new| *new != origin.offset())
}

/// Called after every input of the client
fn after_input(session: &GeyserSession, origin: &Origin) {
    let player = session.player_entity();
    let position = player.position().to_f64();
    let offset = origin.offset();
    let real = offset.point(position);
    let is_too_far = origin.keeps_near && choice::is_too_far([position[0], position[2]]);
    let needs_heights = origin.heights().map_or(Need::No, |it| it.need(offset.sections(), real[1]));
    if !is_too_far && needs_heights == Need::No || !can_move(session, origin, needs_heights) {
        return;
    }
    let Some(new) = choose(session, origin, real) else { return };
    move_offset(session, origin, new);
    let entities = session.entity_cache().read().len();
    {
        let mut state = origin.state.lock();
        state.was_early = state.rests_for > 0;
        if state.was_early {
            state.budget.moved(entities);
        }
        state.rests_for = MOVE_INTERVAL;
    }
    show_player(session);
    show_world(session, origin);
}

/// Whether nothing would end that the player is doing. A few blocks more don't matter, unless they are about to leave the
/// heights that the client has. Then it closes what is open.
fn can_move(session: &GeyserSession, origin: &Origin, needs_heights: Need) -> bool {
    let entities = session.entity_cache().read().len();
    let is_settled = {
        let mut state = origin.state.lock();
        let is_in_time = state.rests_for == 0 || needs_heights != Need::No && state.budget.has_enough_for(entities);
        state.before.is_empty() && !state.leaves_world && is_in_time
    };
    let has_nothing_open = || session.open_inventory().is_none() && !session.is_closing_inventory();
    is_settled
        && session.is_spawned()
        && session.unconfirmed_teleport().is_none()
        && (needs_heights == Need::Now || has_nothing_open())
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
    tracing::debug!("The client gets another 0/0, with its heights {} blocks up", new.sections() * 16);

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
    let shown = session.bedrock_dimension_type();
    for _ in 0..most {
        let Some(position) = origin.state.lock().waiting.pop() else { return };
        let (chunk, all) = {
            let cache = session.chunk_cache().read();
            let min_y = cache.chunk_min_y();
            (cache.chunk(position), min_y..min_y + cache.chunk_height_y() as i32)
        };
        // The server can have taken it back
        let Some(chunk) = chunk else { continue };
        let first = all.start.max(shown.min_y >> 4);
        let sections = first..all.end.min(shown.max_y() >> 4).max(first);
        let packet = origin.state.lock().world.chunk(position, &chunk, all.start, sections.clone());
        JavaLevelChunkWithLightTranslator::show_again(session, packet, sections);
    }
}

/// Called every tick
pub fn tick(session: &GeyserSession, origin: &Origin) {
    let most = {
        let mut state = origin.state.lock();
        state.rests_for = state.rests_for.saturating_sub(1);
        state.holds_for = state.holds_for.saturating_sub(1);
        state.ticks = state.ticks.wrapping_add(1);
        let is_done = state.waiting.is_empty() && state.before.is_empty();
        if is_done && state.world.is_kept && !origin.can_move_in(&state) {
            state.world.stop_keeping();
            state.entities = HashMap::new();
        }
        state.waiting.len().min(CHUNKS_PER_TICK)
    };
    if most > 0 && session.upstream().read().unsent_bytes() < MAX_UNSENT {
        let most = {
            let mut state = origin.state.lock();
            if state.was_early {
                state.budget.take_chunks(most)
            } else {
                most
            }
        };
        send_chunks(session, origin, most);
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
