//! Capes and ears that players on Java Edition have from other websites than Mojang's
//!
//! No Java counterpart: Geyser has the extension [ThirdPartyCosmetics](https://github.com/GeyserMC/ThirdPartyCosmetics)
//! for it, by GeyserMC, under the MIT license. Unlike there, nobody waits for these websites: a player has the
//! normal skin until they answer.
//!
//! Ported from: org/geysermc/extension/thirdpartycosmetics/ThirdPartyCosmetics.java
//! Ported from: org/geysermc/extension/thirdpartycosmetics/capes/CapeFetcher.java
//! Ported from: org/geysermc/extension/thirdpartycosmetics/ears/EarsFetcher.java

use std::future::Future;
use std::io::Cursor;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use futures::FutureExt;
use image::{imageops, ImageFormat, ImageReader, Limits, RgbaImage};
use reqwest::redirect::Policy;
use reqwest::Client;
use tokio::sync::Semaphore;

use super::avatar::Avatar;
use super::manager::send_skin_packet;
use super::picture::Picture;
use super::provider::{halve, Loader};
use super::types::{Cape, GameProfileData, Skin, SkinData, SkinGeometry};
use crate::session::GeyserSession;
use crate::util::background::in_background;
use crate::util::fair_queue::FairQueue;
use crate::util::web::get_user_agent;

/// For one address, with the way to where it leads
const TIMEOUT: Duration = Duration::from_secs(3);
const MAX_REDIRECTS: usize = 3;
const MAX_DOWNLOAD: usize = 1024 * 1024;
/// 32 times as large as a normal cape
const MAX_WIDTH: u32 = 2048;
const MAX_HEIGHT: u32 = 1024;

/// The part of a skin that nothing else uses. The ears take 14x7 pixels of it.
const EARS_AT: (u32, u32) = (24, 0);
const EARS_SIZE: (u32, u32) = (16, 8);

/// Apart from those to Mojang, so that a website that doesn't answer never holds up a skin
static REQUESTS: FairQueue = FairQueue::new(14);
/// A large image needs 20 MB for a moment
static DECODING: Semaphore = Semaphore::const_new(1);

const MAX_CAPES: usize = 512 * 1024;
const MAX_EARS: usize = 128 * 1024;

/// By address, also those without an image
static CAPES: LazyLock<Loader<String, Option<Cape>>> = LazyLock::new(|| {
    Loader::new(MAX_CAPES, |url, cape| {
        url.len() + cape.as_ref().map_or(0, |cape| 2 * url.len() + cape.cape_data.compressed_size())
    })
});
static EARS: LazyLock<Loader<String, Option<EarsImage>>> = LazyLock::new(|| {
    Loader::new(MAX_EARS, |url, ears| {
        url.len() + ears.as_ref().map_or(0, |ears| ears.url.len() + ears.pixels.compressed_size())
    })
});

pub(super) fn clean() {
    CAPES.clean();
    EARS.clean();
}

#[derive(Clone)]
struct EarsImage {
    url: String,
    pixels: Picture,
}

enum Ears {
    /// The skin already has them, only the shape is missing
    OfSkin,
    Image(EarsImage),
}

/// Where to look for one player, with the address that counts most first
struct Addresses {
    capes: Vec<String>,
    ears: Vec<String>,
    has_ears: bool,
}

/// What there is for a player
struct Found {
    cape: Option<Cape>,
    ears: Option<Ears>,
}

impl Addresses {
    /// `None` if this player can't have anything
    fn of(session: &GeyserSession, avatar: &Avatar) -> Option<Self> {
        let config = &session.extras().cosmetics;
        // Only accounts of Java Edition have such a UUID, and the name becomes a part of the address
        if !(config.capes || config.ears) || avatar.uuid.get_version_num() != 4 || !is_java_name(&avatar.username) {
            return None;
        }
        let of_player = |is_on: bool, urls: &[String]| {
            let urls = if is_on { urls } else { &[] };
            urls.iter().map(|url| address(url, avatar)).collect()
        };
        // The one player who has ears in Java Edition itself
        let has_ears = config.ears && avatar.username == "deadmau5";
        Some(Self {
            capes: of_player(config.capes, &config.cape_urls),
            ears: of_player(config.ears && !has_ears, &config.ears_urls),
            has_ears,
        })
    }

