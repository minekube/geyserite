//! Shows Bedrock the skin of a player head that is a block
//!
//! Ported from: org/geysermc/geyser/skin/SkullSkinManager.java

use bedrock_protocol_rs::packet::PlayerListSkin;
use uuid::Uuid;

use super::manager::serialized_skin;
use super::provider::request_skin;
use super::types::{to_https, Cape, Skin, SkinGeometry};
use crate::session::GeyserSession;
use crate::util::player_list_utils;

/// Ported from: `SkullSkinManager.buildSkullEntryManually`
fn skull_skin(session: &GeyserSession, skin: &Skin) -> PlayerListSkin {
    let mut skull = serialized_skin(session, skin, &Cape::empty(), &SkinGeometry::skull());
    // The same texture is another skin once it is on a player
    skull.skin_id.push_str("_skull");
    skull.full_skin_id = skull.skin_id.clone();
    skull.override_arm_size = false;
    skull
}

/// Loads the skin and gives it to the fake player that is the head. The empty skin is shown for
/// one that can't be loaded.
///
/// Ported from: `SkullSkinManager.requestAndHandleSkin`
pub async fn request_and_handle_skin(
    session: &GeyserSession,
    uuid: Uuid,
    geyser_id: u64,
    skin_url: &str,
) {
    let skin = request_skin(&to_https(skin_url)).await;
    let entry =
        player_list_utils::for_skull_player_entity(uuid, "", geyser_id, skull_skin(session, &skin));
    // Since 1.21.130 the skin packet only works for players in the player list
    player_list_utils::send_skin_using_player_list(session, entry, uuid, false);
}
