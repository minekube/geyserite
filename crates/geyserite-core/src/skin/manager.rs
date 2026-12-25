//! Shows Bedrock what players look like
//!
//! Ported from: org/geysermc/geyser/skin/SkinManager.java

use std::future::Future;
use std::sync::LazyLock;
use std::time::Duration;

use bedrock_protocol_rs::packet::{PlayerListEntry, PlayerListSkin, PlayerSkinPacket};
use futures::FutureExt;
use geyserite_protocol_java::data::component::{ProfileProperty, ResolvableProfile};
use uuid::Uuid;

use super::avatar::Avatar;
use super::provider::{self, Loader};
use super::textures::Textures;
use super::types::{Cape, GameProfileData, Skin, SkinData, SkinGeometry};
use crate::auth::{offline_uuid, ClientData};
use crate::session::cache::WaypointColor;
use crate::session::GeyserSession;
use crate::util::player_list_utils;

/// The geometry of players who don't bring their own
const GEOMETRY: &str = include_str!("../../resources/bedrock/geometries/geo.json");

/// Name and UUID of a profile that isn't known in full
type ProfileKey = (Option<String>, Option<Uuid>);

static PROFILES: LazyLock<Loader<ProfileKey, ResolvableProfile>> = LazyLock::new(Loader::new);

/// Builds a player list entry with the skin if it is already loaded, and a default one otherwise.
///
/// Ported from: `SkinManager.buildEntryFromCachedSkin`
pub fn build_entry_from_cached_skin(session: &GeyserSession, avatar: &Avatar) -> PlayerListEntry {
    let color = session.waypoint_color(&avatar.uuid).unwrap_or_default();
    build_colored_entry(session, avatar, color)
}

pub(crate) fn build_colored_entry(
    session: &GeyserSession,
    avatar: &Avatar,
    color: WaypointColor,
) -> PlayerListEntry {
    let data = GameProfileData::from_textures(avatar.textures.as_deref());
    let mut skin = None;
    let mut cape = None;
    let mut geometry = SkinGeometry::wide();
    if let Some(data) = data {
        skin = provider::cached_skin(&data.skin_url);
        cape = data.cape_url.as_deref().and_then(provider::cached_cape);
        geometry = SkinGeometry::for_model(data.is_slim);
    }
    let shown = match (skin, cape) {
        (Some(skin), Some(cape)) => SkinData::new(skin, cape, geometry),
        (skin, cape) => {
            let mut fallback = provider::determine_fallback_skin_data(avatar.uuid);
            if let Some(skin) = skin {
                fallback.skin = skin;
                fallback.geometry = geometry;
            }
            if let Some(cape) = cape {
                fallback.cape = cape;
            }
            fallback
        }
    };
    build_entry(session, avatar, &shown, color)
}

fn build_entry(
    session: &GeyserSession,
    avatar: &Avatar,
    shown: &SkinData,
    color: WaypointColor,
) -> PlayerListEntry {
    player_list_utils::build_entry_manually(
        session,
        avatar.uuid,
        &avatar.username,
        avatar.geyser_id,
        serialized_skin(session, &shown.skin, &shown.cape, &shown.geometry),
        color.to_argb(),
    )
}

/// Ported from: `SkinManager.sendSkinPacket`
pub fn send_skin_packet(session: &GeyserSession, avatar: &Avatar, shown: &SkinData) {
    // Since 1.21.130 the skin packet only works for players in the player list
    if avatar.uuid == session.player_entity().base().uuid() || !avatar.is_listed(session) {
        let color = session.waypoint_color(&avatar.uuid).unwrap_or_default();
        let entry = build_entry(session, avatar, shown, color);
        let avatar = avatar.clone();
        // Slight delay ensures skins are actually shown
        session.schedule_in_event_loop(Duration::from_millis(100), move |session| {
            let listed = avatar.is_listed(&session);
            player_list_utils::send_skin_using_player_list(&session, entry, avatar.uuid, listed);
        });
    } else {
        session.send_packet(&PlayerSkinPacket {
            uuid: avatar.uuid,
            skin: serialized_skin(session, &shown.skin, &shown.cape, &shown.geometry),
            new_skin_name: shown.skin.texture_url.clone(),
            old_skin_name: String::new(),
            trusted_skin: true,
        });
    }
}

