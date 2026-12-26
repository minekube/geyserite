//! Loads the skins and capes of players, and remembers them
//!
//! Ported from: org/geysermc/geyser/skin/SkinProvider.java

use std::collections::HashMap;
use std::future::Future;
use std::hash::Hash;
use std::panic::{resume_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime};

use base64::Engine;
use bedrock_protocol_rs::packet::PlayerListSkin;
use futures::future::{BoxFuture, Shared};
use futures::FutureExt;
use geyserite_api::{AuthType, EventBus};
use image::RgbaImage;
use parking_lot::{Mutex, RwLock};
use tokio::sync::Semaphore;
use uuid::Uuid;

use super::avatar::Avatar;
use super::provided;
use super::types::{Cape, GameProfileData, Skin, SkinData, SkinGeometry};
use crate::auth::name_uuid_from_bytes;
use crate::event::SessionSkinApplyEvent;
use crate::geyser::Geyser;
use crate::session::GeyserSession;
use crate::util::expiring_cache::ExpiringCache;
use crate::util::interner::{Interned, Interner};

const KEEP: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(60 * 60 * 24);

/// Bedrock shows a transparent base layer where Java shows a solid one. A set bit marks a pixel
/// that has to be opaque.
static SKIN_MASK: LazyLock<Vec<u8>> = LazyLock::new(|| {
    base64::engine::general_purpose::STANDARD
        .decode("AP//AAAAAAAA//8AAAAAAAD//wAAAAAAAP//AAAAAAAA//8AAAAAAAD//wAAAAAAAP//AAAAAAAA//8AAAAAAP////8AAAAA/////wAAAAD/////AAAAAP////8AAAAA/////wAAAAD/////AAAAAP////8AAAAA/////wAAAADwD/D/D/8AAPAP8P8P/wAA8A/w/w//AADwD/D/D/8AAP///////w8A////////DwD///////8PAP///////w8A////////DwD///////8PAP///////w8A////////DwD///////8PAP///////w8A////////DwD///////8PAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAADwD/APAAAAAPAP8A8AAAAA8A/wDwAAAADwD/APAAAAAP////8AAAAA/////wAAAAD/////AAAAAP////8AAAAA/////wAAAAD/////AAAAAP////8AAAAA/////wAAAAD/////AAAAAP////8AAAAA/////wAAAAD/////AAA=")
        .expect("SkinProvider SKIN_MASK is valid base64")
});

/// The same for skins from before 1.8, which are half as high.
static SKIN_MASK_LEGACY: LazyLock<Vec<u8>> = LazyLock::new(|| {
    base64::engine::general_purpose::STANDARD
        .decode("AP//AAAAAAAA//8AAAAAAAD//wAAAAAAAP//AAAAAAAA//8AAAAAAAD//wAAAAAAAP//AAAAAAAA//8AAAAAAP////8AAAAA/////wAAAAD/////AAAAAP////8AAAAA/////wAAAAD/////AAAAAP////8AAAAA/////wAAAADwD/D/D/APAPAP8P8P8A8A8A/w/w/wDwDwD/D/D/APAP////////8A/////////wD/////////AP////////8A/////////wD/////////AP////////8A/////////wD/////////AP////////8A/////////wD/////////AA==")
        .expect("SkinProvider SKIN_MASK_LEGACY is valid base64")
});

/// Loads something once however many ask for it at the same time, and remembers it for an hour.
pub(super) struct Loader<K, V: Clone> {
    loaded: ExpiringCache<K, V>,
    loading: Mutex<HashMap<K, Shared<BoxFuture<'static, V>>>>,
}

