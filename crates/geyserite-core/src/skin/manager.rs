//! Shows Bedrock what players look like
//!
//! Ported from: org/geysermc/geyser/skin/SkinManager.java

use std::future::Future;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use bedrock_protocol_rs::packet::PlayerListSkin;
use futures::FutureExt;
use geyserite_protocol_java::data::component::{ProfileProperty, ResolvableProfile};
use uuid::Uuid;

use super::avatar::Avatar;
use super::cosmetics;
use super::provider::{self, Loader};
use super::textures::Textures;
use super::types::{GameProfileData, SkinData, SkinGeometry};
use crate::auth::{offline_uuid, SkinData as LoginSkin};
use crate::session::GeyserSession;
use crate::util::player_list_utils::{self, SharedEntry};

/// The geometry of players who don't bring their own
const GEOMETRY: &str = include_str!("../../resources/bedrock/geometries/geo.json");

const MAX_IMAGE_SIZE: usize = 128 * 128 * 4;
/// How many bytes of profiles are remembered. Java has no limit.
const MAX_PROFILES: usize = 256 * 1024;
/// What Cloudburst allows for the geometry in a skin packet
const MAX_GEOMETRY_SIZE: usize = 512 * 1024;

/// Name and UUID of a profile that isn't known in full
type ProfileKey = (Option<String>, Option<Uuid>);

static PROFILES: LazyLock<Loader<ProfileKey, ResolvableProfile>> = LazyLock::new(|| {
    Loader::new(MAX_PROFILES, |_, profile| {
        let properties = profile.properties.iter();
        properties.map(|property| property.value.len() + property.signature.as_ref().map_or(0, String::len)).sum()
    })
});

/// See [`ExpiringCache::clean`](crate::util::expiring_cache::ExpiringCache::clean)
pub(super) fn clean_profiles() {
    PROFILES.clean();
}