/// Ported from: `SkinManager.getSkin`
pub(super) fn serialized_skin(
    session: &GeyserSession,
    skin: &Skin,
    cape: &Cape,
    geometry: &SkinGeometry,
) -> PlayerListSkin {
    let geometry_data = match geometry.geometry_data() {
        blank if blank.trim().is_empty() => GEOMETRY,
        data => data,
    };
    // Only images with a size that Bedrock knows get here
    let (skin_width, skin_height) = provider::image_size(skin.skin_data()).unwrap_or_default();
    let (cape_width, cape_height) = provider::image_size(cape.cape_data()).unwrap_or_default();
    PlayerListSkin {
        skin_id: skin.texture_url.clone(),
        skin_resource_patch: geometry.geometry_name.clone(),
        skin_width,
        skin_height,
        skin_data: skin.skin_data().to_vec(),
        cape_width,
        cape_height,
        cape_data: cape.cape_data().to_vec(),
        geometry_data: geometry_data.to_string(),
        geometry_data_engine_version: session.bedrock_game_version(),
        cape_id: cape.cape_id.clone(),
        full_skin_id: skin.texture_url.clone(),
        arm_size: "wide".to_string(),
        skin_color: "#0".to_string(),
        premium: true,
        override_arm_size: true,
        trusted: true,
        ..Default::default()
    }
}

/// Finds out who a player head is of, which can mean to ask Mojang. That starts right away, also
/// if nobody waits for the result.
///
/// Ported from: `SkinManager.resolveProfile`
pub fn resolve_profile(profile: &ResolvableProfile) -> impl Future<Output = ResolvableProfile> + Send + 'static {
    match complete_profile(profile) {
        Some(profile) => futures::future::ready(profile).left_future(),
        None => {
            let key = (profile.name.clone(), profile.uuid);
            PROFILES.get(key, look_up_profile(profile.clone())).right_future()
        }
    }
}

/// The profile if it is known by now. Otherwise it soon will be.
///
/// Ported from: `SkinManager.resolveProfile(...).getNow(null)`
pub fn resolve_profile_now(profile: &ResolvableProfile) -> Option<ResolvableProfile> {
    resolve_profile(profile).now_or_never()
}

/// What can be told about a profile without asking Mojang.
fn complete_profile(profile: &ResolvableProfile) -> Option<ResolvableProfile> {
    if !profile.dynamic {
        // The server has sent all there is to know
        return Some(profile.clone());
    }
    if profile.properties.is_empty() && (profile.name.is_some() || profile.uuid.is_some()) {
        return None;
    }
    // The Java client makes up the rest here
    Some(ResolvableProfile {
        uuid: Some(profile.name.as_deref().map_or(Uuid::nil(), offline_uuid)),
        name: Some(profile.name.clone().unwrap_or_default()),
        properties: profile.properties.clone(),
        dynamic: false,
        ..Default::default()
    })
}

async fn look_up_profile(profile: ResolvableProfile) -> ResolvableProfile {
    let (uuid, name) = match (&profile.name, profile.uuid) {
        (Some(name), _) => {
            (provider::request_uuid_from_username(name).await, Some(name.clone()))
        }
        (None, Some(uuid)) => (Some(uuid), provider::request_username_from_uuid(uuid).await),
        (None, None) => (None, None),
    };
    let (Some(uuid), Some(name)) = (uuid, name) else { return profile };
    let Some(textures) = provider::request_textures_from_uuid(uuid).await else { return profile };
    ResolvableProfile {
        uuid: Some(uuid),
        name: Some(name),
        properties: vec![ProfileProperty {
            name: "textures".to_string(),
            value: textures,
            signature: None,
        }],
        dynamic: false,
        ..Default::default()
    }
}

/// The textures of a profile, whether Mojang signed them or not. `None` if they can't be read.
pub fn profile_textures(profile: &ResolvableProfile) -> Option<Textures> {
    let property = profile.properties.iter().find(|property| property.name == "textures");
    let Some(property) = property else { return Some(Textures::default()) };
    Textures::parse(&property.value)
        .inspect_err(|error| tracing::debug!("Could not decode textures from game profile: {error}"))
        .ok()
}

/// Loads the skin of a player and shows it.
///
/// Ported from: `SkinManager.requestAndHandleSkinAndCape`
pub fn request_and_handle_skin_and_cape(session: &GeyserSession, avatar: Avatar) {
    let Some(session) = session.get_arc() else { return };
    tokio::spawn(async move {
        let shown = provider::request_skin_data(&avatar, &session).await;
        send_skin_packet(&session, &avatar, &shown);
    });
}