impl<K, V> Loader<K, V>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    /// See [`ExpiringCache::with_max_size`]
    pub(super) fn new(max_size: usize, size_of: fn(&K, &V) -> usize) -> Self {
        Self { loaded: ExpiringCache::new(KEEP).with_max_size(max_size, size_of), loading: Mutex::new(HashMap::new()) }
    }

    pub(super) fn clean(&self) {
        self.loaded.clean();
    }

    /// Starts to load right away, also if nobody waits for it.
    pub(super) fn get(
        &'static self,
        key: K,
        load: impl Future<Output = V> + Send + 'static,
    ) -> Shared<BoxFuture<'static, V>> {
        let mut loading = self.loading.lock();
        if let Some(running) = loading.get(&key) {
            return running.clone();
        }
        if let Some(value) = self.loaded.get(&key) {
            return futures::future::ready(value).boxed().shared();
        }
        let task = tokio::spawn(super::web::for_session(super::web::session_id(), {
            let key = key.clone();
            async move {
                let value = AssertUnwindSafe(load).catch_unwind().await;
                let mut loading = self.loading.lock();
                if let Ok(value) = &value {
                    self.loaded.insert(key.clone(), value.clone());
                }
                loading.remove(&key);
                drop(loading);
                // Who waits for it fails as well, but the next one who asks starts again
                value.unwrap_or_else(|panic| resume_unwind(panic))
            }
        }));
        let running = async move { task.await.unwrap_or_else(|error| resume_unwind(error.into_panic())) };
        let running = running.boxed().shared();
        loading.insert(key, running.clone());
        running
    }

    pub(super) fn loaded(&self, key: &K) -> Option<V> {
        self.loaded.get(key)
    }
}

/// How many bytes of skins and of capes are remembered, which are more than 1000 skins.
///
/// A decision that differs from Java, which only forgets them after an hour: 100 players have to fit into
/// 64 MB, and on a large server the skins of an hour alone would be 16 to 24 MB. Together with the painted
/// heads and the profiles all skins that are only remembered have 5 MB at most. What wasn't used the longest
/// goes first. If it is needed again it comes from the image folder, or from Mojang if `cache-images` is 0.
/// Until then a player who is listed again has a default skin for a moment. Who is seen already keeps the
/// skin, as the client has it. What Bedrock players brought isn't limited by this, it stays until they leave.
const MAX_SKINS: usize = 3 * 1024 * 1024;
const MAX_CAPES: usize = 512 * 1024;

static JAVA_SKINS: LazyLock<Loader<String, Skin>> = LazyLock::new(|| {
    Loader::new(MAX_SKINS, |url, skin| url.len() + skin.texture_url.len() + skin.skin_data.compressed_size())
});
static JAVA_CAPES: LazyLock<Loader<String, Cape>> = LazyLock::new(|| {
    Loader::new(MAX_CAPES, |url, cape| url.len() + cape.texture_url.len() + cape.cape_data.compressed_size())
});
/// Those of the players who are connected. They are removed when a player leaves, and not before.
static BEDROCK_SKINS: LazyLock<ExpiringCache<Uuid, Skin>> =
    LazyLock::new(|| ExpiringCache::new(KEEP));
static BEDROCK_CAPES: LazyLock<ExpiringCache<Uuid, Cape>> =
    LazyLock::new(|| ExpiringCache::new(KEEP));
static BEDROCK_GEOMETRIES: LazyLock<RwLock<HashMap<Uuid, Interned<SkinGeometry>>>> =
    LazyLock::new(Default::default);
/// Most players have the same geometry, which has up to 512 KB
static GEOMETRIES: LazyLock<Interner<SkinGeometry>> = LazyLock::new(Interner::default);

/// Forgets what nobody asked for in an hour. It also happens when something new comes, but after the
/// last player left there may be nothing new for a long time.
pub(crate) async fn clean_caches() {
    let mut interval = tokio::time::interval(Duration::from_secs(5 * 60));
    loop {
        interval.tick().await;
        JAVA_SKINS.clean();
        JAVA_CAPES.clean();
        BEDROCK_SKINS.clean();
        BEDROCK_CAPES.clean();
        super::manager::clean_profiles();
        super::fake_head_provider::clean_merged_skins();
    }
}

