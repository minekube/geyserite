//! Lets the Global API turn the skins of Bedrock players into ones that Java players can see
//!
//! Starts with the legacy uploader, and switches to the skin conversion api once the Global API
//! says that it has it.
//!
//! Ported from: org/geysermc/geyser/skin/uploader/FloodgateSkinUploader.java

mod conversion;
mod data;
pub(crate) mod legacy;
mod socket;
#[cfg(test)]
mod testing;
mod watcher;

use std::sync::Arc;

use parking_lot::Mutex;

use self::conversion::SkinConversionUploader;
use self::data::SkinUploadData;
use self::legacy::{End, LegacySkinUploader};
use crate::constants::{SKIN_CONVERT_LEGACY_WS_URI, SKIN_CONVERT_URI, SKIN_CONVERT_WATCH_URI};
use crate::session::GeyserSession;

/// Where the Global API is
#[derive(Clone)]
struct Addresses {
    legacy: String,
    convert: String,
    watch: String,
}

/// Ported from: org/geysermc/geyser/skin/uploader/SkinUploader.java
enum SkinUploader {
    Legacy(Arc<LegacySkinUploader>),
    Conversion(Arc<SkinConversionUploader>),
    Closed,
}

pub struct FloodgateSkinUploader {
    addresses: Addresses,
    uploader: Mutex<SkinUploader>,
}

impl FloodgateSkinUploader {
    pub fn start() -> Arc<Self> {
        Self::connect(Addresses {
            legacy: SKIN_CONVERT_LEGACY_WS_URI.to_string(),
            convert: SKIN_CONVERT_URI.to_string(),
            watch: SKIN_CONVERT_WATCH_URI.to_string(),
        })
    }

    fn connect(addresses: Addresses) -> Arc<Self> {
        let (legacy, uploads) = LegacySkinUploader::new();
        let uploader = Arc::new(Self {
            addresses,
            uploader: Mutex::new(SkinUploader::Legacy(legacy.clone())),
        });
        let switching = uploader.clone();
        tokio::spawn(async move {
            if let End::ConversionAvailable = legacy.run(&switching.addresses.legacy, uploads).await {
                switching.switch_to_converter();
            }
        });
        uploader
    }

    /// Never gets to the Global API
    #[cfg(test)]
    pub(crate) fn for_test() -> Arc<Self> {
        let nowhere = "ws://127.0.0.1:9/".to_owned();
        Self::connect(Addresses { legacy: nowhere.clone(), convert: nowhere.clone(), watch: nowhere })
    }

    #[cfg(test)]
    pub(crate) fn is_closed(&self) -> bool {
        matches!(*self.uploader.lock(), SkinUploader::Closed)
    }

    pub fn upload_skin(&self, session: &Arc<GeyserSession>) {
        let Some(data) = SkinUploadData::from(session) else { return };
        match &*self.uploader.lock() {
            SkinUploader::Legacy(legacy) => legacy.upload_skin(&data),
            SkinUploader::Conversion(conversion) => conversion.upload_skin(session, &data),
            SkinUploader::Closed => {}
        }
    }

    /// The id and code with which Floodgate can subscribe to the uploaded skins too, unless the
    /// API has turned that off.
    pub fn subscriber(&self) -> Option<(i64, String)> {
        match &*self.uploader.lock() {
            SkinUploader::Legacy(legacy) => legacy.subscriber(),
            SkinUploader::Conversion(_) | SkinUploader::Closed => None,
        }
    }

    fn switch_to_converter(&self) {
        let mut uploader = self.uploader.lock();
        if matches!(*uploader, SkinUploader::Closed) {
            return;
        }
        tracing::debug!("The skin conversion api is available, switching to it");
        let Addresses { convert, watch, .. } = self.addresses.clone();
        *uploader = SkinUploader::Conversion(SkinConversionUploader::new(convert, watch));
    }

    pub fn close(&self) {
        let uploader = std::mem::replace(&mut *self.uploader.lock(), SkinUploader::Closed);
        match uploader {
            SkinUploader::Legacy(legacy) => legacy.close(),
            SkinUploader::Conversion(conversion) => conversion.close(),
            SkinUploader::Closed => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;

    use super::testing::{next_skins, player, skin, MockApi};
    use super::*;

    #[test]
    fn the_api_is_where_geyser_expects_it() {
        assert_eq!(SKIN_CONVERT_LEGACY_WS_URI, "wss://api.geysermc.org/ws?skin_convert=v1");
        assert_eq!(SKIN_CONVERT_URI, "https://api.geysermc.org/skins/bedrock/v1/convert");
        assert_eq!(
            SKIN_CONVERT_WATCH_URI,
            "wss://api.geysermc.org/skins/bedrock/v1/convert/watch"
        );
    }

    #[tokio::test]
    async fn switches_to_the_conversion_api_once_it_is_there() {
        let (old, new) = (MockApi::start().await, MockApi::start().await);
        let uploader = FloodgateSkinUploader::connect(Addresses {
            legacy: old.url("ws"),
            convert: new.url("http"),
            watch: new.url("ws"),
        });
        let mut socket = old.websocket().await;
        assert_eq!(socket.user_agent, None);
        socket.send(json!({ "event_id": 0, "id": 7, "verify_code": "abc" })).await;
        while uploader.subscriber().is_none() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(uploader.subscriber(), Some((7, "abc".to_string())));

        uploader.upload_skin(&player(None, &["a", "b"]).await);
        let upload = json!({ "chain_data": ["a", "b"], "client_data": "skin" });
        assert_eq!(socket.receive().await, Some(upload));
        let session = player(Some("t"), &[]).await;
        uploader.upload_skin(&session);
        let upload = json!({ "token": "t", "client_data": "skin" });
        assert_eq!(socket.receive().await, Some(upload));

        socket.close(4003).await;
        while matches!(*uploader.uploader.lock(), SkinUploader::Legacy(_)) {
            tokio::task::yield_now().await;
        }
        assert_eq!(uploader.subscriber(), None);
        uploader.upload_skin(&player(None, &["a", "b"]).await);
        uploader.upload_skin(&session);
        let converted = json!({ "status": "converted", "skinId": 1, "skin": skin("java") });
        let (head, upload) = new.answer("200 OK", &converted).await;
        assert!(head.starts_with("post /path http/1.1\r\n"), "{head}");
        for header in ["content-type: application/json", "accept: application/json"] {
            assert!(head.lines().any(|line| line == header), "{head}");
        }
        assert_eq!(upload, json!({ "token": "t", "clientData": "skin" }));
        assert_eq!(next_skins(&session).await, ["java"]);

        session.forget_login_data();
        uploader.upload_skin(&session);
        assert!(!new.is_asked().await, "there is nothing left to upload");
        assert!(!old.is_asked().await, "the old one isn't needed anymore");
    }

    #[tokio::test]
    async fn nothing_is_uploaded_after_it_was_closed() {
        let api = MockApi::start().await;
        let uploader = FloodgateSkinUploader::connect(Addresses {
            legacy: api.url("ws"),
            convert: api.url("http"),
            watch: api.url("ws"),
        });
        let mut socket = api.websocket().await;
        uploader.close();
        assert_eq!(socket.receive().await, None);
        uploader.switch_to_converter();
        uploader.upload_skin(&player(Some("t"), &[]).await);
        assert!(!api.is_asked().await);
    }
}
