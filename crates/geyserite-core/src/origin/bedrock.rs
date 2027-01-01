//! The positions in the packets of the client
//!
//! They already are where the session has everything, except for those that the client sent before it knew that its
//! 0/0 moved. Every packet that we read has to say here what is a position in it.
//!
//! No Java counterpart: Geyser always shows the client the real positions.

use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::{Vector3f, Vector3i};

use super::{Before, Origin, Shift, RESEND_AFTER};
use crate::entity::Vec3f;
use crate::level::physics::{BoundingBox, CollisionManager};
use crate::session::GeyserSession;
use crate::translator::protocol::bedrock::*;

/// So many ticks after a move, and after each fall, a vehicle can't fall through the ground
const HOLD_VEHICLE: u32 = 40;
/// Some blocks are up to a quarter lower on Bedrock than on Java. A fall is this deep after three ticks.
const IN_THE_GROUND: f64 = 0.3;
/// Nobody falls that far until the client gets the vehicle back
const TOO_DEEP: f64 = 32.0;
/// The client gets the vehicle back after so many inputs from below. Mostly the ground is there by then.
const CATCH_AFTER: u32 = 5;
/// Who is still in the ground then may be right about it
const MAX_FALLS: u32 = 100;

/// A packet of the client
pub trait ClientPositions {
    /// Moves everything in it that is a place in the world
    fn shift(&mut self, by: Shift);

    /// Something in it that is near the player
    fn place(&self) -> Option<[f64; 2]>;

    /// Called before the packet is translated
    fn before(&mut self, session: &GeyserSession, origin: &Origin) {
        if let Some(by) = self.place().and_then(|place| origin.way_from(session, place)) {
            self.shift(by);
        }
    }

    /// Called after the packet was translated
    fn after(_session: &GeyserSession, _origin: &Origin) {}
}

impl Origin {
    /// How to bring something to its place that the client sent before the last move, or nothing if it knew of it
    fn way_from(&self, session: &GeyserSession, place: [f64; 2]) -> Option<Shift> {
        let state = self.state.lock();
        let distance = |before: &&Before| super::choice::distance(before.position, place);
        let nearest = state.before.iter().min_by(|a, b| distance(a).total_cmp(&distance(b)))?;
        let player = session.player_entity().position().to_f64();
        let is_old = distance(&nearest) < super::choice::distance([player[0], player[2]], place);
        is_old.then(|| nearest.offset.then(self.to_client()))
    }
}

macro_rules! no_positions {
    ($($packet:ident),* $(,)?) => {
        $(impl ClientPositions for $packet {
            /// No Java counterpart, and nothing to move
            #[inline(always)]
            fn shift(&mut self, _by: Shift) {}

            #[inline(always)]
            fn place(&self) -> Option<[f64; 2]> {
                None
            }
        })*
    };
}

no_positions! {
    AnimatePacket, BookEditPacket, CommandRequestPacket, ContainerClosePacket, EmotePacket, EntityEventPacket, HeldSlot,
    ItemStackRequestPacket, ModalFormResponsePacket, PacketViolationWarningPacket,
    PositionTrackingDBClientRequestPacket, RequestChunkRadiusPacket, RequestPermissionsPacket,
    ServerSettingsRequestPacket, ServerboundEntityPickRequestPacket, ServerboundFilterTextPacket,
    ServerboundSetLocalPlayerAsInitializedPacket, SetDefaultGameTypePacket, SetDifficultyPacket,
    SetPlayerGameTypePacket, SetPlayerInventoryOptionsPacket, ShowCreditsPacket, TextPacket,
    // Nobody reads where it points to
    ServerboundInteractPacket,
    // Only says that the player wants to respawn
    RespawnPacket,
}

macro_rules! block {
    ($($packet:ident { $x:ident, $y:ident, $z:ident }),* $(,)?) => {
        $(impl ClientPositions for $packet {
            fn shift(&mut self, by: Shift) {
                (self.$x, self.$y, self.$z) = by.block((self.$x, self.$y, self.$z));
            }

            fn place(&self) -> Option<[f64; 2]> {
                Some([self.$x, self.$z].map(f64::from))
            }
        })*
    };
}

block! {
    ServerboundBlockPickRequestPacket { x, y, z },
    ServerboundToggleCrafterSlotRequestPacket { x, y, z },
    ServerboundLecternUpdatePacket { block_x, block_y, block_z },
    ServerboundCommandBlockUpdatePacket { block_x, block_y, block_z },
}

impl ClientPositions for PlayerActionPacket {
    fn shift(&mut self, by: Shift) {
        move_block(by, &mut self.block_position);
        move_block(by, &mut self.result_position);
    }

    fn place(&self) -> Option<[f64; 2]> {
        Some(of_block(&self.block_position))
    }
}

/// The position on the block is relative to it
impl ClientPositions for InventoryTransactionPacket {
    fn shift(&mut self, by: Shift) {
        move_block(by, &mut self.block_position);
        move_point(by, &mut self.player_position);
        move_point(by, &mut self.head_position);
    }

    fn place(&self) -> Option<[f64; 2]> {
        let is_release = self.transaction_type == InventoryTransactionType::ItemRelease;
        let position = if is_release { &self.head_position } else { &self.player_position };
        Some([position.x, position.z].map(f64::from))
    }
}

impl ClientPositions for LevelSoundEventPacket {
    fn shift(&mut self, by: Shift) {
        move_point(by, &mut self.position);
        self.fire_at_position.iter_mut().for_each(|position| move_point(by, position));
    }

    fn place(&self) -> Option<[f64; 2]> {
        Some([self.position.x, self.position.z].map(f64::from))
    }
}