/// Pink and black squares, for when there is nothing better
static EMPTY_SKIN_IMAGE: LazyLock<RgbaImage> = LazyLock::new(|| {
    const PINK: image::Rgba<u8> = image::Rgba([0xF8, 0x00, 0xF8, 0xFF]);
    const BLACK: image::Rgba<u8> = image::Rgba([0x00, 0x00, 0x00, 0xFF]);
    RgbaImage::from_fn(64, 64, |x, y| if (y > 32) == (x >= 32) { PINK } else { BLACK })
});

static EMPTY_SKIN: LazyLock<Skin> =
    LazyLock::new(|| Skin::with_failed("geysermc:empty", EMPTY_SKIN_IMAGE.as_raw().clone(), true));

/// `SkinProvider.EMPTY_SKIN`
pub fn empty_skin() -> Skin {
    EMPTY_SKIN.clone()
}

/// Width and height of an image from the number of bytes it has, as in `ImageData.of`. `None` if
/// Bedrock has no use for that size.
pub(crate) fn image_size(bytes: usize) -> Option<(u32, u32)> {
    match bytes / 4 {
        _ if bytes % 4 != 0 => None,
        0 => Some((0, 0)),
        2048 => Some((64, 32)),
        4096 => Some((64, 64)),
        8192 => Some((128, 64)),
        16384 => Some((128, 128)),
        65536 => Some((256, 256)),
        _ => None,
    }
}

/// A skin for the waypoints of whatever isn't a player, because Bedrock requires one.
///
/// Ported from: `SkinProvider.EMPTY_SERIALIZED_SKIN`
pub fn empty_serialized_skin() -> PlayerListSkin {
    // `SerializedSkin` wraps the legacy geometry name into a resource patch. The name Geyser
    // gives it already is one, so it ends up in there twice.
    let geometry_name = serde_json::Value::from(SkinGeometry::slim().geometry_name()).to_string();
    PlayerListSkin {
        skin_id: "skinId".to_string(),
        skin_resource_patch: format!("{{\"geometry\" : {{\"default\" : {geometry_name}}}}}"),
        skin_width: 64,
        skin_height: 64,
        skin_data: EMPTY_SKIN_IMAGE.as_raw().clone(),
        geometry_data_engine_version: "0.0.0".to_string(),
        full_skin_id: "emptyFullSkinId".to_string(),
        arm_size: "wide".to_string(),
        skin_color: "#0".to_string(),
        premium: true,
        trusted: true,
        ..Default::default()
    }
}

/// Deletes the images nobody needed for as long as the config says, once a day.
///
/// Ported from: `SkinProvider.registerCacheImageTask`
pub async fn clean_image_cache(config_folder: &Path, days: i32) {
    let days = match u32::try_from(days) {
        Ok(days) if days > 0 => days,
        _ => return,
    };
    let folder = image_folder(config_folder);
    tokio::time::sleep(10 * DAY).await;
    loop {
        let count = delete_unused_images(&folder, days * DAY);
        if count > 0 {
            tracing::debug!("Removed {count} cached image files as they have expired");
        }
        tokio::time::sleep(DAY).await;
    }
}

fn image_folder(config_folder: &Path) -> PathBuf {
    config_folder.join("cache").join("images")
}

fn delete_unused_images(folder: &Path, unused_for: Duration) -> usize {
    let Ok(files) = std::fs::read_dir(folder) else { return 0 };
    files
        .flatten()
        .filter(|file| {
            let used = file.metadata().and_then(|metadata| metadata.modified());
            let unused = used.ok().and_then(|used| used.elapsed().ok());
            unused.is_some_and(|unused| unused > unused_for)
                && std::fs::remove_file(file.path()).is_ok()
        })
        .count()
}

/// Ported from: `SkinProvider.getCachedSkin`
pub(super) fn cached_skin(url: &str) -> Option<Skin> {
    JAVA_SKINS.loaded(&url.to_string())
}

