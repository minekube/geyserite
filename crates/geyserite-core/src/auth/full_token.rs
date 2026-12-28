//! Verification of v818+ FULL Bedrock TokenPayloads.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/util/EncryptionUtils.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-connection/src/main/java/org/cloudburstmc/protocol/bedrock/util/EncryptionUtils.java
//!
//! Cloudburst resolves the Minecraft auth environment through discovery, then
//! validates FULL tokens with that environment's OpenID issuer and JWKS. This
//! module deliberately keeps those network inputs bounded and injectable.

use async_trait::async_trait;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use jsonwebtoken::{
    jwk::{AlgorithmParameters, Jwk, JwkSet, KeyAlgorithm, PublicKeyUse},
    Algorithm,
};
use once_cell::sync::OnceCell;
use ring::signature::{RsaPublicKeyComponents, RSA_PKCS1_2048_8192_SHA256};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use thiserror::Error;
use tokio::sync::Mutex;
use tracing::debug;

use super::validity::Validity;

const DISCOVERY_URL: &str =
    "https://client.discovery.minecraft-services.net/api/v1.0/discovery/MinecraftPE/builds/1.0.0.0";
const REQUIRED_AUDIENCE: &str = "api://auth-minecraft-services/multiplayer";
const MAX_DOCUMENT_BYTES: usize = 256 * 1024;
const MAX_TOKEN_BYTES: usize = 32 * 1024;
const MAX_KID_BYTES: usize = 128;
/// How long keys are used before new ones are read
const CACHE_TTL: Duration = Duration::from_secs(300);
/// How long keys are still used while new ones are read, or while that fails. Cloudburst reads them again after this.
const MAX_KEY_AGE: Duration = Duration::from_secs(3600);
const UNKNOWN_KID_REFRESH_COOLDOWN: Duration = Duration::from_secs(30);

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum TokenValidationError {
    #[error("authentication metadata request failed")]
    Fetch,
    #[error("authentication metadata response was invalid")]
    Metadata,
    #[error("FULL token header was invalid")]
    Header,
    #[error("FULL token uses a disallowed signing algorithm")]
    Algorithm,
    #[error("FULL token did not select a known signing key")]
    UnknownKey,
    #[error("FULL token validation failed")]
    Invalid,
}

/// Bounded JSON fetch abstraction. Tests provide deterministic discovery/JWKS
/// documents without reaching Microsoft; production uses `HttpJsonFetcher`.
#[async_trait]
pub trait JsonFetcher: Send + Sync + 'static {
    async fn get_json(&self, url: &str) -> Result<Vec<u8>, TokenValidationError>;
}

/// Time source for deterministic validation and tests.
pub trait Clock: Send + Sync + 'static {
    fn unix_seconds(&self) -> Result<u64, TokenValidationError>;
}

#[derive(Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn unix_seconds(&self) -> Result<u64, TokenValidationError> {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .map_err(|_| TokenValidationError::Invalid)
    }
}

pub struct HttpJsonFetcher {
    client: reqwest::Client,
}

impl HttpJsonFetcher {
    pub fn new() -> Result<Self, TokenValidationError> {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(5))
            .https_only(true)
            // Metadata must never cross an unvalidated redirect hop. Microsoft
            // does not require redirects for these canonical endpoints.
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("geyserite/bedrock-full-token")
            .build()
            .map_err(|_| TokenValidationError::Fetch)?;
        Ok(Self { client })
    }
}

