//! Web utilities stub
//!
//! TODO: Port from: org/geysermc/geyser/util/WebUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/WebUtils.java

use crate::util::web::WebResult;

/// Web utility functions (stub)
pub struct WebUtils;

impl WebUtils {
    /// Download JSON from a URL
    pub async fn get_json<T>(_url: &str) -> WebResult<T>
    where
        T: serde::de::DeserializeOwned,
    {
        // TODO: Implement HTTP client functionality
        todo!("WebUtils::get_json requires porting HTTP client code")
    }

    /// Download bytes from a URL
    pub async fn download_bytes(_url: &str) -> WebResult<Vec<u8>> {
        // TODO: Implement HTTP client functionality
        todo!("WebUtils::download_bytes requires porting HTTP client code")
    }

    /// Post JSON and get response
    pub async fn post_json<T, R>(_url: &str, _body: &T) -> WebResult<R>
    where
        T: serde::Serialize,
        R: serde::de::DeserializeOwned,
    {
        // TODO: Implement HTTP client functionality
        todo!("WebUtils::post_json requires porting HTTP client code")
    }

    /// Get body as string from a URL (synchronous)
    pub fn get_body(_url: &str) -> Result<String, String> {
        // TODO: Implement HTTP client functionality
        Err("WebUtils::get_body not implemented".to_string())
    }

    /// Download a remote resource pack
    pub async fn download_remote_pack(_url: &str, _force: bool) -> Result<std::path::PathBuf, String> {
        // TODO: Implement remote pack download
        Err("WebUtils::download_remote_pack not implemented".to_string())
    }
}