/// Ported from: `SkinProvider.getCachedCape`
pub(super) fn cached_cape(url: &str) -> Option<Cape> {
    JAVA_CAPES.loaded(&url.to_string())
}

/// Ported from: `GeyserImpl.connectionByUuid`
pub(crate) fn connection_by_uuid(uuid: &Uuid) -> Option<Arc<GeyserSession>> {
    Geyser::try_instance()?.session_manager().get_session(uuid)
}

/// What someone looks like if the server doesn't say, or if that couldn't be loaded.
///
/// Ported from: `SkinProvider.determineFallbackSkinData`
pub fn determine_fallback_skin_data(uuid: Uuid) -> SkinData {
    // On a server in online mode a Bedrock player shows up with the skin of their Java account
    let online = Geyser::try_instance()
        .is_some_and(|geyser| geyser.config().remote.auth_type == AuthType::Online);
    fallback_skin_data(uuid, !online && connection_by_uuid(&uuid).is_some())
}

pub(crate) fn fallback_skin_data(uuid: Uuid, is_bedrock: bool) -> SkinData {
    let (skin, cape) = if is_bedrock {
        (BEDROCK_SKINS.get(&uuid), BEDROCK_CAPES.get(&uuid))
    } else {
        (None, None)
    };
    let (skin, geometry) = match skin {
        Some(skin) => {
            let geometry = BEDROCK_GEOMETRIES.read().get(&uuid).map(|geometry| SkinGeometry::clone(geometry));
            (skin, geometry.unwrap_or_default())
        }
        None => {
            let (skin, slim) = provided::default_player_skin(uuid);
            (skin, SkinGeometry::for_model(slim))
        }
    };
    SkinData::new(skin, cape.unwrap_or_else(Cape::empty), geometry)
}

/// Ported from: `SkinProvider.getCachedBedrockCape`
fn cached_bedrock_cape(uuid: &Uuid) -> Option<Cape> {
    connection_by_uuid(uuid)?;
    BEDROCK_CAPES.get(uuid)
}

/// Ported from: `SkinProvider.requestSkinData`
pub(super) async fn request_skin_data(avatar: &Avatar, session: &GeyserSession) -> SkinData {
    let Some(data) = GameProfileData::from_textures(avatar.textures.as_deref()) else {
        // This player likely does not have a textures property
        return determine_fallback_skin_data(avatar.uuid);
    };

    let (skin, mut cape) = tokio::join!(
        request_skin(&data.skin_url),
        request_cape(data.cape_url.as_deref().unwrap_or_default())
    );
    // Not a Java player, so maybe one from Bedrock who brought a cape
    if cape.failed && avatar.uuid.get_version_num() != 4 {
        cape = cached_bedrock_cape(&avatar.uuid).unwrap_or_else(Cape::empty);
    }
    let original = SkinData::new(skin, cape, SkinGeometry::for_model(data.is_slim));

    let Some(geyser) = Geyser::try_instance() else { return original };
    let mut event = SessionSkinApplyEvent::new(
        session.session_id(),
        avatar.username.clone(),
        avatar.uuid,
        data.is_slim,
        connection_by_uuid(&avatar.uuid).is_some(),
        original.clone(),
    );
    geyser.event_bus().fire(&mut event);
    let changed = event.skin_data;
    if changed.skin.skin_data.dimensions().is_none() || changed.cape.cape_data.dimensions().is_none() {
        tracing::warn!("An extension gave a player a skin or cape of a size Bedrock can't show");
        return original;
    }
    changed
}

/// Ported from: `SkinProvider.requestSkin`
pub(super) fn request_skin(url: &str) -> Shared<BoxFuture<'static, Skin>> {
    if url.is_empty() {
        return futures::future::ready(empty_skin()).boxed().shared();
    }
    let url = url.to_string();
    JAVA_SKINS.get(url.clone(), async move {
        match request_image(&url, false).await {
            Ok(image) => Skin::new(url, image.into_raw()),
            Err(error) => {
                tracing::debug!("Couldn't load a skin: {error}");
                Skin::with_failed("empty", empty_skin().skin_data, true)
            }
        }
    })
}

