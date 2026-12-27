//! Ported from: org/geysermc/geyser/ping/GeyserPingInfo.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/ping/GeyserPingInfo.java

use serde::{Deserialize, Deserializer};

/// The answer of a Java server to a ping.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct GeyserPingInfo {
    /// The MOTD, a component in JSON or a text.
    #[serde(default, deserialize_with = "description")]
    pub description: Option<String>,
    /// Servers can hide it.
    #[serde(default)]
    pub players: Option<Players>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Players {
    pub max: i32,
    pub online: i32,
}

/// Keeps a component as JSON. Java Geyser also does so with a text, and then shows its quotes.
fn description<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(Option::<serde_json::Value>::deserialize(deserializer)?.map(|description| match description {
        serde_json::Value::String(text) => text,
        component => component.to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_every_kind_of_description() {
        let parse = |json| serde_json::from_str::<GeyserPingInfo>(json).unwrap();
        let info = parse(
            r#"{"version":{"name":"1.21"},"players":{"max":20,"online":5,"sample":[]},"description":{"text":"Hi"}}"#,
        );
        assert_eq!(info.description.as_deref(), Some(r#"{"text":"Hi"}"#));
        assert_eq!(info.players, Some(Players { max: 20, online: 5 }));
        assert_eq!(parse(r#"{"description":"Hi"}"#).description.as_deref(), Some("Hi"));
        assert_eq!(parse("{}"), GeyserPingInfo::default());
    }
}