/// The offset and the size of the structure are relative to the block
impl ClientPositions for StructureBlockUpdatePacket {
    fn shift(&mut self, by: Shift) {
        move_block(by, &mut self.block_position);
    }

    fn place(&self) -> Option<[f64; 2]> {
        Some(of_block(&self.block_position))
    }
}

impl ClientPositions for StructureTemplateDataRequestPacket {
    fn shift(&mut self, by: Shift) {
        move_block(by, &mut self.position);
    }

    fn place(&self) -> Option<[f64; 2]> {
        Some(of_block(&self.position))
    }
}

/// A sign that was edited. Only the position in its NBT is read.
impl ClientPositions for BlockEntityDataPacket {
    fn shift(&mut self, by: Shift) {
        move_block(by, &mut self.block_position);
        let tag: Result<nbtx::Value, _> = nbtx::from_net_bytes(&mut self.data.as_slice());
        let Ok(nbtx::Value::Compound(mut tag)) = tag else { return };
        for (key, value) in [("x", self.block_position.x), ("y", self.block_position.y), ("z", self.block_position.z)] {
            tag.insert(key.to_string(), nbtx::Value::Int(value));
        }
        if let Ok(data) = nbtx::to_net_bytes(&nbtx::Value::Compound(tag)) {
            self.data = data;
        }
    }

    fn place(&self) -> Option<[f64; 2]> {
        Some(of_block(&self.block_position))
    }
}

impl ClientPositions for PlayerAuthInputPacket {
    fn shift(&mut self, by: Shift) {
        self.position = by.vec(self.position.into()).into();
        for action in &mut self.player_actions {
            action.block_position = by.block(action.block_position);
        }
        if let Some(transaction) = &mut self.item_use_transaction {
            move_block(by, &mut transaction.item_use.block_position);
            move_point(by, &mut transaction.item_use.player_position);
        }
    }

    fn place(&self) -> Option<[f64; 2]> {
        Some([self.position.0, self.position.2].map(f64::from))
    }

    fn before(&mut self, session: &GeyserSession, origin: &Origin) {
        let Some(place) = self.place().filter(|_| origin.is_moving()) else {
            origin.hold_vehicle(session, self);
            return;
        };
        let Some(by) = origin.way_from(session, place) else {
            // The client knows of the move now
            {
                let mut state = origin.state.lock();
                state.before.clear();
                state.holds_for = HOLD_VEHICLE;
                state.falls = 0;
            }
            origin.hold_vehicle(session, self);
            return;
        };
        self.shift(by);
        // The next teleport brings the client back to where it was at the move. So for the server the player waits
        // there, instead of going back afterwards. With a teleport of the server nothing counts anyway.
        if session.unconfirmed_teleport().is_none() {
            let player = session.player_entity();
            let vehicle = player.vehicle_entity(session);
            let waits_at: Vec3f = vehicle.map_or_else(
                || player.bedrock_position(session),
                |vehicle| vehicle.position().up(vehicle.bedrock_offset()),
            );
            self.position = waits_at.into();
            let inputs = {
                let mut state = origin.state.lock();
                state.old_inputs += 1;
                state.old_inputs
            };
            if inputs % RESEND_AFTER == 0 {
                super::show_player(session);
                super::show_vehicle(session);
            }
        }
    }

    fn after(session: &GeyserSession, origin: &Origin) {
        super::after_input(session, origin);
    }
}

impl Origin {
    /// Whether the client doesn't know of the last move yet
    fn is_moving(&self) -> bool {
        !self.state.lock().before.is_empty()
    }

    /// The client moves what the player steers by itself. Before it has read the chunks it finds no ground there and
    /// lets it fall, and the Java server believes that sooner or later. Without a vehicle the collision manager notices.
    fn hold_vehicle(&self, session: &GeyserSession, input: &mut PlayerAuthInputPacket) {
        if self.state.lock().holds_for == 0 {
            return;
        }
        let Some(vehicle) = session.player_entity().vehicle_entity(session) else { return };
        let stays_at = vehicle.position().up(vehicle.bedrock_offset());
        let down = f64::from(input.position.1 - stays_at.y);
        if !(-TOO_DEEP..0.0).contains(&down) {
            return;
        }
        // From a bit higher, as it already is in the ground a little after the first ticks. Only what is right below the
        // middle counts, and no wall next to it.
        let [x, y, z] = [input.position.0, vehicle.position().y, input.position.2].map(f64::from);
        let (above, size) = (2.0 * IN_THE_GROUND, 0.1);
        let feet = BoundingBox::new(x, y + above + size / 2.0, z, size, size, size);
        let way = (0.0, down - above, 0.0);
        let (_, possible, _) = CollisionManager::correct_movement_for_collisions(session, way, &feet, true, false);
        if possible - way.1 < IN_THE_GROUND {
            return;
        }
        input.position = stays_at.into();
        let falls = {
            let mut state = self.state.lock();
            state.falls += 1;
            if state.falls <= MAX_FALLS {
                state.holds_for = HOLD_VEHICLE;
            }
            state.falls
        };
        // It doesn't come up again by itself
        if falls % CATCH_AFTER == 0 {
            super::show_player(session);
            super::show_vehicle(session);
        }
    }
}

fn move_block(by: Shift, position: &mut Vector3i) {
    (position.x, position.y, position.z) = by.block((position.x, position.y, position.z));
}

fn move_point(by: Shift, position: &mut Vector3f) {
    let moved = by.vec(Vec3f::new(position.x, position.y, position.z));
    (position.x, position.y, position.z) = (moved.x, moved.y, moved.z);
}

fn of_block(position: &Vector3i) -> [f64; 2] {
    [position.x, position.z].map(f64::from)
}
