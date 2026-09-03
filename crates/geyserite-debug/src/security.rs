//! Fail-closed validation for persisted packet trace metadata.

use regex::Regex;
use std::sync::OnceLock;

/// Secret or personal-identifier shape detected in a would-be artifact.
///
/// Findings intentionally expose only a category. Matched text must never be
/// copied into errors or logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretKind {
    Jwt,
    CredentialLabel,
    BearerToken,
    PrivateKey,
    Email,
    Uuid,
    LongNumericIdentifier,
    Url,
    OpaqueToken,
}

impl SecretKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Jwt => "jwt",
            Self::CredentialLabel => "credential-label",
            Self::BearerToken => "bearer-token",
            Self::PrivateKey => "private-key",
            Self::Email => "email",
            Self::Uuid => "uuid",
            Self::LongNumericIdentifier => "long-numeric-identifier",
            Self::Url => "url",
            Self::OpaqueToken => "opaque-token",
        }
    }
}

fn patterns() -> &'static [(SecretKind, Regex)] {
    static PATTERNS: OnceLock<Vec<(SecretKind, Regex)>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [
            (
                SecretKind::Jwt,
                r"[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}",
            ),
            (
                SecretKind::CredentialLabel,
                r"(?i)\b(access_token|refresh_token|id_token|client_secret|authorization)\b",
            ),
            (
                SecretKind::BearerToken,
                r"(?i)\bbearer\s+[A-Za-z0-9._~+/=-]{8,}",
            ),
            (
                SecretKind::PrivateKey,
                r"(?i)-----BEGIN(?: [A-Z0-9]+)? PRIVATE KEY-----",
            ),
            (
                SecretKind::Email,
                r"(?i)\b[A-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[A-Z0-9-]+(?:\.[A-Z0-9-]+)+\b",
            ),
            (
                SecretKind::Uuid,
                r"(?i)\b[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}\b",
            ),
            (SecretKind::LongNumericIdentifier, r"\b[0-9]{16,20}\b"),
            (SecretKind::Url, r#"(?i)\bhttps?://[^\s"']+"#),
            (SecretKind::OpaqueToken, r"\b[A-Za-z0-9_+/=-]{80,}\b"),
        ]
        .into_iter()
        .map(|(kind, pattern)| {
            (
                kind,
                Regex::new(pattern).expect("built-in secret scanner pattern must compile"),
            )
        })
        .collect()
    })
}

/// Scan a complete artifact line before it crosses a persistence boundary.
///
/// The function returns only a finding category so callers cannot accidentally
/// echo the secret into logs while reporting a rejection.
pub fn scan_for_secrets(value: &str) -> Result<(), SecretKind> {
    for (kind, pattern) in patterns() {
        if pattern.is_match(value) {
            return Err(*kind);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_each_supported_secret_shape_without_returning_the_value() {
        let cases = [
            ("aaaaaaaa.bbbbbbbb.cccccccc", SecretKind::Jwt),
            (
                r#"{"refresh_token":"not-printed"}"#,
                SecretKind::CredentialLabel,
            ),
            ("Bearer abcdefghijklmnop", SecretKind::BearerToken),
            ("-----BEGIN PRIVATE KEY-----", SecretKind::PrivateKey),
            ("player@example.invalid", SecretKind::Email),
            ("123e4567-e89b-42d3-a456-426614174000", SecretKind::Uuid),
            ("2535000000000001", SecretKind::LongNumericIdentifier),
            ("https://example.invalid/private", SecretKind::Url),
            (
                "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcdefghijklmnopqr",
                SecretKind::OpaqueToken,
            ),
        ];

        for (value, expected) in cases {
            assert_eq!(scan_for_secrets(value), Err(expected));
            assert!(!expected.as_str().contains(value));
        }
    }

    #[test]
    fn accepts_trace_v2_metadata() {
        let line = r#"{"schema":"geyserite.trace-v2","v":2,"seq":1,"ts":12,"dir":"C→P","proto":"Bedrock","bedrock_protocol":2168,"id":193,"name":"RequestNetworkSettings","state":"Login","size":4,"classification":"payload-redacted","data":{"kind":"payload-removed","byte_length":4}}"#;
        assert_eq!(scan_for_secrets(line), Ok(()));
    }
}