/// Keeps what a Bedrock player looks like, for the others on this proxy.
///
/// Ported from: `SkinManager.handleBedrockSkin`
pub fn handle_bedrock_skin(player: Uuid, client_data: &ClientData) {
    let skin = &client_data.skin;
    let showable = |image: &[u8]| provider::image_size(image).is_some();
    if skin.skin_data.len() <= 128 * 128 * 4 && !skin.persona_skin && showable(&skin.skin_data) {
        provider::store_bedrock_skin(&skin.skin_id, &skin.skin_data);
        let geometry =
            SkinGeometry::new(skin.skin_resource_patch.clone(), skin.geometry_data.clone());
        provider::store_bedrock_geometry(player, geometry);
    } else {
        tracing::debug!(
            "Can't show the skin {} of a Bedrock player to others: {}x{}, persona: {}",
            crate::privacy::runtime_detail(&skin.skin_id),
            skin.skin_image_width,
            skin.skin_image_height,
            skin.persona_skin
        );
    }
    if !skin.cape_id.is_empty() && showable(&skin.cape_data) {
        provider::store_bedrock_cape(&skin.cape_id, &skin.cape_data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::web::testing::{answer, requests, textures_property};

    fn unresolved(name: Option<&str>, uuid: Option<Uuid>) -> ResolvableProfile {
        ResolvableProfile {
            name: name.map(str::to_string),
            uuid,
            properties: Vec::new(),
            dynamic: true,
            ..Default::default()
        }
    }

    fn answer_textures(uuid: Uuid, textures: &str) -> String {
        let url = format!("https://sessionserver.mojang.com/session/minecraft/profile/{}", uuid.simple());
        answer(&url, format!(r#"{{"properties":[{{"name":"textures","value":"{textures}"}}]}}"#));
        url
    }

    #[tokio::test]
    async fn a_name_is_enough_to_find_the_skin() {
        let uuid = Uuid::from_u128(0x4000_8000_0000_0000_0001);
        let lookup = "https://api.mojang.com/users/profiles/minecraft/OnlyAName";
        answer(lookup, format!(r#"{{"id":"{}","name":"OnlyAName"}}"#, uuid.simple()));
        let textures = textures_property("of a name");
        answer_textures(uuid, &textures);
        let profile = unresolved(Some("OnlyAName"), None);

        assert_eq!(resolve_profile_now(&profile), None);
        let resolved = resolve_profile(&profile).await;
        assert_eq!((resolved.uuid, resolved.name.as_deref()), (Some(uuid), Some("OnlyAName")));
        assert_eq!(resolved.properties[0].value, textures);
        assert_eq!(resolve_profile_now(&profile), Some(resolved));
        assert_eq!(requests(lookup), 1);
    }

    #[tokio::test]
    async fn a_uuid_is_enough_to_find_the_skin() {
        let uuid = Uuid::from_u128(0x4000_8000_0000_0000_0002);
        let id = uuid.simple();
        answer(
            &format!("https://api.minecraftservices.com/minecraft/profile/lookup/{id}"),
            r#"{"name":"FromUuid"}"#,
        );
        answer_textures(uuid, &textures_property("of a uuid"));
        let resolved = resolve_profile(&unresolved(None, Some(uuid))).await;
        assert_eq!(resolved.name.as_deref(), Some("FromUuid"));
        assert_eq!(resolved.properties.len(), 1);
    }

    #[tokio::test]
    async fn unknown_players_stay_as_they_are() {
        let profile = unresolved(Some("NobodyHasThisName"), None);
        assert_eq!(resolve_profile(&profile).await, profile);
    }

    #[test]
    fn complete_profiles_need_no_request() {
        let known = ResolvableProfile { dynamic: false, ..unresolved(Some("Known"), None) };
        assert_eq!(resolve_profile_now(&known), Some(known));

        let mut with_textures = unresolved(Some("Notch"), None);
        with_textures.properties.push(ProfileProperty {
            name: "textures".to_string(),
            value: textures_property("own"),
            signature: None,
        });
        let resolved = resolve_profile_now(&with_textures).unwrap();
        assert_eq!(resolved.uuid, Some(offline_uuid("Notch")));
        assert!(!resolved.dynamic);
    }
}
