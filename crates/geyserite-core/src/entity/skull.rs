//! A player head that is a block. Bedrock has no such blocks with custom skins, so the head is a
//! player of which only the head can be seen.
//!
//! Ported from: org/geysermc/geyser/entity/type/player/SkullPlayerEntity.java

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::packet::{AddPlayerPacket, RemoveEntityPacket, SetEntityDataPacket};
use bedrock_protocol_rs::types::{
    entity_data_id::{FLAGS, FLAGS_2, HEIGHT, SCALE, WIDTH},
    EntityDataMap, EntityDataValue,
};
use parking_lot::Mutex;
use uuid::Uuid;

use super::base::Vec3f;
use super::player::{build_move_player_packet, PLAYER_OFFSET};
use crate::level::block::java_block::wall_skull_degrees;
use crate::level::block::BlockState;
use crate::level::physics::Direction;
use crate::session::GeyserSession;
use crate::skin::skull_skin::request_and_handle_skin;
use crate::translator::level::block::entity::Position;

/// The bit of `EntityFlag.INVISIBLE`
const INVISIBLE: i64 = 1 << 5;
/// Minimizes the split second in which a whole player is there
const SHOW_DELAY: Duration = Duration::from_millis(250);

/// Whose head it is: the skin and the owner
type Skin = (String, Option<Uuid>);

pub struct SkullPlayerEntity {
    uuid: Uuid,
    geyser_id: u64,
    skin: Mutex<Option<Skin>>,
    visible: AtomicBool,
    valid: AtomicBool,
}

impl SkullPlayerEntity {
    /// Puts the player into the world. It can't be seen until it has its skin.
    pub fn spawn(session: &GeyserSession) -> Arc<Self> {
        let geyser_id = session.entity_cache().read().next_entity_id();
        let skull = Self {
            uuid: Uuid::new_v4(),
            geyser_id,
            skin: Mutex::default(),
            visible: AtomicBool::new(false),
            valid: AtomicBool::new(true),
        };

        let mut packet = AddPlayerPacket::new(skull.uuid, String::new(), geyser_id);
        let position = super::base::spawn_position(session, Vec3f::zero());
        packet.position = (position.x, position.y, position.z);
        packet.metadata = visibility(false);
        // Almost no bounding box, so the block can be broken and the entity has no shadow
        packet.metadata.entries.extend([
            (SCALE, EntityDataValue::Float(1.08)),
            (HEIGHT, EntityDataValue::Float(0.001)),
            (WIDTH, EntityDataValue::Float(0.001)),
        ]);
        session.send_packet(&packet);
        Arc::new(skull)
    }

    pub fn despawn(&self, session: &GeyserSession) {
        self.valid.store(false, Ordering::Release);
        session.send_packet(&RemoveEntityPacket { unique_entity_id: self.geyser_id as i64 });
    }

    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }

    /// Ported from: `SkullPlayerEntity.updateSkull`
    pub fn update(
        self: &Arc<Self>,
        session: &GeyserSession,
        position: Position,
        state: BlockState,
        skin_url: &str,
        owner: Option<Uuid>,
    ) {
        let skin = (skin_url.to_string(), owner);
        let is_new = self.skin.lock().replace(skin.clone()).as_ref() != Some(&skin);
        // It must not be seen while its skin changes. Otherwise only its place may have changed.
        self.set_visible(session, !is_new);
        if is_new {
            self.load_skin(session, skin);
        }
        self.move_to(session, position, state);
    }

    fn load_skin(self: &Arc<Self>, session: &GeyserSession, skin: Skin) {
        let Some(session) = session.get_arc() else { return };
        let skull = self.clone();
        tokio::spawn(async move {
            let load = request_and_handle_skin(&session, skull.uuid, skull.geyser_id, &skin.0);
            crate::skin::web::for_session(session.session_id(), load).await;
            session.schedule_in_event_loop(SHOW_DELAY, move |session| {
                let is_current = skull.skin.lock().as_ref() == Some(&skin);
                if is_current && skull.valid.load(Ordering::Acquire) {
                    skull.set_visible(&session, true);
                }
            });
        });
    }

    fn set_visible(&self, session: &GeyserSession, visible: bool) {
        if self.visible.swap(visible, Ordering::AcqRel) != visible {
            let packet =
                SetEntityDataPacket::new(self.geyser_id).with_metadata(visibility(visible));
            session.send_packet(&packet);
        }
    }

    fn move_to(&self, session: &GeyserSession, (x, y, z): Position, state: BlockState) {
        let mut position = Vec3f::new(x as f32 + 0.5, y as f32 - 0.01, z as f32 + 0.5);
        // Only heads at walls have a facing
        let yaw = if let Some(facing) = state.facing() {
            position.y += 0.25;
            match facing {
                Direction::North => position.z += 0.24,
                Direction::South => position.z -= 0.24,
                Direction::West => position.x += 0.24,
                Direction::East => position.x -= 0.24,
                Direction::Up | Direction::Down => {}
            }
            wall_skull_degrees(facing)
        } else {
            (180.0 + state.number("rotation").unwrap_or_default() as f32 * 22.5) % 360.0
        };

        position.y += PLAYER_OFFSET;
        // Teleports ignore the rotation of the head, so it's sent again as a normal move
        for teleported in [true, false] {
            session.send_packet(&build_move_player_packet(
                self.geyser_id,
                position,
                0.0,
                yaw,
                yaw,
                true,
                teleported,
            ));
        }
    }
}

/// Both fields are always there, because a missing one means that nothing has changed
fn visibility(visible: bool) -> EntityDataMap {
    let mut metadata = EntityDataMap::default();
    let flags = if visible { 0 } else { INVISIBLE };
    metadata.entries.insert(FLAGS, EntityDataValue::Long(flags));
    metadata.entries.insert(FLAGS_2, EntityDataValue::Long(0));
    metadata
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::wire::Wire;
    use bytes::BytesMut;

    use super::*;

    #[test]
    fn the_flags_are_also_sent_if_none_is_left() {
        let mut bytes = BytesMut::new();
        visibility(true).write(&mut bytes, 944).unwrap();
        // Both have the type long and are 0
        let mut entries: Vec<_> = bytes[1..].chunks(3).collect();
        entries.sort_unstable();
        assert_eq!((bytes[0], &entries[..]), (2, &[&[0, 7, 0][..], &[92, 7, 0]][..]));
    }
}