/// Builds a player list entry with the skin if it is already loaded, and a default one otherwise.
///
/// Ported from: `SkinManager.buildEntryFromCachedSkin`
pub fn build_entry_from_cached_skin(session: &GeyserSession, avatar: &Avatar) -> SharedEntry {
    let data = GameProfileData::from_textures(avatar.textures.as_deref());
    let mut skin = None;
    let mut cape = None;
    let mut geometry = SkinGeometry::wide();
    if let Some(data) = &data {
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
    let shown = match data {
        Some(data) if *shown.skin.texture_url == *data.skin_url => {
            cosmetics::dress_from_cache(session, avatar, shown, data.is_slim)
        }
        _ => shown,
    };
    build_entry(session, avatar, shown)
}

/// Whether [`build_entry_from_cached_skin`] shows the skin of the server, or there is none
pub fn has_cached_skin(session: &GeyserSession, avatar: &Avatar) -> bool {
    let data = GameProfileData::from_textures(avatar.textures.as_deref());
    data.is_none_or(|data| provider::cached_skin(&data.skin_url).is_some() && cosmetics::are_loaded(session, avatar))
}

fn build_entry(session: &GeyserSession, avatar: &Avatar, shown: SkinData) -> SharedEntry {
    player_list_utils::build_entry_manually(
        session,
        avatar.uuid,
        &avatar.username,
        avatar.geyser_id,
        SharedSkin::new(session, shown),
    )
}

/// Ported from: `SkinManager.sendSkinPacket`
pub fn send_skin_packet(session: &GeyserSession, avatar: &Avatar, shown: &SkinData) {
    // Since 1.21.130 the client takes the skin from the player list, and no longer cares for the
    // skin packet. This works for everyone, whether they are listed or not.
    let entry = build_entry(session, avatar, shown.clone());
    let avatar = avatar.clone();
    // Slight delay ensures skins are actually shown
    session.schedule_in_event_loop(Duration::from_millis(100), move |session| {
        // Java has the same race: the skin of a player who is gone replaces, or here removes, the entry
        // of the one who came back. That one brings its own skin.
        if avatar.is_replaced(&session) {
            return;
        }
        let listed = avatar.is_listed();
        player_list_utils::send_skin_using_player_list(&session, entry, avatar.uuid, listed);
    });
}

/// What the client gets as the skin of a player. The pictures and the geometry belong to everyone
/// who shows the same ones. Together they have up to 40 KB, so [`Self::serialized`] only copies them
/// when they are written.
///
/// Ported from: `SkinManager.getSkin`
#[derive(Clone)]
pub struct SharedSkin {
    pub(super) skin_id: Arc<str>,
    pub(super) shown: SkinData,
    pub(super) override_arm_size: bool,
    game_version: String,
}

impl SharedSkin {
    pub(crate) fn new(session: &GeyserSession, shown: SkinData) -> Self {
        Self {
            skin_id: shown.skin.texture_url.clone(),
            shown,
            override_arm_size: true,
            game_version: session.bedrock_game_version(),
        }
    }

    fn geometry_data(&self) -> &str {
        match self.shown.geometry.geometry_data() {
            blank if blank.trim().is_empty() => GEOMETRY,
            data => data,
        }
    }

    /// About how many bytes it has on the wire, rather too many
    pub(crate) fn size(&self) -> usize {
        let shown = &self.shown;
        let texts = [&*self.skin_id, &*self.skin_id, &*shown.cape.cape_id, &*shown.geometry.geometry_name];
        let texts: usize = texts.iter().map(|text| text.len()).sum();
        shown.skin.skin_data.size() + shown.cape.cape_data.size() + self.geometry_data().len() + texts + 256
    }

    pub(crate) fn serialized(&self) -> PlayerListSkin {
        let SkinData { skin, cape, geometry } = &self.shown;
        // Only images with a size that Bedrock knows get here
        let (skin_width, skin_height) = skin.skin_data.dimensions().unwrap_or_default();
        let (cape_width, cape_height) = cape.cape_data.dimensions().unwrap_or_default();
        PlayerListSkin {
            skin_id: self.skin_id.to_string(),
            skin_resource_patch: geometry.geometry_name.to_string(),
            skin_width,
            skin_height,
            skin_data: skin.skin_data(),
            cape_width,
            cape_height,
            cape_data: cape.cape_data(),
            geometry_data: self.geometry_data().to_string(),
            geometry_data_engine_version: self.game_version.clone(),
            cape_id: cape.cape_id.to_string(),
            full_skin_id: self.skin_id.to_string(),
            arm_size: "wide".to_string(),
            skin_color: "#0".to_string(),
            premium: true,
            override_arm_size: self.override_arm_size,
            trusted: true,
            ..Default::default()
        }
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
        ..Default::default()
    })
}

