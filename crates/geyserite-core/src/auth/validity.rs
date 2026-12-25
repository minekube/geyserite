//! From when until when a signed part of a login holds.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/util/ChainEntryWindow.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-connection/src/main/java/org/cloudburstmc/protocol/bedrock/util/ChainEntryWindow.java

use serde::Deserialize;

/// The time claims of a JWT, with the rules of jose4j's `NumericDateValidator`.
#[derive(Debug, Clone, Copy, Deserialize)]
pub(super) struct Validity {
    pub exp: Date,
    #[serde(default)]
    pub nbf: Option<Date>,
    #[serde(default)]
    pub iat: Option<Date>,
}

/// Seconds since 1970. Fractions are allowed and ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "serde_json::Number")]
pub(super) struct Date(pub i64);

impl TryFrom<serde_json::Number> for Date {
    type Error = String;

    fn try_from(number: serde_json::Number) -> Result<Self, String> {
        match number.as_i64() {
            Some(seconds) => Ok(Self(seconds)),
            None if number.is_f64() => Ok(Self(number.as_f64().unwrap_or_default() as i64)),
            None => Err(format!("{number} is no date")),
        }
    }
}

impl Validity {
    /// Whether it holds `now`, for a clock that may be off by so many seconds.
    pub fn holds(&self, now: u64, clock_skew: i64) -> bool {
        let now = i64::try_from(now).unwrap_or(i64::MAX);
        now.saturating_sub(clock_skew) < self.exp.0
            && self.nbf.is_none_or(|nbf| nbf.0 <= now.saturating_add(clock_skew) && nbf <= self.exp)
            && self.iat.is_none_or(|iat| iat <= self.exp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holds(claims: &str, clock_skew: i64) -> bool {
        serde_json::from_str::<Validity>(claims).unwrap().holds(1000, clock_skew)
    }

    #[test]
    fn holds_from_not_before_until_just_before_the_expiry() {
        assert!(holds(r#"{"exp": 1001}"#, 0));
        assert!(holds(r#"{"exp": 1001.9, "nbf": 1000.9, "iat": null}"#, 0));
        assert!(!holds(r#"{"exp": 1000}"#, 0));
        assert!(!holds(r#"{"exp": 1000.9}"#, 0));
        assert!(!holds(r#"{"exp": 2000, "nbf": 1001}"#, 0));
    }

    #[test]
    fn a_clock_may_be_off() {
        assert!(holds(r#"{"exp": 941, "nbf": 900}"#, 60));
        assert!(!holds(r#"{"exp": 940}"#, 60));
        assert!(holds(r#"{"exp": 2000, "nbf": 1060}"#, 60));
        assert!(!holds(r#"{"exp": 2000, "nbf": 1061}"#, 60));
    }

    #[test]
    fn nothing_expires_before_it_starts() {
        assert!(!holds(r#"{"exp": 1001, "nbf": 1002}"#, 60));
        assert!(!holds(r#"{"exp": 1001, "iat": 1002}"#, 0));
        assert!(holds(r#"{"exp": 1001, "iat": 1001}"#, 0));
    }

    #[test]
    fn needs_dates_that_are_numbers() {
        for claims in ["{}", r#"{"exp": null}"#, r#"{"exp": "2000"}"#, r#"{"exp": 2000, "nbf": "1"}"#] {
            assert!(serde_json::from_str::<Validity>(claims).is_err(), "{claims}");
        }
        assert!(serde_json::from_str::<Validity>(r#"{"exp": 18446744073709551615}"#).is_err());
    }
}