/// Ported from: `SkinProvider.requestCape`
fn request_cape(url: &str) -> Shared<BoxFuture<'static, Cape>> {
    if url.is_empty() {
        return futures::future::ready(Cape::empty()).boxed().shared();
    }
    let url = url.to_string();
    JAVA_CAPES.get(url.clone(), async move {
        let cape = match request_image(&url, true).await {
            Ok(image) => image.into_raw(),
            Err(error) => {
                tracing::debug!("Couldn't load a cape: {error}");
                Vec::new()
            }
        };
        let id = url.trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_string();
        let failed = cape.is_empty();
        Cape::with_failed(url, id, cape, failed)
    })
}

/// Ported from: `SkinProvider.storeBedrockSkin`
pub(super) fn store_bedrock_skin(player: Uuid, skin_id: &str, skin_data: &[u8]) {
    BEDROCK_SKINS.insert(player, Skin::new(skin_id, skin_data));
}

/// Ported from: `SkinProvider.storeBedrockCape`
pub(super) fn store_bedrock_cape(player: Uuid, cape_id: &str, cape_data: &[u8]) {
    BEDROCK_CAPES.insert(player, Cape::new(cape_id, cape_id, cape_data));
}

/// Ported from: `SkinProvider.removeBedrockSkin`
pub(crate) fn remove_bedrock_skin(player: &Uuid) {
    BEDROCK_SKINS.remove(player);
    BEDROCK_CAPES.remove(player);
    BEDROCK_GEOMETRIES.write().remove(player);
}

/// Ported from: `SkinProvider.storeBedrockGeometry`
pub(super) fn store_bedrock_geometry(player: Uuid, name: &str, data: &str) {
    let geometry = GEOMETRIES.intern(SkinGeometry::new(name, data));
    BEDROCK_GEOMETRIES.write().insert(player, geometry);
}

/// Loads an image from the cache folder or from Mojang, and makes it one Bedrock can show.
///
/// Ported from: `SkinProvider.requestImage`
pub(crate) async fn request_image(url: &str, is_cape: bool) -> Result<RgbaImage, String> {
    let (folder, days) = match Geyser::try_instance() {
        Some(geyser) => {
            (Some(image_folder(geyser.config_folder())), geyser.config().advanced.cache_images)
        }
        None => (None, 0),
    };
    let image = load_image(url, folder.as_deref(), days > 0).await?;
    in_background(move || if is_cape { Ok(fit_cape(image)) } else { make_base_layer_opaque(image) }).await?
}

/// Works with files and images, which can take a while and would hold up the players in the same thread.
/// The images come from strangers: if one of them makes this panic, it couldn't be loaded, and that is all.
///
/// Ported from: `SkinProvider.getExecutorService`, for how many it does at once
async fn in_background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    static THREADS: Semaphore = Semaphore::const_new(14);
    let _thread = THREADS.acquire().await.expect("it is never closed");
    tokio::task::spawn_blocking(work).await.map_err(|error| error.to_string())
}

async fn load_image(url: &str, folder: Option<&Path>, keep: bool) -> Result<RgbaImage, String> {
    let file = folder.map(|folder| folder.join(format!("{}.png", name_uuid_from_bytes(url))));
    if let Some(file) = file.clone() {
        if let Ok(Some(image)) = in_background(move || read_cached_image(&file)).await {
            return Ok(image);
        }
    }

    let downloaded = if super::texture_url_checker::is_allowed_texture_domain(url) {
        Some(super::web::get(url).await?)
    } else {
        None
    };
    in_background(move || {
        let image = match downloaded {
            Some(bytes) => image::load_from_memory(&bytes).map_err(|error| error.to_string())?.to_rgba8(),
            None => EMPTY_SKIN_IMAGE.clone(),
        };
        if let Some(file) = file.filter(|_| keep) {
            save_image(&image, &file);
        }
        Ok(image)
    })
    .await?
}

