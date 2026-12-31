//! Ported from: org/geysermc/geyser/translator/level/block/entity/SkullBlockEntityTranslator.java

use bedrock_protocol_rs::packet::UpdateBlockPacket;
use futures::FutureExt;
use geyserite_protocol_java::data::component::ResolvableProfile;
use nbtx::Value;

use super::{BlockEntityTranslator, Position};
use crate::item::parser::parse_resolvable_profile;
use crate::level::block::BlockState;
use crate::session::GeyserSession;
use crate::skin::manager::resolve_profile;
use crate::util::nbt_map::{Compound, NbtMapExt};

pub struct SkullBlockEntityTranslator;

impl BlockEntityTranslator for SkullBlockEntityTranslator {
    fn translate_tag(&self, _: &GeyserSession, bedrock: &mut Compound, _: Option<&Compound>, state: BlockState) {
        // Could be a wall skull block otherwise, which has rotation in its Bedrock state
        if let Some(rotation) = state.number("rotation") {
            bedrock.insert("Rotation".into(), Value::Float(rotation as f32 * 22.5));
        }
        if state.is_true("powered") {
            bedrock.insert("MouthMoving".into(), Value::Byte(1));
        }
    }

    fn requires_block_state(&self) -> bool {
        true
    }
}

/// Shows the head of a player. Returns the block to show instead of the one that belongs to the
/// state, if the server owner has defined one for this head.
///
/// Ported from: `SkullBlockEntityTranslator.translateSkull`
pub fn translate_skull(session: &GeyserSession, java: &Compound, position: Position, state: BlockState) -> Option<u32> {
    if !java.contains_key("profile") || !session.preferences_cache().read().show_custom_skulls() {
        return None;
    }
    let Some(profile) = java.compound("profile").filter(|profile| !profile.is_empty()) else {
        session.skull_cache().write().remove_skull(session, position);
        return None;
    };
    let mut resolving = Box::pin(resolve_profile(&parse_resolvable_profile(profile)));
    if let Some(profile) = (&mut resolving).now_or_never() {
        return put_skull(session, position, &profile, state);
    }

    // The profile is just a name, so its skin has to be asked for
    let session = session.get_arc()?;
    // Until then the client can have another 0/0
    let real = session.origin().map_or(position, |origin| origin.offset().block(position));
    tokio::spawn(async move {
        let profile = resolving.await;
        session.execute_in_event_loop(move |session| {
            let position = session.origin().map_or(real, |origin| origin.to_client().block(real));
            let (x, y, z) = position;
            let state = session.block_at(position);
            // The head can be gone by now
            let is_shown = session.shows_height(y);
            if is_shown && state.block().is_some_and(crate::level::block::java_block::JavaBlock::is_player_head) {
                if let Some(block) = put_skull(session, position, &profile, state) {
                    session.send_packet(&UpdateBlockPacket::new(x, y, z, block));
                }
            }
        });
    });
    None
}

fn put_skull(
    session: &GeyserSession,
    position: Position,
    profile: &ResolvableProfile,
    state: BlockState,
) -> Option<u32> {
    let mut skulls = session.skull_cache().write();
    if !skulls.put_skull(session, position, profile, state) {
        let owner = profile.name.as_deref().unwrap_or_default();
        log_invalid_skull(position, crate::privacy::runtime_detail(&owner));
        return None;
    }
    skulls.defined_block(position)
}

