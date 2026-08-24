//! Texture URL domain validation
//!
//! Ported from: org/geysermc/mcprotocollib/auth/util/TextureUrlChecker.java (MCProtocolLib)
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/auth/util/TextureUrlChecker.java
//!
//! Restricts skin/cape texture downloads to Mojang/Minecraft's own domains, matching
//! `SkinProvider.downloadImage`'s `TextureUrlChecker.isAllowedTextureDomain(imageUrl)` guard.
//! Without this, a texture URL (fully controlled by whichever Java server this session is
//! connected to, via the player's `textures` game profile property) could point anywhere -
//! including internal/private network addresses - and this server would fetch it, a
//! server-side request forgery (SSRF) vector.

const ALLOWED_SCHEMES: &[&str] = &["http", "https"];

const ALLOWED_DOMAINS: &[&str] = &[".minecraft.net", ".mojang.com"];

const BLOCKED_DOMAINS: &[&str] = &[
    "bugs.mojang.com",
    "education.minecraft.net",
    "feedback.minecraft.net",
];

/// Whether `url` is allowed to be fetched as a skin/cape texture.
///
/// Ported from: `TextureUrlChecker.isAllowedTextureDomain`.
pub fn is_allowed_texture_domain(url: &str) -> bool {
    let Ok(uri) = url::Url::parse(url) else {
        return false;
    };

    if !ALLOWED_SCHEMES.contains(&uri.scheme()) {
        return false;
    }

    let Some(domain) = uri.host_str() else {
        return false;
    };

    // Matches Java's `IDN.toUnicode(domain)` + reject-if-mixed-case check: `url::Url` already
    // normalizes the host to lowercase ASCII/punycode form during parsing (unlike Java's `URI`,
    // which preserves the original case), so there is no separate case-mismatch signal to
    // detect here - `Url::host_str()` is always already lowercase. Reject punycode-look
    // homograph domains (`xn--` labels) outright instead: Java's check exists to catch
    // Unicode-lookalike domains smuggled in as mixed-case punycode, and this port has no
    // equivalent "was this originally mixed-case Unicode" signal to compare against post-parse,
    // so treating any punycode label as untrusted is the closest safe equivalent.
    if domain.split('.').any(|label| label.starts_with("xn--")) {
        return false;
    }

    is_domain_on_list(domain, ALLOWED_DOMAINS) && !is_domain_on_list(domain, BLOCKED_DOMAINS)
}

fn is_domain_on_list(domain: &str, list: &[&str]) -> bool {
    list.iter().any(|entry| domain.ends_with(entry))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_minecraft_net_textures() {
        assert!(is_allowed_texture_domain(
            "http://textures.minecraft.net/texture/abc123"
        ));
    }

    #[test]
    fn allows_mojang_com() {
        assert!(is_allowed_texture_domain("https://api.mojang.com/foo"));
    }

    #[test]
    fn rejects_disallowed_domain() {
        assert!(!is_allowed_texture_domain("http://evil.example.com/skin.png"));
    }

    #[test]
    fn rejects_internal_addresses() {
        assert!(!is_allowed_texture_domain("http://169.254.169.254/latest/meta-data/"));
        assert!(!is_allowed_texture_domain("http://localhost:8080/admin"));
        assert!(!is_allowed_texture_domain("http://127.0.0.1/"));
        assert!(!is_allowed_texture_domain("http://internal.corp/"));
    }

    #[test]
    fn rejects_blocked_subdomains_even_though_they_end_in_an_allowed_domain() {
        assert!(!is_allowed_texture_domain("https://bugs.mojang.com/browse/MC-1"));
        assert!(!is_allowed_texture_domain("https://education.minecraft.net/"));
        assert!(!is_allowed_texture_domain("https://feedback.minecraft.net/"));
    }

    #[test]
    fn rejects_disallowed_schemes() {
        assert!(!is_allowed_texture_domain("ftp://textures.minecraft.net/x"));
        assert!(!is_allowed_texture_domain("file:///etc/passwd"));
    }

    #[test]
    fn rejects_malformed_urls() {
        assert!(!is_allowed_texture_domain("not a url"));
        assert!(!is_allowed_texture_domain(""));
    }

    #[test]
    fn allows_subdomains_of_allowed_domains() {
        assert!(is_allowed_texture_domain("https://textures.minecraft.net/"));
        assert!(is_allowed_texture_domain("https://sessionserver.mojang.com/"));
    }

    #[test]
    fn rejects_lookalike_domain_that_merely_ends_with_the_allowed_suffix_as_a_prefix_trick() {
        // ".minecraft.net" as a suffix match would also match "evilminecraft.net" if the leading
        // dot weren't required - confirms the leading dot in ALLOWED_DOMAINS is load-bearing.
        assert!(!is_allowed_texture_domain("https://evilminecraft.net/"));
    }
}
