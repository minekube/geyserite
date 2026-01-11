//! Authentication data
//!
//! Ported from: org/geysermc/geyser/session/auth/AuthData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/auth/AuthData.java

use uuid::Uuid;

/// A struct holding some basic information of the connected user
///
/// Ported from: org/geysermc/geyser/session/auth/AuthData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/auth/AuthData.java
#[derive(Debug, Clone)]
pub struct AuthData {
    /// The gamertag of the user
    pub name: String,
    /// Also known as identity
    pub uuid: Uuid,
    /// The xuid of the user
    pub xuid: String,
    /// The unix time (in seconds) that the JWT was issued
    pub issued_at: i64,
}

impl AuthData {
    pub fn new(name: String, uuid: Uuid, xuid: String, issued_at: i64) -> Self {
        Self {
            name,
            uuid,
            xuid,
            issued_at,
        }
    }
}
