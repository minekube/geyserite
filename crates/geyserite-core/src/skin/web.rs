//! How the skin code reaches Mojang
//!
//! No Java counterpart: it only lets tests answer for Mojang.

#[cfg(not(test))]
pub(super) async fn get(url: &str) -> Result<Vec<u8>, String> {
    crate::util::web_utils::WebUtils::download_bytes(url).await.map_err(|error| error.to_string())
}

#[cfg(test)]
pub(super) use testing::get;

/// Tests say themselves what Mojang answers, so that they never use the network.
#[cfg(test)]
pub(crate) mod testing {
    use std::sync::LazyLock;

    use base64::Engine;
    use dashmap::DashMap;

    static ANSWERS: LazyLock<DashMap<String, Vec<u8>>> = LazyLock::new(DashMap::new);
    static REQUESTS: LazyLock<DashMap<String, usize>> = LazyLock::new(DashMap::new);

    pub(in crate::skin) async fn get(url: &str) -> Result<Vec<u8>, String> {
        *REQUESTS.entry(url.to_string()).or_default() += 1;
        tokio::task::yield_now().await;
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