    /// `None` as long as a website that counts more could still have something
    fn loaded(&self) -> Option<Found> {
        Some(self.found(first_loaded(&CAPES, &self.capes)?, first_loaded(&EARS, &self.ears)?))
    }

    async fn load(self) -> Found {
        let (cape, ears) = tokio::join!(first(&CAPES, &self.capes, load_cape), first(&EARS, &self.ears, load_ears));
        self.found(cape, ears)
    }

    fn found(&self, cape: Option<Cape>, ears: Option<EarsImage>) -> Found {
        Found { cape, ears: if self.has_ears { Some(Ears::OfSkin) } else { ears.map(Ears::Image) } }
    }
}

fn is_java_name(name: &str) -> bool {
    matches!(name.len(), 1..=16) && name.bytes().all(|letter| letter.is_ascii_alphanumeric() || letter == b'_')
}

fn address(url: &str, avatar: &Avatar) -> String {
    url.replace("{username}", &avatar.username)
        .replace("{full_uuid}", &avatar.uuid.to_string())
        .replace("{uuid}", &avatar.uuid.simple().to_string())
}

fn first_loaded<T: Clone + Send + Sync + 'static>(
    loader: &Loader<String, Option<T>>,
    urls: &[String],
) -> Option<Option<T>> {
    for url in urls {
        if let Some(found) = loader.loaded(url)? {
            return Some(Some(found));
        }
    }
    Some(None)
}

async fn first<T, F>(
    loader: &'static Loader<String, Option<T>>,
    urls: &[String],
    load: impl Fn(String) -> F,
) -> Option<T>
where
    T: Clone + Send + Sync + 'static,
    F: Future<Output = Option<T>> + Send + 'static,
{
    for url in urls {
        if let Some(found) = loader.get(url.clone(), load(url.clone())).await {
            return Some(found);
        }
    }
    None
}

/// Puts on what is known already.
pub(super) fn dress_from_cache(session: &GeyserSession, avatar: &Avatar, shown: SkinData, is_slim: bool) -> SkinData {
    match Addresses::of(session, avatar).and_then(|addresses| addresses.loaded()) {
        Some(found) => dress(shown, is_slim, found),
        None => shown,
    }
}

/// Whether [`dress_from_cache`] shows all there is
pub(super) fn are_loaded(session: &GeyserSession, avatar: &Avatar) -> bool {
    Addresses::of(session, avatar).is_none_or(|addresses| addresses.loaded().is_some())
}

/// Shows a player, and once more if a website has something for them. That can take a while, so `is_current` tells
/// whether they still are shown like this.
pub(super) async fn show(
    session: Arc<GeyserSession>,
    avatar: Avatar,
    shown: SkinData,
    is_current: impl Fn(&GeyserSession) -> bool,
) {
    let mut dressed = std::pin::pin!(request(&session, &avatar, &shown));
    if let Some(dressed) = (&mut dressed).now_or_never() {
        return send_skin_packet(&session, &avatar, &dressed.unwrap_or(shown));
    }
    send_skin_packet(&session, &avatar, &shown);
    // Who leaves meanwhile isn't kept by this
    let weak = Arc::downgrade(&session);
    drop(session);
    let Some(dressed) = dressed.await else { return };
    if let Some(session) = weak.upgrade().filter(|session| is_current(session)) {
        send_skin_packet(&session, &avatar, &dressed);
    }
}

/// The same player with what the websites have, or `None` if that is nothing. What an extension has changed
/// stays as it is, and who wears the head of someone else only gets the cape.
fn request(
    session: &GeyserSession,
    avatar: &Avatar,
    shown: &SkinData,
) -> impl Future<Output = Option<SkinData>> + Send + 'static {
    let own = GameProfileData::from_textures(avatar.textures.as_deref());
    let addresses = own.as_ref().and_then(|_| Addresses::of(session, avatar));
    let shown = shown.clone();
    async move {
        let own = own?;
        let mut found = addresses?.load().await;
        if *shown.cape.texture_url != *own.cape_url.unwrap_or_default() {
            found.cape = None;
        }
        if *shown.skin.texture_url != *own.skin_url || shown.geometry != SkinGeometry::for_model(own.is_slim) {
            found.ears = None;
        }
        let dressed = dress(shown.clone(), own.is_slim, found);
        (dressed != shown).then_some(dressed)
    }
}

