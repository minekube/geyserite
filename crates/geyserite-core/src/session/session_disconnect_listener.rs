//! Tells players what to do about a disconnect that isn't their fault
//!
//! Ported from: org/geysermc/geyser/session/SessionDisconnectListener.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/SessionDisconnectListener.java

use serde_json::Value;

use crate::network::protocol;
use crate::text::GeyserLocale;
use crate::translator::text::convert_message;

/// A better message than the one of the server, if there is one
pub fn on_session_disconnect(reason: &Value, locale: &str) -> Option<String> {
    let advice = if is_outdated_server(reason) {
        let version = protocol::java_versions().first().copied().unwrap_or_default();
        GeyserLocale::get_player_locale_string("geyser.network.remote.outdated.server", locale, &[version])
    } else if translation_key(reason) == Some("multiplayer.disconnect.missing_public_key") {
        "Please set `enforce-secure-profile` to `false` in server.properties for Bedrock players to be able to connect."
            .to_owned()
    } else {
        return None;
    };
    let original = convert_message(&reason.to_string(), locale);
    let original =
        GeyserLocale::get_player_locale_string("geyser.network.remote.original_disconnect_message", locale, &[&original]);
    Some(format!("{advice}\n{original}"))
}

fn translation_key(component: &Value) -> Option<&str> {
    component.get("translate")?.as_str()
}

fn is_outdated_server(reason: &Value) -> bool {
    const MESSAGE: &str = "Outdated server!";
    if let Some(key) = translation_key(reason) {
        return matches!(
            key,
            "multiplayer.disconnect.incompatible"
                // Velocity 1.18 says this to a client of 1.19
                | "multiplayer.disconnect.outdated_client"
                // Servers since at least 1.15.2
                | "multiplayer.disconnect.outdated_server"
        ) || key.starts_with(MESSAGE); // Servers of 1.15.2 with ViaVersion
    }
    let is_message = |component: &Value| {
        let text = component.as_str().or_else(|| component.get("text")?.as_str());
        text.is_some_and(|text| text.starts_with(MESSAGE))
    };
    // Paper has the message in a child. A list is a component too: its first entry with the others as children.
    let children = match reason {
        Value::Array(components) => Some(components),
        _ => reason.get("extra").and_then(Value::as_array),
    };
    is_message(reason) || children.is_some_and(|children| children.iter().any(is_message))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::text::GeyserLocale;

    #[test]
    fn an_outdated_server_is_explained() {
        GeyserLocale::load_bundled("en_US");
        for reason in [
            json!({"translate": "multiplayer.disconnect.incompatible", "with": ["1.8"]}),
            json!({"translate": "multiplayer.disconnect.outdated_client"}),
            json!({"translate": "Outdated server! I'm still on 1.15.2"}),
            json!("Outdated server! I'm still on 1.8.8"),
            json!({"text": "Outdated server! I'm still on 1.8.8"}),
            json!({"text": "", "extra": [{"text": "Outdated server! I'm still on 1.17.1"}]}),
            json!(["", {"text": "Outdated server! I'm still on 1.17.1"}]),
        ] {
            let message = on_session_disconnect(&reason, "en_US").expect("a message");
            let (advice, original) = message.split_once('\n').unwrap();
            assert!(advice.contains(protocol::java_versions()[0]), "{advice}");
            assert!(!original.is_empty());
        }
    }

    #[test]
    fn a_missing_key_is_explained() {
        let reason = json!({"translate": "multiplayer.disconnect.missing_public_key"});
        let message = on_session_disconnect(&reason, "en_US").unwrap();
        assert!(message.starts_with("Please set `enforce-secure-profile` to `false`"));
    }

    #[test]
    fn other_reasons_stay_as_they_are() {
        for reason in [
            json!("Kicked"),
            json!({"translate": "multiplayer.disconnect.kicked"}),
            json!({"text": "Kicked", "extra": ["The server isn't outdated"]}),
        ] {
            assert_eq!(on_session_disconnect(&reason, "en_US"), None);
        }
    }
}
