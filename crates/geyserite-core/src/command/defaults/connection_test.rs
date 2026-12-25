//! Tests whether players from elsewhere can reach this server.
//!
//! Ported from: org/geysermc/geyser/command/defaults/ConnectionTestCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/ConnectionTestCommand.java

use std::sync::Arc;

use geyserite_api::TriState;
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::Value;

use crate::command::{Argument, ArgumentKind, Arguments, GeyserCommand, GeyserCommandSource};
use crate::config::GeyserConfig;
use crate::geyser::Geyser;
use crate::util::{url_encode, WebError, WebUtils};

/// The MOTD that proves that the checker reached this server and not another one.
static CONNECTION_TEST_MOTD: Mutex<Option<String>> = Mutex::new(None);

/// What to answer pings with instead of the MOTD while a test runs.
pub fn connection_test_motd() -> Option<String> {
    CONNECTION_TEST_MOTD.lock().clone()
}

#[derive(Deserialize)]
struct CheckerResponse {
    success: bool,
    message: Option<String>,
    cache: Option<Cache>,
    ping: Option<Ping>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cache {
    #[serde(default)]
    from_cache: Value,
    seconds_since: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ping {
    #[serde(default)]
    tcp_first: bool,
    pong: Option<Pong>,
}

#[derive(Deserialize)]
struct Pong {
    motd: String,
}

pub fn command() -> GeyserCommand {
    GeyserCommand::new(
        "connectiontest",
        "geyser.commands.connectiontest.desc",
        "geyser.command.connectiontest",
        Some(TriState::NotSet),
        |context| {
            let source = context.source.clone();
            let config = Geyser::instance().config();
            match address(context.argument, config.advanced.bedrock.broadcast_port) {
                Err(problem) => source.send_message(&problem),
                Ok((host, port, port_given)) => {
                    for hint in hints(&config, port, port_given) {
                        source.send_message(&hint);
                    }
                    tokio::spawn(test(source, host, port));
                }
            }
        },
    )
    // Everything that follows, as an IPv6 address has colons in it
    .arguments(Arguments::One(Argument { name: "address", required: true, kind: ArgumentKind::Text }))
}

/// The host and port to test, and whether the port was typed. Fails with what to tell the user.
fn address(typed: &str, default_port: u16) -> Result<(String, u16, bool), String> {
    const INVALID_PORT: &str = "The port you specified is invalid! Please specify a valid port.";

    let words: Vec<&str> = typed.split_whitespace().collect();
    if words.len() > 2 {
        return Err("Please specify only an address, optionally followed by a port.".to_owned());
    }
    let port = match words.get(1) {
        Some(port) => port.parse::<i32>().map_err(|_| INVALID_PORT)?,
        None => default_port.into(),
    };
    // Replace "<" and ">" symbols if they are present to avoid the common issue of people including them,
    // and unwrap bracketed IPv6 literals
    let host = words[0].replace(['<', '>'], "");
    let host = host.strip_prefix('[').and_then(|host| host.strip_suffix(']')).unwrap_or(&host).to_owned();

    if host == "ip" {
        return Err("ip is not a valid IP, and instead a placeholder. Please specify the IP to check.".to_owned());
    }
    if host == "0.0.0.0" {
        return Err("Please specify the IP that you would connect with. 0.0.0.0 in the config tells Geyser to the listen \
                    on the server's IPv4."
            .to_owned());
    }
    if host == "localhost" || host == "::1" || ["127.", "10.", "192.168."].iter().any(|local| host.starts_with(local)) {
        return Err("This tool checks if connections from other networks are possible, so you cannot check a local IP."
            .to_owned());
    }
    match u16::try_from(port) {
        Ok(port @ 1..=65534) => Ok((host, port, words.len() == 2)),
        _ => Err(INVALID_PORT.to_owned()),
    }
}

/// What in the config is often wrong when nobody can join.
fn hints(config: &GeyserConfig, port: u16, port_given: bool) -> Vec<String> {
    let mut hints = Vec::new();
    let mut hint = |text: &str| hints.push(text.to_owned());
    let advanced = &config.advanced.bedrock;
    let (own_port, broadcast_port) = (config.bedrock.port, advanced.broadcast_port);

    if broadcast_port == own_port {
        if port_given && port != own_port {
            hint(&format!(
                "The port you are testing with ({port}) is not the same as you set in your Geyser configuration ({own_port})"
            ));
            hint("Re-run the command with the port in the config, or change the `bedrock` `port` in the config.");
            if config.bedrock.clone_remote_port {
                hint("You have `clone-remote-port` enabled. This option ignores the `bedrock` `port` in the config, and \
                      uses the Java server port instead.");
            }
        }
    } else if broadcast_port != port {
        hint(&format!(
            "The port you are testing with ({port}) is not the same as the broadcast port set in your Geyser \
             configuration ({broadcast_port}). "
        ));
        hint("You ONLY need to change the broadcast port if clients connects with a port different from the port Geyser \
              is running on.");
        hint("Re-run the command with the port in the config, or change the `bedrock` `broadcast-port` in the config.");
    }
    if config.bedrock.address != "0.0.0.0" {
        hint("The address specified in `bedrock` `address` is not \"0.0.0.0\" - this may cause issues unless this is \
              deliberate and intentional.");
    }
    if advanced.use_haproxy_protocol() {
        hint("You have proxies listed in the `haproxy-protocol-whitelisted-ips` setting, which turns HAProxy protocol on. \
              Unless you're deliberately using additional software that REQUIRES this setting, you may not need it.");
    }
    if !advanced.webrtc_proxy_protocol_relays.is_empty() {
        hint("You have relays listed in the `webrtc-proxy-protocol-relays` setting, so players can only reach NetherNet \
              through them. Unless you're deliberately using additional software that REQUIRES this setting, you may not \
              need it.");
    }
    hints
}

async fn test(source: Arc<dyn GeyserCommandSource>, host: String, port: u16) {
    if let Some(record) = WebUtils::find_srv_record(&host).await {
        if record.target != host && record.port != port {
            source.send_message(&format!(
                "Bedrock Edition does not support SRV records. Try connecting to your server using the address {} and the \
                 port {}. If that fails, re-run this command with that address and port.",
                record.target, record.port
            ));
            return;
        }
    }

    // Generate some random, unique bits that another server wouldn't provide
    let motd = format!("Geyser Connection Test {:04x}", rand::random::<u16>());
    source.send_message(&format!("Testing server connection to {host} with port: {port} now. Please wait..."));
    *CONNECTION_TEST_MOTD.lock() = Some(motd.clone());
    let url = format!("https://checker.geysermc.org/ping?hostname={}&port={port}", url_encode(&host));
    let response: Result<CheckerResponse, WebError> = WebUtils::get_json(&url).await;
    *CONNECTION_TEST_MOTD.lock() = None;

    match response.map(|response| verdict(response, &motd)) {
        Ok(Some(messages)) => {
            for message in messages {
                source.send_message(&message);
            }
            source.send_message(
                "If you still face issues, check the setup guide for instructions: https://wiki.geysermc.org/geyser/setup/",
            );
            source.send_message(
                "If that does not work, see https://wiki.geysermc.org/geyser/fixing-unable-to-connect-to-world/, or \
                 contact us on Discord: https://discord.gg/geysermc",
            );
        }
        failed => {
            let error = failed.err().map_or_else(|| "the answer has no pong".to_owned(), |error| error.to_string());
            source.send_message(
                "An error occurred while trying to check your connection! Check the console for more information.",
            );
            tracing::error!("Error while trying to check your connection! {error}");
        }
    }
}

/// What to say about the answer of the checker, or `None` if it makes no sense.
fn verdict(response: CheckerResponse, motd: &str) -> Option<Vec<String>> {
    if !response.success {
        let mut messages = vec!["Your server is likely unreachable from outside the network!".to_owned()];
        if let Some(message) = response.message.filter(|message| !message.is_empty()) {
            messages.push(format!("Got the error message: {message}"));
        }
        return Some(messages);
    }
    let ping = response.ping?;
    let remote_motd = ping.pong?.motd;
    if remote_motd != motd {
        return Some(vec![format!(
            "The MOTD did not match when we pinged the server (we got '{remote_motd}'). Did you supply the correct IP and \
             port of your server?"
        )]);
    }
    if ping.tcp_first {
        return Some(vec![
            "Your server hardware likely has some sort of firewall preventing people from joining easily. See \
             https://geysermc.link/ovh-firewall for more information."
                .to_owned(),
        ]);
    }
    let cache = response.cache?;
    let when = if cache.from_cache.is_null() {
        "now".to_owned()
    } else {
        format!("{} seconds ago", cache.seconds_since? as i64)
    };
    Some(vec![format!("Your server is likely online and working as of {when}!")])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_address() {
        let ok = |host: &str, port, given| Ok((host.to_owned(), port, given));
        assert_eq!(address("example.com", 19132), ok("example.com", 19132, false));
        assert_eq!(address("  <198.51.100.1>   19133 ", 19132), ok("198.51.100.1", 19133, true));
        assert_eq!(address("[2001:db8::1] 1", 19132), ok("2001:db8::1", 1, true));
        assert_eq!(address("2001:db8::1", 19132), ok("2001:db8::1", 19132, false));
        for (typed, problem) in [
            ("a 1 2", "Please specify only"),
            ("a b", "The port you specified is invalid"),
            ("a 0", "The port you specified is invalid"),
            ("a 65535", "The port you specified is invalid"),
            ("<ip>", "ip is not a valid IP"),
            ("0.0.0.0", "Please specify the IP"),
            ("192.168.0.4", "This tool checks"),
        ] {
            let error = address(typed, 19132).unwrap_err();
            assert!(error.starts_with(problem), "{typed}: {error}");
        }
    }

    #[test]
    fn points_at_a_wrong_port() {
        let mut config = GeyserConfig::default();
        config.advanced.bedrock.broadcast_port = config.bedrock.port;
        assert!(hints(&config, 19132, false).is_empty());
        assert!(hints(&config, 19133, true)[0].contains("(19133) is not the same as you set in your Geyser configuration (19132)"));

        config.advanced.bedrock.broadcast_port = 25000;
        assert!(hints(&config, 19132, true)[0].contains("broadcast port set in your Geyser configuration (25000)"));
        assert!(hints(&config, 25000, false).is_empty());
    }

    #[test]
    fn explains_the_answer() {
        let say = |json: &str| verdict(serde_json::from_str(json).unwrap(), "Geyser Connection Test 1234").unwrap()[0].clone();
        let online = r#"{"success":true,"cache":{"fromCache":null},"ping":{"tcpFirst":false,"pong":{"motd":"Geyser Connection Test 1234"}}}"#;
        assert_eq!(say(online), "Your server is likely online and working as of now!");
        assert!(say(&online.replace("null}", "true,\"secondsSince\":12}")).ends_with("as of 12 seconds ago!"));
        assert!(say(&online.replace("1234", "9")).contains("we got 'Geyser Connection Test 9'"));
        assert!(say(&online.replace("false", "true")).contains("firewall"));
        assert!(say(r#"{"success":false,"message":"timeout"}"#).contains("unreachable"));
    }
}