#[async_trait]
impl JsonFetcher for HttpJsonFetcher {
    async fn get_json(&self, url: &str) -> Result<Vec<u8>, TokenValidationError> {
        let parsed = reqwest::Url::parse(url).map_err(|_| TokenValidationError::Metadata)?;
        if !is_trusted_metadata_url(&parsed) {
            return Err(TokenValidationError::Metadata);
        }
        let mut response = self
            .client
            .get(parsed.clone())
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(|_| TokenValidationError::Fetch)?;
        if !is_same_trusted_url(&parsed, response.url())
            || !response.status().is_success()
            || response.content_length().is_some_and(|length| length as usize > MAX_DOCUMENT_BYTES)
        {
            return Err(TokenValidationError::Fetch);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| TokenValidationError::Fetch)? {
            if bytes.len().saturating_add(chunk.len()) > MAX_DOCUMENT_BYTES {
                return Err(TokenValidationError::Fetch);
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }
}

fn is_minecraft_services_host(host: Option<&str>) -> bool {
    matches!(host, Some("minecraft-services.net"))
        || host.is_some_and(|value| value.ends_with(".minecraft-services.net"))
}

fn is_trusted_metadata_url(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && is_minecraft_services_host(url.host_str())
}

fn is_same_trusted_url(requested: &reqwest::Url, response: &reqwest::Url) -> bool {
    is_trusted_metadata_url(response) && requested == response
}

#[derive(Clone)]
struct Metadata {
    issuer: String,
    jwks: JwkSet,
    loaded_at: u64,
    generation: u64,
}

#[derive(Default)]
struct CacheState {
    metadata: Option<Metadata>,
    generation: u64,
    last_unknown_kid_refresh: Option<u64>,
    /// How often reading the keys failed, and how it did last
    failures: (u64, Option<TokenValidationError>),
}

/// Who signs tokens, and where to get the keys
struct Service {
    issuer: String,
    jwks_url: reqwest::Url,
}

pub struct FullTokenValidator<F: JsonFetcher> {
    fetcher: F,
    /// Only looked up once, as in Cloudburst
    service: tokio::sync::OnceCell<Service>,
    clock: Arc<dyn Clock>,
    cache: Mutex<CacheState>,
    // Serializes only metadata I/O. Cached-key validation never acquires this
    // lock and therefore remains prompt while an unknown kid is refreshing.
    refresh: Arc<Mutex<()>>,
}

impl<F: JsonFetcher> FullTokenValidator<F> {
    pub fn new(fetcher: F) -> Self {
        Self::with_clock(fetcher, Arc::new(SystemClock))
    }

    pub fn with_clock(fetcher: F, clock: Arc<dyn Clock>) -> Self {
        Self {
            fetcher,
            service: tokio::sync::OnceCell::new(),
            clock,
            cache: Mutex::new(CacheState::default()),
            refresh: Arc::default(),
        }
    }

    pub async fn validate(self: &Arc<Self>, token: &str) -> Result<(), TokenValidationError> {
        if token.len() > MAX_TOKEN_BYTES {
            return Err(TokenValidationError::Header);
        }
        let signed = SignedToken::split(token).ok_or(TokenValidationError::Header)?;
        let header: Header = decode_json(signed.header).ok_or(TokenValidationError::Header)?;
        // Microsoft's current endpoint publishes RSA signing keys. Restricting
        // the JWT header first prevents `none`, HMAC, and alg-confusion paths.
        if header.alg != Algorithm::RS256 {
            return Err(TokenValidationError::Algorithm);
        }
        let kid = header
            .kid
            .filter(|value| !value.is_empty() && value.len() <= MAX_KID_BYTES)
            .ok_or(TokenValidationError::Header)?;
        let metadata = self.metadata().await?;
        let metadata = if metadata.jwks.keys.iter().all(|key| key.common.key_id.as_deref() != Some(&kid)) {
            // An unknown kid may be a normal Microsoft key rotation. Reload the
            // keys once, then fail closed if it remains absent.
            let refreshed = self.refresh_for_unknown_kid(metadata.generation).await?;
            if refreshed.jwks.keys.iter().all(|key| key.common.key_id.as_deref() != Some(&kid)) {
                return Err(TokenValidationError::UnknownKey);
            }
            refreshed
        } else {
            metadata
        };
        let jwk = metadata
            .jwks
            .keys
            .iter()
            .find(|key| key.common.key_id.as_deref() == Some(&kid))
            .ok_or(TokenValidationError::UnknownKey)?;
        // Read after every metadata wait and immediately before the signature
        // and claim checks, so an expired token cannot ride a slow refresh.
        verify(&signed, jwk, &metadata.issuer, self.clock.unix_seconds()?)
    }

    async fn metadata(self: &Arc<Self>) -> Result<Metadata, TokenValidationError> {
        let now = self.clock.unix_seconds()?;
        let failures = self.cache.lock().await.failures.0;
        if let Some(value) = self.cached_metadata(now).await {
            if now.saturating_sub(value.loaded_at) >= CACHE_TTL.as_secs() {
                self.refresh_in_background();
            }
            return Ok(value);
        }
        let _refresh = self.refresh.lock().await;
        let now = self.clock.unix_seconds()?;
        if let Some(value) = self.cached_metadata(now).await {
            return Ok(value);
        }
        // Everyone who waited for the same attempt fails with it, instead of trying again one after another
        let last_attempt = self.cache.lock().await.failures;
        if let (count, Some(error)) = last_attempt {
            if count != failures {
                return Err(error);
            }
        }
        self.load_and_store_metadata().await
    }

    /// Reads new keys, unless somebody does that already. Nobody has to wait for them.
    fn refresh_in_background(self: &Arc<Self>) {
        let Ok(refreshing) = self.refresh.clone().try_lock_owned() else { return };
        let validator = self.clone();
        tokio::spawn(async move {
            let _refreshing = refreshing;
            if let Err(error) = validator.load_and_store_metadata().await {
                debug!("Could not read the keys of Minecraft's authorization service again: {error}");
            }
        });
    }

    async fn refresh_for_unknown_kid(&self, observed_generation: u64) -> Result<Metadata, TokenValidationError> {
        let now = self.clock.unix_seconds()?;
        if let Some(metadata) = self.metadata_after_generation_or_cooldown(observed_generation, now).await {
            return Ok(metadata);
        }
        let _refresh = self.refresh.lock().await;
        let now = self.clock.unix_seconds()?;
        if let Some(metadata) = self.metadata_after_generation_or_cooldown(observed_generation, now).await {
            return Ok(metadata);
        }
        // Reserve the *global* negative-refresh budget before any I/O. A
        // failing endpoint must not let each arbitrary, attacker-selected kid
        // trigger another request.
        self.reserve_unknown_kid_refresh(now).await;
        self.load_and_store_metadata().await
    }

    async fn cached_metadata(&self, now: u64) -> Option<Metadata> {
        self.cache
            .lock()
            .await
            .metadata
            .as_ref()
            .filter(|value| now.saturating_sub(value.loaded_at) < MAX_KEY_AGE.as_secs())
            .cloned()
    }

    async fn metadata_after_generation_or_cooldown(&self, observed_generation: u64, now: u64) -> Option<Metadata> {
        let state = self.cache.lock().await;
        let metadata = state.metadata.as_ref()?.clone();
        if state.generation != observed_generation
            || state
                .last_unknown_kid_refresh
                .is_some_and(|last| now.saturating_sub(last) < UNKNOWN_KID_REFRESH_COOLDOWN.as_secs())
        {
            Some(metadata)
        } else {
            None
        }
    }

    async fn reserve_unknown_kid_refresh(&self, now: u64) {
        self.cache.lock().await.last_unknown_kid_refresh = Some(now);
    }

    async fn load_and_store_metadata(&self) -> Result<Metadata, TokenValidationError> {
        let loaded = self.load_metadata().await;
        let mut state = self.cache.lock().await;
        match loaded {
            Ok(mut metadata) => {
                state.generation = state.generation.wrapping_add(1);
                metadata.generation = state.generation;
                state.metadata = Some(metadata.clone());
                Ok(metadata)
            }
            Err(error) => {
                state.failures = (state.failures.0.wrapping_add(1), Some(error));
                Err(error)
            }
        }
    }

    async fn load_metadata(&self) -> Result<Metadata, TokenValidationError> {
        let service = self.service.get_or_try_init(|| self.find_service()).await?;
        let jwks = serde_json::from_slice(&self.fetcher.get_json(service.jwks_url.as_str()).await?)
            .map_err(|_| TokenValidationError::Metadata)?;
        Ok(Metadata { issuer: service.issuer.clone(), jwks, loaded_at: self.clock.unix_seconds()?, generation: 0 })
    }

    async fn find_service(&self) -> Result<Service, TokenValidationError> {
        let discovery: Discovery = serde_json::from_slice(&self.fetcher.get_json(DISCOVERY_URL).await?)
            .map_err(|_| TokenValidationError::Metadata)?;
        let service_uri = discovery.result.service_environments.auth.prod.service_uri;
        let service = reqwest::Url::parse(&service_uri).map_err(|_| TokenValidationError::Metadata)?;
        if !is_trusted_metadata_url(&service) {
            return Err(TokenValidationError::Metadata);
        }
        let openid_url = format!("{}/.well-known/openid-configuration", service_uri.trim_end_matches('/'));
        let openid: OpenId = serde_json::from_slice(&self.fetcher.get_json(&openid_url).await?)
            .map_err(|_| TokenValidationError::Metadata)?;
        let jwks_url = reqwest::Url::parse(&openid.jwks_uri).map_err(|_| TokenValidationError::Metadata)?;
        if !is_trusted_metadata_url(&jwks_url) || !is_trusted_issuer(&openid.issuer) {
            return Err(TokenValidationError::Metadata);
        }
        Ok(Service { issuer: openid.issuer, jwks_url })
    }
}

fn is_trusted_issuer(issuer: &str) -> bool {
    reqwest::Url::parse(issuer).is_ok_and(|url| is_trusted_metadata_url(&url))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Discovery {
    result: DiscoveryResult,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DiscoveryResult {
    service_environments: ServiceEnvironments,
}
#[derive(Deserialize)]
struct ServiceEnvironments {
    auth: AuthEnvironment,
}
#[derive(Deserialize)]
struct AuthEnvironment {
    prod: ProductionEnvironment,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProductionEnvironment {
    service_uri: String,
}
#[derive(Deserialize)]
struct OpenId {
    issuer: String,
    jwks_uri: String,
}

#[derive(Clone, Deserialize)]
struct Claims {
    sub: String,
    #[serde(flatten)]
    validity: Validity,
    aud: serde_json::Value,
    iss: String,
}

/// The parts of a compact JWS
struct SignedToken<'a> {
    /// What the signature is for: the header and the claims, as they were sent
    message: &'a str,
    header: &'a str,
    claims: &'a str,
    signature: &'a str,
}

impl<'a> SignedToken<'a> {
    fn split(token: &'a str) -> Option<Self> {
        let (message, signature) = token.rsplit_once('.')?;
        let (header, claims) = message.rsplit_once('.')?;
        Some(Self { message, header, claims, signature })
    }
}

/// What we need of the header. The one of jsonwebtoken 10 refuses other fields that are no text, which Java ignores.
#[derive(Deserialize)]
struct Header {
    alg: Algorithm,
    #[serde(default)]
    kid: Option<String>,
}

fn decode_json<T: DeserializeOwned>(part: &str) -> Option<T> {
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(part).ok()?).ok()
}

/// Checks an RS256 signature with ring. Of the libraries that jsonwebtoken 10 can use for that, one is written in C,
/// and the other brings a second implementation of RSA, with RUSTSEC-2023-0071.
fn verify(token: &SignedToken<'_>, jwk: &Jwk, issuer: &str, now: u64) -> Result<(), TokenValidationError> {
    let AlgorithmParameters::RSA(key) = &jwk.algorithm else { return Err(TokenValidationError::UnknownKey) };
    if !matches!(jwk.common.public_key_use, Some(PublicKeyUse::Signature))
        || jwk.common.key_algorithm.is_some_and(|algorithm| algorithm != KeyAlgorithm::RS256)
    {
        return Err(TokenValidationError::UnknownKey);
    }
    let number = |value: &str| URL_SAFE_NO_PAD.decode(value).map_err(|_| TokenValidationError::UnknownKey);
    let key = RsaPublicKeyComponents { n: number(&key.n)?, e: number(&key.e)? };
    let signature = URL_SAFE_NO_PAD.decode(token.signature).map_err(|_| TokenValidationError::Invalid)?;
    key.verify(&RSA_PKCS1_2048_8192_SHA256, token.message.as_bytes(), &signature)
        .map_err(|_| TokenValidationError::Invalid)?;
    let claims: Claims = decode_json(token.claims).ok_or(TokenValidationError::Invalid)?;
    if !claims_are_valid(&claims, issuer, now) {
        return Err(TokenValidationError::Invalid);
    }
    Ok(())
}

fn claims_are_valid(claims: &Claims, issuer: &str, now: u64) -> bool {
    !claims.sub.is_empty()
        && claims.iss == issuer
        && audience_contains(&claims.aud)
        // Unlike for the chain, Cloudburst allows for no clock that is off
        && claims.validity.holds(now, 0)
}

/// As in jose4j's `JwtClaims.getAudience`, a list with anything but texts is none, even if we are in it
fn audience_contains(audience: &serde_json::Value) -> bool {
    match audience {
        serde_json::Value::String(value) => value == REQUIRED_AUDIENCE,
        serde_json::Value::Array(values) => {
            values.iter().all(|value| value.is_string() || value.is_null())
                && values.iter().any(|value| value == REQUIRED_AUDIENCE)
        }
        _ => false,
    }
}

static DEFAULT_VALIDATOR: OnceCell<Arc<FullTokenValidator<HttpJsonFetcher>>> = OnceCell::new();

fn default_validator() -> Result<&'static Arc<FullTokenValidator<HttpJsonFetcher>>, TokenValidationError> {
    DEFAULT_VALIDATOR.get_or_try_init(|| Ok(Arc::new(FullTokenValidator::new(HttpJsonFetcher::new()?))))
}

pub async fn validate_full_token(token: &str) -> Result<(), TokenValidationError> {
    default_validator()?.validate(token).await
}

/// Fetches the signing keys now, so that the first token does not wait for them.
///
/// Ported from: org/cloudburstmc/netty/util/nethernet/IdentityUtils.java
pub(crate) async fn prefetch_full_token_keys() {
    let keys = async { default_validator()?.metadata().await };
    if let Err(error) = keys.await {
        debug!("Could not fetch the keys of Minecraft's authorization service ahead of time: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::super::validity::Date;
    use super::*;
    use base64::engine::general_purpose::STANDARD;
    use ring::rand::SystemRandom;
    use ring::signature::{RsaKeyPair, RSA_PKCS1_SHA256};
    use std::collections::{HashMap, VecDeque};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use tokio::sync::Notify;

    const SERVICE: &str = "https://authorization.franchise.minecraft-services.net";
    const ISSUER: &str = "https://authorization.franchise.minecraft-services.net/";
    const JWKS: &str = "https://authorization.franchise.minecraft-services.net/.well-known/keys";
    // A test-only, pinned RS256 vector. It has no player identity data.
    const TOKEN: &str = "eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCIsImtpZCI6InBpbm5lZC1rZXkifQ.eyJzdWIiOiJzdWJqZWN0IiwiaXNzIjoiaHR0cHM6Ly9hdXRob3JpemF0aW9uLmZyYW5jaGlzZS5taW5lY3JhZnQtc2VydmljZXMubmV0LyIsImF1ZCI6ImFwaTovL2F1dGgtbWluZWNyYWZ0LXNlcnZpY2VzL211bHRpcGxheWVyIiwibmJmIjoxMDAsImV4cCI6MjAwfQ.iDwdkntHWd4wPIVyvBzN7qk5dL8WBdObkr4yECNHYL5tn8XSQvkZogK-Hb12VA0v089ydei1Y9_ZZ9RR3zQEJ6wUh39n4TYwXAEyqd6wUwTBbUkRp-G2_VyiRvsFde0jjxdz9-JwGlwgnES9f1MXKCQtxsWxqWfXWFb42SagygXCaJ3tkX-PF-y-K9KfjIgRAYNwpeq4WSOL7MQpIEe-wxxpb_jVEP5sVL0_-60kmp9IclLC-lmya9lIppEXoqIXjTOIkHN3itQjG8YuPWDYOyDcXrWClNzCj_ZAEiIf0W3YWbto7PwrHuGF3RW6RuziMnbJJnC3HTyO0dbUFgIRdQ";
    const MODULUS: &str = "wKfZvinXIUXR8HxpK7PK4AEMZeMJdX30oSfHJeqIBNxxcbrG2_W8-CHlBCGgJz-rYWW9uj40Za8TG61xEXYgQ19pacWeqZaJYElQsTZZKzSUyG6ApTEMHWMstCKODiHfrRVSFRCoxcsiEixZRe3Avefi16t-e4A3_7RY5iSK5LXGwm1tfDFI3B4u2vlKeAfuKG6dQHE8WHhvrVGiXB7jPu5m5RbB4_n3ZXONgyyninhLCa3beIIRnEtuYOi1tZjbMN_0VS4-u5QrV5RlckG0ndrWP3sUcLQnncIGW2RfI1eYgRFUIRxxUfbCoHQKuw3hiF8VMN6FeQsdzYuwW4Sxew";
    const NBF_MODULUS: &str = "sQ6v6MeEaDlJYn--zy9LCSxRY6l-1objLtG5V7a0Ciiz9lNEUOZMCZr3WsFIpLZ3QpjBB7OYNIkCWkS6_heF4Zg7pwv_BWU3fJ5K6I3nGCLCpHcPEr8CDGoBEGf4SS1_sCnyc8h7hYRvAxOSnpa5pzzqqJUhSSTLFv3jBXaHmjqYGkykbLdSybKEuEEY9NS2A_95UxG5qwYgj51kh2aSFd_QyvwsFIRRJ0BQ-K-NWlhnYOj350iFG00rs5E5cm1Y1Xegk4kMbnMLR8t1-y79_UUO26PoTE7pPXeaZ_PIo8GT5V11lcDDWFdoWH-I0IrUZen0aM5YG8ryY86kahvwKw";
    const NBF_ABSENT_TOKEN: &str = "eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCIsImtpZCI6Im5iZi1rZXkifQ.eyJzdWIiOiJzdWJqZWN0IiwiaXNzIjoiaHR0cHM6Ly9hdXRob3JpemF0aW9uLmZyYW5jaGlzZS5taW5lY3JhZnQtc2VydmljZXMubmV0LyIsImF1ZCI6ImFwaTovL2F1dGgtbWluZWNyYWZ0LXNlcnZpY2VzL211bHRpcGxheWVyIiwiZXhwIjoyMDB9.a-YXlEc4tdluYMz8JlHovce0B64ZQEvhO74nVcIhxLz06w1423GNRkBQZk40va7olYYXYmv1LDknYL0SVFU4981WrzWbbKL8uDYnSQ9NBph02BkcQUQq3BB73EQ-okOVlZFHyL8e3JCC1jE9-Ocw2HBlqnWD6Ck8NkbTuBjmwpzZaajDvpgL7TN8uOWbQCg8Wyk13hgukZZwCroeelDdeSOkxwKzLPpuQyAzcTbY3OXmMHWmgqYTE9C-i0Js5Vng4cw2MGwXaJh3Hu973SBSk74SBmkNn7lsosojeIoiGr7GilLEor5jIk5qwVavcCWywk7t2mvJy8-EVAavvwJDYw";
    const NBF_BOUNDARY_TOKEN: &str = "eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCIsImtpZCI6Im5iZi1rZXkifQ.eyJzdWIiOiJzdWJqZWN0IiwiaXNzIjoiaHR0cHM6Ly9hdXRob3JpemF0aW9uLmZyYW5jaGlzZS5taW5lY3JhZnQtc2VydmljZXMubmV0LyIsImF1ZCI6ImFwaTovL2F1dGgtbWluZWNyYWZ0LXNlcnZpY2VzL211bHRpcGxheWVyIiwibmJmIjoxNTAsImV4cCI6MjAwfQ.oqRZKpuxXVyGazN0O1yPdlEuMIjioywH0-F2wHRG5mBFpS2Z3_aCm53OyAeUeFh6JLeggjCiaGRGDYrDCV40XCSKCR__fodclpDncY75CVm04U4oMNliMfXY4LpXxdqDgPEDhRS6TUD8SRJeJxKOqjo0OhPCA0v1de5sdBLJfhGA8C8ULDy0Oc_Jpb5v3QOnE39H9OV6WNELdeyeFctnevurkb68EDDDE37oCzMmHk4AJ7aOFxDy-dUaaV7_QsgQ1IXChtxNrD9pwohjaG1fG8PL213x6Y3-a5bB2f7CEqcjqQjU9AaEcF8TMjrOofbWmpqpSXkl9Q1NlR6R3db8MQ";
    const NBF_FUTURE_TOKEN: &str = "eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCIsImtpZCI6Im5iZi1rZXkifQ.eyJzdWIiOiJzdWJqZWN0IiwiaXNzIjoiaHR0cHM6Ly9hdXRob3JpemF0aW9uLmZyYW5jaGlzZS5taW5lY3JhZnQtc2VydmljZXMubmV0LyIsImF1ZCI6ImFwaTovL2F1dGgtbWluZWNyYWZ0LXNlcnZpY2VzL211bHRpcGxheWVyIiwibmJmIjoxNTEsImV4cCI6MjAwfQ.lbbZFlGhywB1zN_ORNqD3hdanr4DXGfnX44z3RoOGAC8WmKRscVPG_5OBNyQ4vX8hShw_XvV5KuXpm_ixid75H8ySkBVUVwXyyLryFjDksd0SFBlpDP5Pk7bqDo4b_W3lDba-dzBT4A6ANAGVYMmpNcskDnfws8EM9KWQu7xzH9GoMYF7o_IKv2WpRjwAdyD0o7pPzRv4FmX_somKPyaQwAtroY50kbiHVKorDwfbWp1IRQXid4mqYWfzDaU2qjaL833CndJxtS6c3xXofIpBhTDJOcpzYuCtOkGQa3FI-emFm08WpUt0LVZGeRj6E_c1w35tEg1Z8IHFPmMgUmhew";

    /// Signs the tokens that no pinned vector covers. Made for these tests, nothing else knows it.
    const TEST_KEY: &str = "MIIEowIBAAKCAQEAul0ljS7kHYAYsua5XZqYfeTdABPUdwL2M9fv2eMV6Wov13M96nVPmwXa4E0vIYq/J+QtyuQzWLwlbPqzAavs4atI7T/GxVVZQb93Piqs+a26PpxLnO5qH68ieOVeF17raJunLNS1PlVUosYOLPZQd9j+rEzq+wR+8cmbs0/w+IhriXeBWmVP/5GNGJXlhM6X5SISIAxagVC0oaz/szE91076HcBKIy4K5mtBC5jF/bzGJP3nzQXVsl6bUH/LzdwuLW4fdt2TUhPsOeQ8UkoLhNv1ameky7z/0FAWVGVez2IqC54PM1fm7cJF6muppWoyyCGlguBV3L5w0YCCo69wLwIDAQABAoIBAAzKyQGUZucZfFiHWtDwhCgcFglj0xEqPGEZoOaZXk8r0UXeLLFTxReUgs4jrikEv5NK59PF7zpXi9Absz7ZoMRqv/I9DvVLovlO3a4AOuhWgvK6QrxuZw1utZSL1fYPt2PyTzrWDOzO6aTUqHNwotxfIjgMfZKmX9pT5uKbiaRdhqKzUG80N4aGbVJUhqafiQUoiPoisMdwZTawa0VhVThoTeeg+d+3AcZMrdBAxL4GOXQ2d5ZEcyiVMi/W3HEIuOHBye5esag9YvgE1fhuaDxXllZ5J+z15669YWT+939ga8sjEh86NZZ2B5JlRFWM40wCz7zOhccqKgjbFKRfmpkCgYEA9rhJZwC3/gW3p7HasvHmXvnS/d25odJ4QP+rBuX63825w6UDrd60q0R5CTqc05nPN/lvm4jh0Js2mtHLmkhIOQ9tc8pBYSNkFk66UqN6gaohz3phlux/70EtT1zSrrzLDczrHry9z7rX4o6c6SEp5Fvj3q9bL4PdLel3BulSa5cCgYEAwV+uI0/v6vWAGq5NMhwvzeSXM790N3AYPJkfXfd9LvYBUeevduzQeL1vb/W2qWr1PTjnvXFLhKXGj3IKBeEiJYS9c6OyasCnLHsYRaF5B2+UaHWdfeN1mDDWADkyFkm9Fi5RNro/GwCEWbeNYVk+ouE82hx9WT2YjNtlngSAEykCgYEA8EN7SBHNHFXZCjgLsKQeInPL42ofstVSQoo4tZkVfQnNVBfIw3PUIc2myTQJMY/h2rLQ23ir4AinXpHcYzztCJRblJ1smfprJ8Y3cO6/CLL0Bic6Dk32MLsaMuVETuKQI7phZieL+VYNkxYq/GVNdJOAD4ZZmKYjqOho/5QMrbUCgYB0pvKWzM8vj1/zOHjLJOPVsfNgvTsvgkisrbaVagozfSX4sepQtLViUOzbvn+tnh9JCn4J80GaSKMKv8G6IEEIHxZmnzavXX67v5o5zxoC2VXO2jzix4eWAsfmJJrJhTwzGEfX2uzcrigpMyhvtHWrrnKWJR+c6SKQvn2DoLVeWQKBgGvzu3nFNEopSprEvQ4XcMfkbugytaOyjh4cHq3kxF2Yq9Xic9DE3MKU+pFq0ezLN5fWaCrhzDQqX79MYROKQAF4VQRG0Mtay8U260BfGt+9/ukYvRI0FqfIdQSV6mfeKBjvVLi73SVFdT6jn5ZnXwuoolx7QHwX5XHpYPe5cCRe";

    struct FixedClock;
    impl Clock for FixedClock {
        fn unix_seconds(&self) -> Result<u64, TokenValidationError> {
            Ok(150)
        }
    }

    type Responses = HashMap<String, VecDeque<Result<Vec<u8>, TokenValidationError>>>;
    struct MockFetcher {
        responses: Mutex<Responses>,
        calls: Mutex<usize>,
    }
    #[async_trait]
    impl JsonFetcher for MockFetcher {
        async fn get_json(&self, url: &str) -> Result<Vec<u8>, TokenValidationError> {
            *self.calls.lock().await += 1;
            self.responses
                .lock()
                .await
                .get_mut(url)
                .and_then(VecDeque::pop_front)
                .unwrap_or(Err(TokenValidationError::Fetch))
        }
    }

    struct BlockingFetcher {
        inner: MockFetcher,
        block_next: AtomicBool,
        entered: Notify,
        release: Notify,
    }
    #[async_trait]
    impl JsonFetcher for BlockingFetcher {
        async fn get_json(&self, url: &str) -> Result<Vec<u8>, TokenValidationError> {
            if self.block_next.swap(false, Ordering::SeqCst) {
                self.entered.notify_one();
                self.release.notified().await;
            }
            self.inner.get_json(url).await
        }
    }

    struct AtomicClock(AtomicU64);
    impl AtomicClock {
        fn new(now: u64) -> Self {
            Self(AtomicU64::new(now))
        }
        fn set(&self, now: u64) {
            self.0.store(now, Ordering::SeqCst);
        }
    }
    impl Clock for AtomicClock {
        fn unix_seconds(&self) -> Result<u64, TokenValidationError> {
            Ok(self.0.load(Ordering::SeqCst))
        }
    }

    fn documents(kids: &[&str]) -> HashMap<String, VecDeque<Result<Vec<u8>, TokenValidationError>>> {
        let discovery =
            format!(r#"{{"result":{{"serviceEnvironments":{{"auth":{{"prod":{{"serviceUri":"{SERVICE}"}}}}}}}}}}"#);
        let openid = format!(r#"{{"issuer":"{ISSUER}","jwks_uri":"{JWKS}"}}"#);
        let keys = kids
            .iter()
            .map(|kid| {
                let modulus = if *kid == "nbf-key" { NBF_MODULUS } else { MODULUS };
                format!(r#"{{"kty":"RSA","use":"sig","kid":"{kid}","n":"{modulus}","e":"AQAB"}}"#)
            })
            .collect::<Vec<_>>()
            .join(",");
        HashMap::from([
            (DISCOVERY_URL.to_owned(), VecDeque::from([Ok(discovery.into_bytes())])),
            (format!("{SERVICE}/.well-known/openid-configuration"), VecDeque::from([Ok(openid.into_bytes())])),
            (JWKS.to_owned(), VecDeque::from([Ok(format!(r#"{{"keys":[{keys}]}}"#).into_bytes())])),
        ])
    }

    fn validator(fetcher: MockFetcher) -> Arc<FullTokenValidator<MockFetcher>> {
        Arc::new(FullTokenValidator::with_clock(fetcher, Arc::new(FixedClock)))
    }

    /// Answers with these keys, one after the other
    fn answers(times: &[Result<&str, TokenValidationError>]) -> MockFetcher {
        let mut all = documents(&[]);
        let keys =
            |time: &Result<&str, _>| time.and_then(|kid| documents(&[kid]).remove(JWKS).unwrap().remove(0).unwrap());
        all.insert(JWKS.to_owned(), times.iter().map(keys).collect());
        MockFetcher { responses: Mutex::new(all), calls: Mutex::new(0) }
    }

    #[tokio::test]
    async fn nobody_waits_for_new_keys_while_the_known_ones_are_good() {
        let clock = Arc::new(AtomicClock::new(150));
        let fetcher = BlockingFetcher {
            inner: answers(&[Ok("pinned-key"), Err(TokenValidationError::Fetch), Ok("new-key")]),
            block_next: AtomicBool::new(false),
            entered: Notify::new(),
            release: Notify::new(),
        };
        let validator = Arc::new(FullTokenValidator::with_clock(fetcher, clock.clone()));
        assert_eq!(validator.metadata().await.unwrap().generation, 1);

        clock.set(150 + CACHE_TTL.as_secs());
        validator.fetcher.block_next.store(true, Ordering::SeqCst);
        // Both get the old keys, and only one of them reads new ones
        for _ in 0..2 {
            let known = tokio::time::timeout(Duration::from_secs(5), validator.metadata()).await;
            assert_eq!(known.expect("it waits for new keys").unwrap().generation, 1);
        }
        validator.fetcher.entered.notified().await;
        validator.fetcher.release.notify_one();
        drop(validator.refresh.lock().await);
        assert_eq!(*validator.fetcher.inner.calls.lock().await, 4, "only the keys are read again");

        // That is no reason to refuse anyone, and the next one tries again
        assert_eq!(validator.metadata().await.unwrap().generation, 1);
        while validator.cache.lock().await.generation == 1 {
            tokio::task::yield_now().await;
        }
        assert_eq!(validator.metadata().await.unwrap().generation, 2);
        assert_eq!(*validator.fetcher.inner.calls.lock().await, 5);
    }

    #[tokio::test]
    async fn keys_that_are_too_old_are_not_used() {
        let clock = Arc::new(AtomicClock::new(150));
        let fetcher = answers(&[Ok("pinned-key"), Err(TokenValidationError::Fetch)]);
        let validator = Arc::new(FullTokenValidator::with_clock(fetcher, clock.clone()));
        validator.metadata().await.unwrap();
        clock.set(150 + MAX_KEY_AGE.as_secs());
        assert_eq!(validator.metadata().await.err(), Some(TokenValidationError::Fetch));
    }

    #[tokio::test]
    async fn who_waits_together_fails_together() {
        let fetcher = BlockingFetcher {
            inner: answers(&[Err(TokenValidationError::Fetch), Ok("pinned-key")]),
            block_next: AtomicBool::new(true),
            entered: Notify::new(),
            release: Notify::new(),
        };
        let validator = Arc::new(FullTokenValidator::with_clock(fetcher, Arc::new(FixedClock)));
        let release = async {
            validator.fetcher.entered.notified().await;
            validator.fetcher.release.notify_one();
        };
        let (first, second, ()) = tokio::join!(validator.metadata(), validator.metadata(), release);
        assert_eq!([first.err(), second.err()], [Some(TokenValidationError::Fetch); 2]);
        assert_eq!(*validator.fetcher.inner.calls.lock().await, 3);
        assert!(validator.metadata().await.is_ok());
    }

    #[tokio::test]
    async fn accepts_pinned_rs256_vector() {
        let fetcher = MockFetcher { responses: Mutex::new(documents(&["pinned-key"])), calls: Mutex::new(0) };
        assert_eq!(validator(fetcher).validate(TOKEN).await, Ok(()));
    }

    #[tokio::test]
    async fn signed_nbf_absent_boundary_and_future_vectors() {
        for token in [NBF_ABSENT_TOKEN, NBF_BOUNDARY_TOKEN] {
            let fetcher = MockFetcher { responses: Mutex::new(documents(&["nbf-key"])), calls: Mutex::new(0) };
            assert_eq!(validator(fetcher).validate(token).await, Ok(()));
        }
        let fetcher = MockFetcher { responses: Mutex::new(documents(&["nbf-key"])), calls: Mutex::new(0) };
        assert_eq!(validator(fetcher).validate(NBF_FUTURE_TOKEN).await, Err(TokenValidationError::Invalid));
    }

    /// Whether a token with exactly this content is accepted once `TEST_KEY` has signed it
    async fn validate_signed(header: &str, claims: &str) -> Result<(), TokenValidationError> {
        let key = RsaKeyPair::from_der(&STANDARD.decode(TEST_KEY).unwrap()).unwrap();
        let public = RsaPublicKeyComponents::<Vec<u8>>::from(key.public());
        let message = format!("{}.{}", URL_SAFE_NO_PAD.encode(header), URL_SAFE_NO_PAD.encode(claims));
        let mut signature = vec![0; key.public().modulus_len()];
        key.sign(&RSA_PKCS1_SHA256, &SystemRandom::new(), message.as_bytes(), &mut signature).unwrap();
        let mut documents = documents(&[]);
        let keys = serde_json::json!({ "keys": [{
            "kty": "RSA", "use": "sig", "alg": "RS256", "kid": "test-key",
            "n": URL_SAFE_NO_PAD.encode(public.n), "e": URL_SAFE_NO_PAD.encode(public.e),
        }] });
        documents.insert(JWKS.to_owned(), VecDeque::from([Ok(keys.to_string().into_bytes())]));
        validator(MockFetcher { responses: Mutex::new(documents), calls: Mutex::new(0) })
            .validate(&format!("{message}.{}", URL_SAFE_NO_PAD.encode(signature)))
            .await
    }

    /// The content of a token that is accepted, with another value for one claim
    fn claims_with(name: &str, value: serde_json::Value) -> String {
        let mut claims =
            serde_json::json!({ "sub": "subject", "iss": ISSUER, "aud": REQUIRED_AUDIENCE, "nbf": 100, "exp": 200 });
        claims[name] = value;
        claims.to_string()
    }

    const TEST_HEADER: &str = r#"{"alg":"RS256","typ":"JWT","kid":"test-key"}"#;

    /// CVE-2026-25537 of jsonwebtoken: a claim of the wrong type counted as missing there, and wasn't checked
    #[tokio::test]
    async fn signed_claims_of_the_wrong_type_are_refused() {
        use serde_json::json;
        for (name, value) in [
            ("exp", json!("200")),
            ("exp", json!(null)),
            ("exp", json!([200])),
            ("exp", json!(true)),
            ("nbf", json!("100")),
            ("nbf", json!("99999999999")),
            ("nbf", json!([100])),
            ("nbf", json!({})),
            ("nbf", json!(false)),
            ("iat", json!("100")),
            ("iss", json!(5)),
            ("iss", json!(null)),
            ("iss", json!([ISSUER])),
            ("iss", json!({ "iss": ISSUER })),
            ("aud", json!(5)),
            ("aud", json!(null)),
            ("aud", json!({ "aud": REQUIRED_AUDIENCE })),
            ("aud", json!([[REQUIRED_AUDIENCE]])),
            ("aud", json!([REQUIRED_AUDIENCE, 5])),
            ("sub", json!(5)),
            ("sub", json!(null)),
        ] {
            let claims = claims_with(name, value);
            assert_eq!(validate_signed(TEST_HEADER, &claims).await, Err(TokenValidationError::Invalid), "{claims}");
        }
        // What Java's parser refuses as well
        let twice = claims_with("nbf", json!(100)).replacen('{', r#"{"nbf":99999999999,"#, 1);
        assert_eq!(validate_signed(TEST_HEADER, &twice).await, Err(TokenValidationError::Invalid));
    }

    #[tokio::test]
    async fn signed_claims_that_java_accepts() {
        use serde_json::json;
        for (name, value) in [
            ("exp", json!(200.5)),
            ("nbf", json!(null)),
            ("nbf", json!(-1)),
            ("iat", json!(100)),
            ("aud", json!(["another", REQUIRED_AUDIENCE])),
            ("aud", json!([null, REQUIRED_AUDIENCE])),
            ("another", json!({ "of": ["any", "type"] })),
        ] {
            let claims = claims_with(name, value);
            assert_eq!(validate_signed(TEST_HEADER, &claims).await, Ok(()), "{claims}");
        }
    }

    #[tokio::test]
    async fn unknown_header_fields_may_have_any_type() {
        let header = r#"{"alg":"RS256","kid":"test-key","number":1,"list":[true],"nothing":null}"#;
        assert_eq!(validate_signed(header, &claims_with("nbf", serde_json::json!(100))).await, Ok(()));
    }

    #[tokio::test]
    async fn changed_or_broken_tokens_are_refused() {
        let (message, signature) = TOKEN.rsplit_once('.').unwrap();
        let (header, _) = message.split_once('.').unwrap();
        let other_claims = NBF_ABSENT_TOKEN.split('.').nth(1).unwrap();
        for token in [
            format!("{header}.{other_claims}.{signature}"),
            format!("{message}.{}", NBF_ABSENT_TOKEN.rsplit_once('.').unwrap().1),
            format!("{message}."),
            format!("{message}.%"),
            format!("{message}.{}", &signature[..signature.len() - 4]),
        ] {
            let fetcher = MockFetcher { responses: Mutex::new(documents(&["pinned-key"])), calls: Mutex::new(0) };
            assert_eq!(validator(fetcher).validate(&token).await, Err(TokenValidationError::Invalid), "{token}");
        }
        for token in ["", ".", "..", header, message, &format!("{TOKEN}.{signature}"), &format!(".{TOKEN}")] {
            let fetcher = MockFetcher { responses: Mutex::new(documents(&["pinned-key"])), calls: Mutex::new(0) };
            assert_eq!(validator(fetcher).validate(token).await, Err(TokenValidationError::Header), "{token}");
        }
    }

    fn unknown_kid_token(kid: &str) -> String {
        let header = URL_SAFE_NO_PAD.encode(format!(r#"{{"alg":"RS256","typ":"JWT","kid":"{kid}"}}"#));
        format!("{header}.{}", TOKEN.split_once('.').unwrap().1)
    }

    #[tokio::test]
    async fn concurrent_random_unknown_kids_share_one_global_rotation_refresh() {
        let mut docs = documents(&["pinned-key"]);
        for (url, mut responses) in documents(&["pinned-key"]) {
            docs.get_mut(&url).unwrap().append(&mut responses);
        }
        let validator = Arc::new(validator(MockFetcher { responses: Mutex::new(docs), calls: Mutex::new(0) }));
        assert_eq!(validator.validate(TOKEN).await, Ok(()));
        let tasks = (0..16).map(|index| {
            let validator = Arc::clone(&validator);
            tokio::spawn(async move { validator.validate(&unknown_kid_token(&format!("random-{index}"))).await })
        });
        for task in tasks {
            assert_eq!(task.await.unwrap(), Err(TokenValidationError::UnknownKey));
        }
        // A later, different random kid remains within the same global
        // cooldown; this is deliberately not a per-kid negative cache.
        assert_eq!(validator.validate(&unknown_kid_token("later-random")).await, Err(TokenValidationError::UnknownKey));
        // Three initial documents plus the keys exactly once more.
        assert_eq!(*validator.fetcher.calls.lock().await, 4);
    }

    #[tokio::test]
    async fn failed_unknown_kid_refresh_is_still_globally_rate_limited() {
        let mut docs = documents(&["old-key"]);
        docs.get_mut(JWKS).unwrap().push_back(Err(TokenValidationError::Fetch));
        let validator = validator(MockFetcher { responses: Mutex::new(docs), calls: Mutex::new(0) });
        assert_eq!(validator.validate(TOKEN).await, Err(TokenValidationError::Fetch));
        assert_eq!(
            validator.validate(&unknown_kid_token("different-random")).await,
            Err(TokenValidationError::UnknownKey)
        );
        // Initial discovery/JWKS plus the single failed request for new keys;
        // the second attacker-controlled kid cannot fan out another request.
        assert_eq!(*validator.fetcher.calls.lock().await, 4);
    }

    #[tokio::test]
    async fn cached_known_key_verifies_while_unknown_kid_refresh_is_in_flight() {
        let mut docs = documents(&["pinned-key"]);
        for (url, mut responses) in documents(&["pinned-key"]) {
            docs.get_mut(&url).unwrap().append(&mut responses);
        }
        let fetcher = BlockingFetcher {
            inner: MockFetcher { responses: Mutex::new(docs), calls: Mutex::new(0) },
            block_next: AtomicBool::new(false),
            entered: Notify::new(),
            release: Notify::new(),
        };
        let validator = Arc::new(FullTokenValidator::with_clock(fetcher, Arc::new(FixedClock)));
        assert_eq!(validator.validate(TOKEN).await, Ok(()));
        validator.fetcher.block_next.store(true, Ordering::SeqCst);
        let refresh_entered = validator.fetcher.entered.notified();
        let unknown_validator = Arc::clone(&validator);
        let unknown = tokio::spawn(async move { unknown_validator.validate(&unknown_kid_token("random")).await });
        refresh_entered.await;
        assert_eq!(tokio::time::timeout(Duration::from_millis(50), validator.validate(TOKEN)).await, Ok(Ok(())));
        validator.fetcher.release.notify_one();
        assert_eq!(unknown.await.unwrap(), Err(TokenValidationError::UnknownKey));
    }

    #[tokio::test]
    async fn clock_is_read_after_blocking_refresh_before_claim_validation() {
        let mut docs = documents(&["old-key"]);
        for (url, mut responses) in documents(&["pinned-key"]) {
            docs.get_mut(&url).unwrap().append(&mut responses);
        }
        let clock = Arc::new(AtomicClock::new(150));
        let fetcher = BlockingFetcher {
            inner: MockFetcher { responses: Mutex::new(docs), calls: Mutex::new(0) },
            block_next: AtomicBool::new(false),
            entered: Notify::new(),
            release: Notify::new(),
        };
        let validator = Arc::new(FullTokenValidator::with_clock(fetcher, clock.clone()));
        // Prime a cache that does not contain the token's kid, then block the
        // resulting rotation refresh rather than the ordinary initial load.
        assert_eq!(validator.metadata().await.unwrap().generation, 1);
        validator.fetcher.block_next.store(true, Ordering::SeqCst);
        let entered = validator.fetcher.entered.notified();
        let task_validator = Arc::clone(&validator);
        let task = tokio::spawn(async move { task_validator.validate(TOKEN).await });
        entered.await;
        clock.set(200);
        validator.fetcher.release.notify_one();
        assert_eq!(task.await.unwrap(), Err(TokenValidationError::Invalid));
    }

    #[test]
    fn redirect_targets_downgrades_and_loops_are_rejected_without_following() {
        let trusted =
            reqwest::Url::parse("https://authorization.franchise.minecraft-services.net/.well-known/keys").unwrap();
        let untrusted = reqwest::Url::parse("https://attacker.example/.well-known/keys").unwrap();
        let downgrade =
            reqwest::Url::parse("http://authorization.franchise.minecraft-services.net/.well-known/keys").unwrap();
        let redirect_loop =
            reqwest::Url::parse("https://authorization.franchise.minecraft-services.net/redirect").unwrap();
        assert!(is_same_trusted_url(&trusted, &trusted));
        assert!(!is_same_trusted_url(&trusted, &untrusted));
        assert!(!is_same_trusted_url(&trusted, &downgrade));
        // Redirect policy is `none`, so a trusted-host loop is rejected on its
        // first changed response URL rather than consuming a redirect limit.
        assert!(!is_same_trusted_url(&trusted, &redirect_loop));
        assert!(!is_trusted_metadata_url(
            &reqwest::Url::parse("https://authorization.franchise.minecraft-services.net:444/keys").unwrap()
        ));
    }

    #[tokio::test]
    async fn unknown_kid_refreshes_metadata_for_key_rotation() {
        let mut docs = documents(&["old-key"]);
        for (url, mut responses) in documents(&["pinned-key"]) {
            docs.get_mut(&url).unwrap().append(&mut responses);
        }
        let fetcher = MockFetcher { responses: Mutex::new(docs), calls: Mutex::new(0) };
        let validator = validator(fetcher);
        assert_eq!(validator.validate(TOKEN).await, Ok(()));
        assert_eq!(*validator.fetcher.calls.lock().await, 4);
    }

    #[tokio::test]
    async fn rejects_unknown_kid_after_one_reload() {
        let mut docs = documents(&["old-key"]);
        for (url, mut responses) in documents(&["still-old"]) {
            docs.get_mut(&url).unwrap().append(&mut responses);
        }
        let fetcher = MockFetcher { responses: Mutex::new(docs), calls: Mutex::new(0) };
        assert_eq!(validator(fetcher).validate(TOKEN).await, Err(TokenValidationError::UnknownKey));
    }

    #[tokio::test]
    async fn rejects_algorithm_confusion_before_fetching_metadata() {
        let confused = TOKEN.replacen("eyJhbGciOiJSUzI1Ni", "eyJhbGciOiJIUzI1Ni", 1);
        let fetcher = MockFetcher { responses: Mutex::new(documents(&["pinned-key"])), calls: Mutex::new(0) };
        let validator = validator(fetcher);
        assert_eq!(validator.validate(&confused).await, Err(TokenValidationError::Algorithm));
        assert_eq!(*validator.fetcher.calls.lock().await, 0);
    }

    #[test]
    fn claims_require_subject_issuer_audience_expiry_and_not_before() {
        let valid = Claims {
            sub: "subject".into(),
            iss: ISSUER.into(),
            aud: serde_json::json!(REQUIRED_AUDIENCE),
            validity: Validity { exp: Date(200), nbf: Some(Date(100)), iat: None },
        };
        assert!(claims_are_valid(&valid, ISSUER, 150));
        for invalid in [
            Claims { sub: String::new(), ..valid.clone() },
            Claims { iss: "wrong".into(), ..valid.clone() },
            Claims { aud: serde_json::json!("wrong"), ..valid.clone() },
            Claims { validity: Validity { exp: Date(150), ..valid.validity }, ..valid.clone() },
            Claims { validity: Validity { nbf: Some(Date(151)), ..valid.validity }, ..valid },
        ] {
            assert!(!claims_are_valid(&invalid, ISSUER, 150));
        }
    }

    #[tokio::test]
    async fn fails_closed_on_network_error() {
        let fetcher = MockFetcher {
            responses: Mutex::new(HashMap::from([(
                DISCOVERY_URL.to_owned(),
                VecDeque::from([Err(TokenValidationError::Fetch)]),
            )])),
            calls: Mutex::new(0),
        };
        assert_eq!(validator(fetcher).validate(TOKEN).await, Err(TokenValidationError::Fetch));
    }
}