fn save_image(image: &RgbaImage, file: &Path) {
    let folder = file.parent().expect("it is in the folder for images");
    let written =
        std::fs::create_dir_all(folder).map_err(image::ImageError::from).and_then(|()| image.save(file));
    if let Err(error) = written {
        tracing::error!("Failed to write a skin to {}: {error}", file.display());
    }
}

fn read_cached_image(file: &Path) -> Option<RgbaImage> {
    let image = image::open(file).ok()?.to_rgba8();
    // The task that deletes images goes by when they were last used
    let _ = std::fs::File::options()
        .write(true)
        .open(file)
        .and_then(|file| file.set_modified(SystemTime::now()));
    Some(image)
}

fn make_base_layer_opaque(mut image: RgbaImage) -> Result<RgbaImage, String> {
    let mask = match image.dimensions() {
        (64, 64) => &*SKIN_MASK,
        (64, 32) => &*SKIN_MASK_LEGACY,
        (width, height) => return Err(format!("a skin can't be {width}x{height}")),
    };
    for (index, pixel) in image.pixels_mut().enumerate() {
        if (mask[index >> 3] >> (index & 7)) & 1 != 0 {
            pixel.0[3] = u8::MAX;
        }
    }
    Ok(image)
}

/// Bedrock wants capes to be 64x32.
fn fit_cape(cape: RgbaImage) -> RgbaImage {
    let (width, height) = cape.dimensions();
    if width > 64 || height > 32 {
        // Prevent weirdly-scaled capes from being cut off
        let mut canvas = RgbaImage::new(128, 64);
        image::imageops::replace(&mut canvas, &cape, 0, 0);
        halve(&canvas)
    } else if width < 64 || height < 32 {
        let mut canvas = RgbaImage::new(64, 32);
        image::imageops::replace(&mut canvas, &cape, 0, 0);
        canvas
    } else {
        cape
    }
}

/// Makes every pixel the average of the four it covers, of which transparent ones have no color.
fn halve(image: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn(image.width() / 2, image.height() / 2, |x, y| {
        let covered = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| image.get_pixel(2 * x + dx, 2 * y + dy).0);
        let alpha: u32 = covered.iter().map(|pixel| u32::from(pixel[3])).sum();
        if alpha == 0 {
            return image::Rgba([0; 4]);
        }
        let color = |channel: usize| {
            let sum: u32 =
                covered.iter().map(|pixel| u32::from(pixel[channel]) * u32::from(pixel[3])).sum();
            ((sum + alpha / 2) / alpha) as u8
        };
        image::Rgba([color(0), color(1), color(2), ((alpha + 2) / 4) as u8])
    })
}

async fn get_json(url: &str) -> Option<serde_json::Value> {
    let answer = match super::web::get(url).await {
        Ok(answer) => serde_json::from_slice(&answer).map_err(|error| error.to_string()),
        Err(error) => Err(error),
    };
    answer
        .inspect_err(|error| tracing::debug!("Mojang didn't tell about a profile: {error}"))
        .ok()
}

/// Ported from: `SkinProvider.requestUsernameFromUUID`
pub async fn request_username_from_uuid(uuid: Uuid) -> Option<String> {
    let url = format!("https://api.minecraftservices.com/minecraft/profile/lookup/{}", uuid.simple());
    Some(get_json(&url).await?.get("name")?.as_str()?.to_string())
}

/// Ported from: `SkinProvider.requestUUIDFromUsername`
pub async fn request_uuid_from_username(username: &str) -> Option<Uuid> {
    let url = format!(
        "https://api.mojang.com/users/profiles/minecraft/{}",
        crate::util::web::url_encode(username)
    );
    get_json(&url).await?.get("id")?.as_str()?.parse().ok()
}

