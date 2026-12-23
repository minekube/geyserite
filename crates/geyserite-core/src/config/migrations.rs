//! Changes to configuration files written for older versions.
//!
//! Ported from: org/geysermc/geyser/configuration/ConfigMigrations.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/configuration/ConfigMigrations.java

use serde_yaml::Value;
use tracing::error;

/// The configuration with a "raknet" transport, which was removed, moved to "nethernet", or `None`
/// if it asks for anything else.
///
/// Not "both", so signaling and WebRTC can share the Bedrock port without RakNet in the way.
pub(super) fn move_raknet_only(contents: &str) -> Result<Option<Value>, serde_yaml::Error> {
    let mut root: Value = serde_yaml::from_str(contents)?;
    let Some(transport) = root.get_mut("bedrock").and_then(|bedrock| bedrock.get_mut("transport")) else {
        return Ok(None);
    };
    if !transport.as_str().is_some_and(|name| name.eq_ignore_ascii_case("raknet")) {
        return Ok(None);
    }
    error!("      / \\");
    error!("     /   \\      WARNING! Raknet-only transport has now been REMOVED.");
    error!("    /  |  \\     Your server now tries to use NetherNet transport,");
    error!("   /   |   \\    which means you MUST setup the network configurations required.");
    error!("  /         \\   Please see Geyser's blog post over at https://geysermc.org/blog/preparing-for-nethernet");
    error!(" /     o     \\  on how to configure NetherNet for your server.");
    error!("/_____________\\");
    *transport = Value::from("nethernet");
    Ok(Some(root))
}
