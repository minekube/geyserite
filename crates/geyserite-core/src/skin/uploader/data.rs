//! What the Global API needs to know to convert a skin
//!
//! Ported from: org/geysermc/geyser/skin/uploader/SkinUploadData.java

use serde_json::json;

use crate::session::GeyserSession;

/// Proves who the player is, and therefore that the skin is theirs
enum Identity {
    Token(String),
    /// From clients that don't have a token yet. Upstream has dropped those, we have not.
    Chain(Vec<String>),
}

pub(super) struct SkinUploadData {
    identity: Identity,
    client_data: String,
}

impl SkinUploadData {
    /// `None` once the login has been forgotten, see `GeyserSession::forget_login_data`.
    pub fn from(session: &GeyserSession) -> Option<Self> {
        let login = session.auth_chain_data()?;
        let identity = match login.token {
            Some(token) => Identity::Token(token),
            None if login.chain.is_empty() => return None,
            None => Identity::Chain(login.chain),
        };
        Some(Self { identity, client_data: session.client_data_jwt()? })
    }

    /// The request for the skin conversion api, which only knows tokens.
    pub fn to_convert_json(&self) -> Option<String> {
        let Identity::Token(token) = &self.identity else { return None };
        Some(json!({ "token": token, "clientData": self.client_data }).to_string())
    }

    /// The message for the websocket of the legacy uploader.
    pub fn to_legacy_json(&self) -> String {
        match &self.identity {
            Identity::Token(token) => json!({ "token": token, "client_data": self.client_data }),
            Identity::Chain(chain) => json!({ "chain_data": chain, "client_data": self.client_data }),
        }
        .to_string()
    }
}