fn dress(mut shown: SkinData, is_slim: bool, found: Found) -> SkinData {
    if let Some(cape) = found.cape {
        shown.cape = cape;
    }
    if let Some(ears) = found.ears {
        let skin = match ears {
            Ears::OfSkin => Some(shown.skin.clone()),
            Ears::Image(image) => with_ears(&shown.skin, &image),
        };
        if let Some(skin) = skin {
            shown.skin = skin;
            shown.geometry = SkinGeometry::ears(is_slim);
        }
    }
    shown
}

fn with_ears(skin: &Skin, ears: &EarsImage) -> Option<Skin> {
    let (width, height) = skin.skin_data.dimensions()?;
    if width != 64 {
        return None;
    }
    let mut pixels = RgbaImage::from_raw(width, height, skin.skin_data())?;
    let ears_image = RgbaImage::from_raw(EARS_SIZE.0, EARS_SIZE.1, ears.pixels.pixels())?;
    imageops::overlay(&mut pixels, &ears_image, EARS_AT.0.into(), EARS_AT.1.into());
    // The client takes the same id for the same skin
    Some(Skin::new(format!("{}#{}", skin.texture_url, ears.url), pixels.into_raw()))
}

async fn load_cape(url: String) -> Option<Cape> {
    let cape = load(&url, fit_cape).await?;
    Some(Cape::new(url.clone(), url, cape))
}

async fn load_ears(url: String) -> Option<EarsImage> {
    let pixels = load(&url, |image| {
        let mut ears = RgbaImage::new(EARS_SIZE.0, EARS_SIZE.1);
        imageops::replace(&mut ears, &image, 0, 0);
        ears
    });
    let pixels = pixels.await?;
    Some(EarsImage { url, pixels })
}

async fn load(url: &str, fit: fn(RgbaImage) -> RgbaImage) -> Option<Picture> {
    let downloaded = {
        let _permit = REQUESTS.acquire(super::web::session_id()).await;
        download(url, TIMEOUT).await
    };
    let image = match downloaded {
        Ok(image) => {
            let _turn = DECODING.acquire().await.expect("it is never closed");
            let picture = in_background(move || Some(Picture::from(fit(read_image(&image)?).into_raw()))).await;
            picture.map_err(|error| error.to_string()).and_then(|picture| picture.ok_or("no usable image".to_owned()))
        }
        Err(error) => Err(error),
    };
    // Who has nothing there is most players, and the address has the name of the player in it
    image.inspect_err(|error| tracing::debug!("No cape or ears: {}", crate::privacy::runtime_detail(error))).ok()
}

async fn download(url: &str, timeout: Duration) -> Result<Vec<u8>, String> {
    static CLIENT: LazyLock<Client> = LazyLock::new(|| {
        let client = Client::builder().user_agent(get_user_agent()).redirect(Policy::limited(MAX_REDIRECTS));
        client.build().expect("Failed to build HTTP client")
    });
    let answer = async {
        let mut response = CLIENT.get(url).send().await?.error_for_status()?;
        let mut body = Vec::new();
        while let Some(part) = response.chunk().await? {
            if body.len() + part.len() > MAX_DOWNLOAD {
                return Ok(None);
            }
            body.extend_from_slice(&part);
        }
        Ok::<_, reqwest::Error>(Some(body))
    };
    match tokio::time::timeout(timeout, answer).await {
        Ok(Ok(body)) => body.ok_or_else(|| format!("{url} has too much")),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err(format!("{url} took too long")),
    }
}

fn read_image(image: &[u8]) -> Option<RgbaImage> {
    let mut reader = ImageReader::with_format(Cursor::new(image), ImageFormat::Png);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_WIDTH);
    limits.max_image_height = Some(MAX_HEIGHT);
    reader.limits(limits);
    let image = reader.decode().ok()?.to_rgba8();
    // Not a cape and no ears either, but the pictures of an animation below each other for example
    (image.height() <= image.width()).then_some(image)
}

/// Ported from: `Utils.resizeCape` of the extension
fn fit_cape(cape: RgbaImage) -> RgbaImage {
    let (mut width, mut height) = (64, 32);
    while width < cape.width() || height < cape.height() {
        width *= 2;
        height *= 2;
    }
    let mut fitted = RgbaImage::new(width, height);
    imageops::replace(&mut fitted, &cape, 0, 0);
    while fitted.width() > 64 {
        fitted = halve(&fitted);
    }
    fitted
}

#[cfg(test)]
#[path = "cosmetics_tests.rs"]
mod tests;
