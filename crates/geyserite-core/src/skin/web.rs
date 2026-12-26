//! How the skin code reaches Mojang
//!
//! No Java counterpart: Java has a pool of threads for it. This also lets tests answer for Mojang.

use std::future::Future;

use crate::session::event_loop::current_session;
use crate::util::fair_queue::FairQueue;

/// As many threads as Java has for it. A server can name any number of players, and Mojang stops to
/// answer the whole proxy if there are too many requests.
///
/// Ported from: `SkinProvider.EXECUTOR_SERVICE`
static REQUESTS: FairQueue = FairQueue::new(14);

tokio::task_local! {
    /// The session that the requests of a task are for
    static SESSION: u64;
}

/// The session that something is loaded for right now, or 0 if that isn't known
pub(super) fn session_id() -> u64 {
    SESSION.try_with(|session| *session).ok().or_else(current_session).unwrap_or_default()
}

/// The requests in here are for this session. Sessions take turns, so one with many requests doesn't
/// make the others wait.
pub(crate) fn for_session<F: Future>(session: u64, requests: F) -> impl Future<Output = F::Output> {
    SESSION.scope(session, requests)
}

pub(super) async fn get(url: &str) -> Result<Vec<u8>, String> {
    let _permit = REQUESTS.acquire(session_id()).await;
    ask(url).await
}

#[cfg(not(test))]
async fn ask(url: &str) -> Result<Vec<u8>, String> {
    crate::util::web_utils::WebUtils::download_bytes(url).await.map_err(|error| error.to_string())
}

#[cfg(test)]
use testing::ask;

/// Tests say themselves what Mojang answers, so that they never use the network.
#[cfg(test)]
pub(crate) mod testing {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::LazyLock;

    use base64::Engine;
    use dashmap::DashMap;

    static ANSWERS: LazyLock<DashMap<String, Vec<u8>>> = LazyLock::new(DashMap::new);
    static REQUESTS: LazyLock<DashMap<String, usize>> = LazyLock::new(DashMap::new);

    /// How many requests run, and how many there were at most
    static RUNNING: AtomicUsize = AtomicUsize::new(0);
    pub(in crate::skin) static MOST_RUNNING: AtomicUsize = AtomicUsize::new(0);

    pub(super) async fn ask(url: &str) -> Result<Vec<u8>, String> {
        *REQUESTS.entry(url.to_string()).or_default() += 1;
        MOST_RUNNING.fetch_max(RUNNING.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        tokio::task::yield_now().await;
        RUNNING.fetch_sub(1, Ordering::SeqCst);
        let answer = ANSWERS.get(url).map(|answer| answer.clone());
        answer.ok_or_else(|| format!("no answer for {url}"))
    }

    pub(crate) fn answer(url: &str, body: impl Into<Vec<u8>>) {
        ANSWERS.insert(url.to_string(), body.into());
    }

    pub(crate) fn requests(url: &str) -> usize {
        REQUESTS.get(url).map_or(0, |count| *count)
    }

    pub(crate) fn png(image: &image::RgbaImage) -> Vec<u8> {
        let mut png = std::io::Cursor::new(Vec::new());
        image.write_to(&mut png, image::ImageFormat::Png).unwrap();
        png.into_inner()
    }

    /// Makes `texture` a skin of one color, and gives back the `textures` property for it.
    pub(crate) fn answer_skin(texture: &str, color: [u8; 4]) -> String {
        let url = format!("https://textures.minecraft.net/texture/{texture}");
        answer(&url, png(&image::RgbaImage::from_pixel(64, 64, image::Rgba(color))));
        textures_property(texture)
    }

    pub(crate) fn textures_property(texture: &str) -> String {
        base64::engine::general_purpose::STANDARD.encode(format!(
            r#"{{"textures":{{"SKIN":{{"url":"http://textures.minecraft.net/texture/{texture}"}}}}}}"#
        ))
    }
}