async fn look_up_profile(profile: ResolvableProfile) -> ResolvableProfile {
    let (uuid, name) = match (&profile.name, profile.uuid) {
        (Some(name), _) => (provider::request_uuid_from_username(name).await, Some(name.clone())),
        (None, Some(uuid)) => (Some(uuid), provider::request_username_from_uuid(uuid).await),
        (None, None) => (None, None),
    };
    let (Some(uuid), Some(name)) = (uuid, name) else { return profile };
    let Some(textures) = provider::request_textures_from_uuid(uuid).await else { return profile };
    ResolvableProfile {
        uuid: Some(uuid),
        name: Some(name),
        properties: vec![ProfileProperty { name: "textures".to_string(), value: textures, signature: None }],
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
    tokio::spawn(super::web::for_session(session.session_id(), async move {
        let shown = provider::request_skin_data(&avatar, &session).await;
        let player = avatar.uuid;
        let wears_no_head =
            move |session: &GeyserSession| !session.entity_cache().read().custom_heads().read().contains_key(&player);
        cosmetics::show(session, avatar, shown, wears_no_head).await;
    }));
}

/// Keeps what a Bedrock player looks like, for the others on this proxy.
///
/// Ported from: `SkinManager.handleBedrockSkin`
pub fn handle_bedrock_skin(player: Uuid, skin: &LoginSkin) {
    if is_image(&skin.skin_data) && !skin.persona_skin {
        provider::store_bedrock_skin(player, &skin.skin_id, &skin.skin_data);
        if skin.skin_resource_patch.len() + skin.geometry_data.len() <= MAX_GEOMETRY_SIZE {
            provider::store_bedrock_geometry(player, &skin.skin_resource_patch, &skin.geometry_data);
        }
    } else {
        tracing::debug!(
            "Can't show the skin {} of a Bedrock player to others: {}x{}, persona: {}",
            crate::privacy::runtime_detail(&skin.skin_id),
            skin.skin_image_width,
            skin.skin_image_height,
            skin.persona_skin
        );
    }
    if !skin.cape_id.is_empty() && is_image(&skin.cape_data) {
        provider::store_bedrock_cape(player, &skin.cape_id, &skin.cape_data);
    }
}

/// Whether the data has a size that images of Bedrock players can have.
fn is_image(data: &[u8]) -> bool {
    data.len() <= MAX_IMAGE_SIZE && provider::image_size(data.len()).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::web::testing::{answer, requests, textures_property};

    fn unresolved(name: Option<&str>, uuid: Option<Uuid>) -> ResolvableProfile {
        ResolvableProfile { name: name.map(str::to_string), uuid, dynamic: true, ..Default::default() }
    }

    fn answer_textures(uuid: Uuid, textures: &str) -> String {
        let url = format!("https://sessionserver.mojang.com/session/minecraft/profile/{}", uuid.simple());
        answer(&url, format!(r#"{{"properties":[{{"name":"textures","value":"{textures}"}}]}}"#));
        url
    }

    #[tokio::test(start_paused = true)]
    async fn skins_are_shown_through_the_player_list() {
        use bedrock_protocol_rs::packet::{PlayerListAction, PlayerListPacket};

        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        let uuid = Uuid::from_u128(80);
        let player = Arc::new(crate::entity::PlayerEntity::new(80, uuid, Some("Steve".to_string()), None));
        for listed in [true, false] {
            player.set_listed(listed);
            let shown = provider::determine_fallback_skin_data(uuid);
            send_skin_packet(&session, &Avatar::player(&player), &shown);
            assert!(session.take_sent::<PlayerListPacket>().is_empty(), "it takes a moment");
            tokio::time::sleep(Duration::from_millis(200)).await;

            let mut sent = session.take_sent::<PlayerListPacket>().into_iter();
            let Some(PlayerListAction::Add(entries)) = sent.next().map(|packet| packet.action) else {
                panic!("the player has to be in the list");
            };
            assert_eq!(entries[0].uuid, uuid);
            assert_eq!(entries[0].skin.skin_id, *shown.skin.texture_url);
            assert_eq!(entries[0].color, 0xFFC0_C0C0);
            match sent.next().map(|packet| packet.action) {
                Some(PlayerListAction::Remove(uuids)) => assert!(!listed && uuids == [uuid]),
                removed => assert!(listed && removed.is_none()),
            }
        }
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
        answer(&format!("https://api.minecraftservices.com/minecraft/profile/lookup/{id}"), r#"{"name":"FromUuid"}"#);
        answer_textures(uuid, &textures_property("of a uuid"));
        let resolved = resolve_profile(&unresolved(None, Some(uuid))).await;
        assert_eq!(resolved.name.as_deref(), Some("FromUuid"));
        assert_eq!(resolved.properties.len(), 1);
    }

    #[tokio::test]
    async fn only_a_few_requests_run_at_once() {
        use std::sync::atomic::Ordering;

        let profiles: Vec<_> = (0..200).map(|index| unresolved(Some(&format!("OneOfMany{index}")), None)).collect();
        futures::future::join_all(profiles.iter().map(resolve_profile)).await;
        for profile in &profiles {
            let name = profile.name.as_ref().unwrap();
            assert_eq!(requests(&format!("https://api.mojang.com/users/profiles/minecraft/{name}")), 1);
        }
        assert!(crate::skin::web::testing::MOST_RUNNING.load(Ordering::SeqCst) <= 14);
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