pub(crate) fn log_invalid_skull(position: Position, owner: impl std::fmt::Display) {
    tracing::debug!("The player head at {position:?} has no skin that can be shown, owner={owner}");
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::AddPlayerPacket;
    use geyserite_protocol_java::packets::clientbound::{BlockPos, ClientboundBlockEntityDataPacket};

    use super::super::test_util::*;
    use super::super::update_test_chunk;
    use super::*;
    use crate::config::ExtrasConfig;
    use crate::level::block::java_block::state;
    use crate::level::JavaDimension;
    use crate::origin::Shift;
    use crate::session::cache::skull_cache::tests::{defined_head, session_with_defined_head};
    use crate::skin::web::testing::{answer, textures_property};
    use crate::translator::protocol::java::block_entity_data::JavaBlockEntityDataTranslator;
    use crate::translator::PacketTranslator;

    fn head(profile: Value) -> Compound {
        map([("profile", profile)])
    }

    fn textures(texture: &str) -> Value {
        let property = [("name", string("textures")), ("value", string(&textures_property(texture)))];
        compound([("properties", Value::List(vec![compound(property)]))])
    }

    #[tokio::test]
    async fn a_head_with_textures_is_shown_right_away() {
        let session = session_with_defined_head("d1d1cafe").await;
        let floor = state("player_head", &[("rotation", "2")]);
        let shown = translate_skull(&session, &head(textures("d1d1cafe")), (1, 2, 3), floor);
        assert_eq!(shown, Some(defined_head(&session, "d1d1cafe", 2)));

        // It becomes a normal one
        assert_eq!(translate_skull(&session, &head(compound([])), (1, 2, 3), floor), None);
        assert_eq!(session.skull_cache().read().defined_block((1, 2, 3)), None);
    }

    #[tokio::test]
    async fn heads_can_be_turned_off() {
        let session = session_with_defined_head("d2d2cafe").await;
        session.preferences_cache().write().prefers_custom_skulls = false;
        let floor = state("player_head", &[]);
        let shown = translate_skull(&session, &head(textures("d2d2cafe")), (1, 2, 3), floor);
        assert_eq!(shown, None);
        assert_eq!(session.skull_cache().read().defined_block((1, 2, 3)), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_head_with_only_a_name_is_shown_once_its_skin_is_known() {
        let id = "7125ba8b1c864508b92bb5c042ccfe2b";
        answer(
            "https://api.mojang.com/users/profiles/minecraft/HeadOwner",
            format!(r#"{{"name":"HeadOwner","id":"{id}"}}"#),
        );
        answer(
            &format!("https://sessionserver.mojang.com/session/minecraft/profile/{id}"),
            format!(r#"{{"properties":[{{"value":"{}"}}]}}"#, textures_property("d3d3cafe")),
        );
        let session = session_with_defined_head("d3d3cafe").await;
        let floor = state("player_head", &[("rotation", "1")]);
        update_test_chunk(&session, floor, (1, 2, 3));

        let nbt = head(compound([("name", string("HeadOwner"))]));
        assert_eq!(translate_skull(&session, &nbt, (1, 2, 3), floor), None);
        // There is no head here, it was broken in the meantime
        assert_eq!(translate_skull(&session, &nbt, (1, 2, 4), floor), None);
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;

        let [update] = &session.take_sent::<UpdateBlockPacket>()[..] else { panic!() };
        let defined = defined_head(&session, "d3d3cafe", 1);
        assert_eq!((update.block_position_z, update.definition_runtime_id), (3, defined));
        assert!(session.take_sent::<AddPlayerPacket>().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn a_head_is_found_again_if_the_client_got_another_origin() {
        let id = "5c1b1f2e0a3d4c57a4b8c6d2e9f01a7b";
        answer(
            "https://api.mojang.com/users/profiles/minecraft/FarHeadOwner",
            format!(r#"{{"name":"FarHeadOwner","id":"{id}"}}"#),
        );
        answer(
            &format!("https://sessionserver.mojang.com/session/minecraft/profile/{id}"),
            format!(r#"{{"properties":[{{"value":"{}"}}]}}"#, textures_property("d4d4cafe")),
        );
        let session = session_with_defined_head("d4d4cafe").await;
        session.keep_near_origin_for_test(Shift::NONE);
        let floor = state("player_head", &[("rotation", "1")]);
        let nbt = head(compound([("name", string("FarHeadOwner"))]));
        assert_eq!(translate_skull(&session, &nbt, (1, 2, 3), floor), None);

        session.keep_near_origin_for_test(Shift::of_chunks(-1, 2));
        update_test_chunk(&session, floor, (17, 2, -29));
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;

        let [update] = &session.take_sent::<UpdateBlockPacket>()[..] else { panic!() };
        assert_eq!((update.block_position_x, update.block_position_z), (17, -29));
        assert!(session.skull_cache().read().defined_block((17, 2, -29)).is_some());
    }

    /// It comes with its chunk when the client sees these heights.
    #[tokio::test(start_paused = true)]
    async fn a_head_above_what_the_client_sees_is_not_sent() {
        let id = "0b6c5a1d7e2f4a3b9c8d1e0f2a3b4c5d";
        answer(
            "https://api.mojang.com/users/profiles/minecraft/HighHeadOwner",
            format!(r#"{{"name":"HighHeadOwner","id":"{id}"}}"#),
        );
        answer(
            &format!("https://sessionserver.mojang.com/session/minecraft/profile/{id}"),
            format!(r#"{{"properties":[{{"value":"{}"}}]}}"#, textures_property("d5d5cafe")),
        );
        let session = session_with_defined_head("d5d5cafe").await;
        session.use_origin_for_test(&ExtrasConfig { show_tall_worlds: true, ..Default::default() }, Shift::NONE);
        let world = JavaDimension {
            min_y: -64,
            height: 2032,
            piglin_safe: false,
            ultrawarm: false,
            bedrock_id: 0,
            is_nether_like: false,
            default_clock: None,
        };
        assert!(session.origin().unwrap().enter_world(&world, session.bedrock_dimension_type()));
        {
            let mut cache = session.chunk_cache().write();
            cache.set_min_y(world.min_y);
            cache.set_height_y(world.height);
        }
        let floor = state("player_head", &[("rotation", "1")]);
        // The client saw it when we asked for the skin, but not anymore
        let named = || compound([("name", string("HighHeadOwner"))]);
        update_test_chunk(&session, floor, (1, 1002, 3));
        assert_eq!(translate_skull(&session, &head(named()), (1, 1002, 3), floor), None);
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert!(session.take_sent::<UpdateBlockPacket>().is_empty());

        for (profile, wait) in [(textures("d5d5cafe"), 0), (named(), 100)] {
            for (y, shown) in [(2, 1), (1002, 0)] {
                update_test_chunk(&session, floor, (1, y, 3));
                assert_eq!(session.block_at((1, y, 3)), floor);
                let packet = ClientboundBlockEntityDataPacket {
                    position: BlockPos::new(1, y, 3),
                    block_entity_type: super::super::BlockEntityType::Skull as i32,
                    nbt: Some(Value::Compound(head(profile.clone()))),
                };
                JavaBlockEntityDataTranslator.translate(&session, packet);
                tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
                let sent = session.take_sent::<UpdateBlockPacket>();
                assert_eq!(sent.len(), shown, "{sent:?} for {y}");
            }
        }
    }

    #[tokio::test]
    async fn a_skull_on_the_ground_is_rotated() {
        let tag = translate("creeper_head", &[("rotation", "3"), ("powered", "false")], None).await;
        assert_eq!(tag, map([("Rotation", Value::Float(67.5))]));
    }

    #[tokio::test]
    async fn a_powered_skull_moves_its_mouth() {
        let tag = translate("dragon_wall_head", &[("powered", "true")], None).await;
        assert_eq!(tag, map([("MouthMoving", Value::Byte(1))]));
    }
}