/// Ported from: `SkinProvider.requestTexturesFromUUID`
pub async fn request_textures_from_uuid(uuid: Uuid) -> Option<String> {
    let url = format!("https://sessionserver.mojang.com/session/minecraft/profile/{}", uuid.simple());
    Some(get_json(&url).await?.get("properties")?.get(0)?.get("value")?.as_str()?.to_string())
}

/// Ported from: `SkinProvider.requestTexturesFromUsername`
pub async fn request_textures_from_username(username: &str) -> Option<String> {
    request_textures_from_uuid(request_uuid_from_username(username).await?).await
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::skin::web::testing::{answer, png, requests};

    const RED: image::Rgba<u8> = image::Rgba([255, 0, 0, 255]);

    fn texture(name: &str) -> String {
        format!("https://textures.minecraft.net/texture/{name}")
    }

    #[tokio::test]
    async fn loads_only_once_for_everyone_who_asks() {
        static LOADER: LazyLock<Loader<&str, usize>> = LazyLock::new(|| Loader::new(100, |_, _| 1));
        static LOADS: AtomicUsize = AtomicUsize::new(0);
        let get = || {
            LOADER.get("key", async {
                tokio::task::yield_now().await;
                LOADS.fetch_add(1, Ordering::Relaxed)
            })
        };
        assert_eq!(LOADER.loaded(&"key"), None);
        assert_eq!(tokio::join!(get(), get()), (0, 0));
        assert_eq!(get().await, 0);
        assert_eq!(LOADER.loaded(&"key"), Some(0));
    }

    #[tokio::test]
    async fn what_failed_can_be_loaded_again() {
        static LOADER: LazyLock<Loader<&str, usize>> = LazyLock::new(|| Loader::new(100, |_, _| 1));
        let failed = tokio::spawn(LOADER.get("key", async { panic!("this is meant to happen") }));
        assert!(failed.await.is_err());
        assert_eq!(LOADER.get("key", async { 1 }).await, 1);
    }

    #[tokio::test]
    async fn images_are_kept_in_the_cache_folder() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().join("images");
        let url = texture("kept");
        let image = RgbaImage::from_pixel(64, 64, RED);
        answer(&url, png(&image));

        assert_eq!(load_image(&url, Some(&folder), false).await.unwrap(), image);
        assert!(!folder.exists());
        for _ in 0..2 {
            assert_eq!(load_image(&url, Some(&folder), true).await.unwrap(), image);
        }
        assert_eq!(requests(&url), 2, "the last one comes from the folder");

        assert_eq!(delete_unused_images(&folder, DAY), 0);
        let file = std::fs::read_dir(&folder).unwrap().next().unwrap().unwrap().path();
        let make_old = |file: &Path| {
            let opened = std::fs::File::options().write(true).open(file).unwrap();
            opened.set_modified(SystemTime::now() - 2 * DAY).unwrap();
        };
        make_old(&file);
        load_image(&url, Some(&folder), true).await.unwrap();
        assert_eq!(delete_unused_images(&folder, DAY), 0, "it was just used");
        make_old(&file);
        assert_eq!(delete_unused_images(&folder, DAY), 1);
        assert!(!file.exists());
    }

    #[tokio::test]
    async fn images_hold_up_nobody_and_a_panic_is_only_an_error() {
        // There is only one thread, so this would wait forever in there
        let (go_on, blocked) = std::sync::mpsc::channel();
        let slow = in_background(move || blocked.recv_timeout(Duration::from_secs(10)).is_ok());
        let other = async { go_on.send(()).unwrap() };
        assert_eq!(tokio::join!(slow, other).0, Ok(true));

        let failed = in_background(|| panic!("this is meant to happen")).await;
        assert!(failed.is_err());
        assert_eq!(in_background(|| 5).await, Ok(5));
    }

    #[tokio::test]
    async fn other_hosts_are_never_asked() {
        let url = "https://example.com/skin.png";
        assert_eq!(load_image(url, None, false).await.unwrap(), *EMPTY_SKIN_IMAGE);
        assert_eq!(requests(url), 0);
    }

    #[tokio::test]
    async fn what_can_not_be_loaded_has_failed() {
        let skin = request_skin(&texture("missing")).await;
        assert!(skin.failed);
        assert_eq!(skin.skin_data(), EMPTY_SKIN_IMAGE.as_raw().as_slice());
        assert!(request_cape(&texture("missing")).await.failed);

        answer(&texture("odd"), png(&RgbaImage::new(65, 64)));
        assert!(request_skin(&texture("odd")).await.failed);
    }

    #[test]
    fn only_the_base_layer_has_to_be_opaque() {
        for height in [64, 32] {
            let image = make_base_layer_opaque(RgbaImage::new(64, height)).unwrap();
            assert_eq!(image.get_pixel(8, 8).0, [0, 0, 0, 255], "the face");
            assert_eq!(image.get_pixel(40, 8).0, [0; 4], "the hat");
            assert_eq!(image.get_pixel(20, 20).0, [0, 0, 0, 255], "the body");
        }
    }

    #[test]
    fn capes_are_made_to_fit() {
        let small = fit_cape(RgbaImage::from_pixel(22, 17, RED));
        assert_eq!(small.dimensions(), (64, 32));
        assert_eq!((*small.get_pixel(21, 16), small.get_pixel(22, 16).0), (RED, [0; 4]));

        let large = fit_cape(RgbaImage::from_pixel(128, 64, RED));
        assert_eq!(large, RgbaImage::from_pixel(64, 32, RED));

        let mut half = RgbaImage::new(2, 2);
        half.put_pixel(0, 0, RED);
        half.put_pixel(1, 0, image::Rgba([0, 0, 255, 255]));
        assert_eq!(halve(&half).get_pixel(0, 0).0, [128, 0, 128, 128]);
    }

    #[test]
    fn bedrock_players_keep_the_look_they_brought() {
        let uuid = Uuid::from_u128(0xBED);
        let default = provided::default_player_skin(uuid);
        assert_eq!(fallback_skin_data(uuid, true).skin.texture_url, default.0.texture_url);

        let mut own = crate::auth::SkinData::default();
        own.skin_id = "own skin".to_string();
        own.skin_data = vec![7; 64 * 64 * 4];
        own.skin_resource_patch = "own patch".to_string();
        own.geometry_data = "own geometry".to_string();
        own.cape_id = "own cape".to_string();
        own.cape_data = vec![8; 64 * 32 * 4];
        crate::skin::manager::handle_bedrock_skin(uuid, &own);

        let shown = fallback_skin_data(uuid, true);
        assert_eq!(&*shown.skin.texture_url, "own skin");
        assert_eq!(shown.skin.skin_data(), [7; 64 * 64 * 4]);
        assert_eq!(&*shown.cape.cape_id, "own cape");
        assert_eq!(shown.geometry, SkinGeometry::new("own patch", "own geometry"));

        // Someone else with the same ids gets their own images
        let other = Uuid::from_u128(0xBEE);
        own.skin_data = vec![9; 64 * 64 * 4];
        own.cape_data = vec![9; 256 * 256 * 4];
        own.geometry_data = " ".repeat(512 * 1024);
        crate::skin::manager::handle_bedrock_skin(other, &own);
        assert_eq!(fallback_skin_data(uuid, true).skin.skin_data()[0], 7);
        let shown = fallback_skin_data(other, true);
        assert_eq!(shown.skin.skin_data()[0], 9);
        assert_eq!(shown.cape.cape_id, Cape::empty().cape_id, "it is too large");
        assert_eq!(shown.geometry, SkinGeometry::default(), "it is too large");

        remove_bedrock_skin(&uuid);
        assert_eq!(fallback_skin_data(uuid, true).skin.texture_url, default.0.texture_url);
        assert!(BEDROCK_GEOMETRIES.read().get(&uuid).is_none());
    }
}
