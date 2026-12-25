//! Puts the player head that someone wears on their skin
//!
//! Bedrock has no player heads with a skin of their own, so the head of the player itself is
//! repainted.
//!
//! Ported from: org/geysermc/geyser/skin/FakeHeadProvider.java

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use geyserite_protocol_java::data::component::{DataComponents, ResolvableProfile};

use super::avatar::Avatar;
use super::manager::{profile_textures, resolve_profile, send_skin_packet};
use super::provider::{request_skin, request_skin_data};
use super::types::{to_https, Skin, SkinData, SkinGeometry};
use crate::inventory::GeyserItemStack;
use crate::session::GeyserSession;
use crate::util::expiring_cache::ExpiringCache;

/// The upper 16 rows of a skin are the head and what is worn on it.
const HEAD: usize = 64 * 16 * 4;

/// By the skin of the player and the URL of the head
static MERGED_SKINS: LazyLock<ExpiringCache<(String, String), SkinData>> =
    LazyLock::new(|| ExpiringCache::with_limit(Duration::from_secs(60 * 60), 10_000));

/// The slot of the player inventory for what is worn on the head
pub const HELMET_SLOT: i32 = 5;

/// Shows what someone has put on their head, as far as it is about player heads.
pub fn update_head(session: &GeyserSession, avatar: Avatar, item: &GeyserItemStack) {
    let is_head = is_player_head(session, item);
    match item.component_patch().and_then(DataComponents::get_profile) {
        Some(profile) if is_head => set_head(session, avatar, profile),
        _ => restore_original_skin(session, avatar),
    }
}

pub fn is_player_head(session: &GeyserSession, item: &GeyserItemStack) -> bool {
    !item.is_empty()
        && session
            .item_mappings()
            .get_mapping(item.java_id())
            .is_some_and(|mapping| mapping.java_identifier == "minecraft:player_head")
}

/// Ported from: `FakeHeadProvider.setHead`
fn set_head(session: &GeyserSession, avatar: Avatar, profile: &ResolvableProfile) {
    if session.entity_cache().read().custom_heads().read().get(&avatar.uuid) == Some(profile) {
        // We already did this, no need to re-compute
        return;
    }
    let Some(session) = session.get_arc() else { return };
    let resolved = resolve_profile(profile);
    let profile = profile.clone();
    tokio::spawn(super::web::for_session(session.session_id(), async move {
        let skin = profile_textures(&resolved.await).and_then(|textures| textures.skin);
        let Some(head) = skin else { return };
        session.entity_cache().read().custom_heads().write().insert(avatar.uuid, profile);
        match merged_skin(&session, &avatar, to_https(&head.url)).await {
            Some(merged) => send_skin_packet(&session, &avatar, &merged),
            None => tracing::error!(
                "Couldn't merge the skin of {} with a head: the skin took too long to load",
                crate::privacy::runtime_detail(&avatar.username)
            ),
        }
    }));
}

/// Ported from: `FakeHeadProvider.restoreOriginalSkin`
pub fn restore_original_skin(session: &GeyserSession, avatar: Avatar) {
    let head = session.entity_cache().read().custom_heads().write().remove(&avatar.uuid);
    if head.is_some() {
        super::manager::request_and_handle_skin_and_cape(session, avatar);
    }
}

async fn merged_skin(
    session: &Arc<GeyserSession>,
    avatar: &Avatar,
    head_url: String,
) -> Option<SkinData> {
    let key = (avatar.skin_id(), head_url);
    if let Some(merged) = MERGED_SKINS.get(&key) {
        return Some(merged);
    }
    let original = request_skin_data(avatar, session);
    let original = tokio::time::timeout(Duration::from_secs(5), original).await.ok()?;
    let head = request_skin(&key.1).await;
    let merged = merge(original, &head, &key.1);
    MERGED_SKINS.insert(key, merged.clone());
    Some(merged)
}

fn merge(original: SkinData, head: &Skin, head_url: &str) -> SkinData {
    let mut pixels = original.skin.skin_data().to_vec();
    for (pixel, painted) in pixels.chunks_exact_mut(4).zip(head.skin_data()[..HEAD].chunks_exact(4)) {
        pixel.copy_from_slice(if painted[3] == 0 { &[0; 4] } else { painted });
    }
    let geometry = if original.geometry.geometry_name == SkinGeometry::slim().geometry_name {
        SkinGeometry::wearing_custom_skull_slim()
    } else {
        SkinGeometry::wearing_custom_skull()
    };
    // Tied to both skins and not to the player, who can change skins while playing
    let id = format!("customPlayerHead_{head_url}_{}", original.skin.texture_url);
    SkinData::new(Skin::new(id, pixels), original.cape, geometry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::types::Cape;

    #[test]
    fn only_the_head_is_repainted() {
        let player = Skin::new("player", vec![1; 64 * 64 * 4]);
        let mut head = vec![2; 64 * 32 * 4];
        head[3] = 0;
        let original = SkinData::new(player, Cape::empty(), SkinGeometry::slim());

        let merged = merge(original, &Skin::new("head", head), "http://head");

        assert_eq!(merged.skin.texture_url(), "customPlayerHead_http://head_player");
        assert_eq!(merged.geometry, SkinGeometry::wearing_custom_skull_slim());
        let pixels = merged.skin.skin_data();
        assert_eq!(pixels.len(), 64 * 64 * 4);
        assert_eq!(pixels[..4], [0; 4], "transparent pixels don't show the skin below");
        assert!(pixels[4..HEAD].iter().all(|byte| *byte == 2));
        assert!(pixels[HEAD..].iter().all(|byte| *byte == 1));
    }

    #[test]
    fn other_geometries_become_the_wide_one() {
        let player = Skin::new("player", vec![1; 64 * 64 * 4]);
        let original = SkinData::new(player.clone(), Cape::empty(), SkinGeometry::wide());
        assert_eq!(merge(original, &player, "").geometry, SkinGeometry::wearing_custom_skull());
    }
}
