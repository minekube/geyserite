//! Connection test command - tests if the server is reachable from outside
//!
//! Ported from: org/geysermc/geyser/command/defaults/ConnectionTestCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/ConnectionTestCommand.java

use std::sync::{Arc, Mutex};

use rand::Rng;
use serde::Deserialize;

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;
use crate::config::GeyserConfig;
use crate::util::loopback_util;

/// Result of a connection test
#[allow(dead_code)]
struct ConnectionTestResult {
    /// Messages to send back to the user
    messages: Vec<String>,
    /// Whether the test was successful
    success: bool,
}

/// API response from checker.geysermc.org
#[derive(Debug, Deserialize)]
struct CheckerResponse {
    success: bool,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    cache: Option<CacheInfo>,
    #[serde(default)]
    ping: Option<PingInfo>,
}

#[derive(Debug, Deserialize)]
struct CacheInfo {
    #[serde(rename = "fromCache")]
    from_cache: bool,
    #[serde(rename = "secondsSince", default)]
    seconds_since: i32,
}

#[derive(Debug, Deserialize)]
struct PingInfo {
    #[serde(rename = "tcpFirst", default)]
    tcp_first: bool,
    #[serde(default)]
    pong: Option<PongInfo>,
}

#[derive(Debug, Deserialize)]
struct PongInfo {
    #[serde(default)]
    motd: String,
}

/// The MOTD is temporarily changed during the connection test.
/// This allows us to check if we are pinging the correct Geyser instance.
static CONNECTION_TEST_MOTD: Mutex<Option<String>> = Mutex::new(None);

/// Gets the current connection test MOTD, if any
pub fn get_connection_test_motd() -> Option<String> {
    CONNECTION_TEST_MOTD.lock().ok()?.clone()
}

/// Normalizes a raw address argument: strips stray `<`/`>` (from users pasting a placeholder
/// literally), and unwraps a bracketed IPv6 literal (`[2001:db8::1]` -> `2001:db8::1`) so it can
/// be checked/used the same way as any other address.
///
/// Ported from GeyserMC/Geyser@5f6d017d0 ("Fix: Accept IPv6 addresses in the connection test
/// command", #6628). Java's fix also switched the command's argument parser from a typed
/// string/integer pair to a single greedy string manually split on whitespace, since a typed
/// string argument maps to Brigadier's word grammar on some platforms and rejects the colons in
/// an IPv6 literal - this port's command dispatch already splits the raw input on whitespace
/// itself (see `command::registry`) with no such grammar restriction, so only the actual
/// argument-content fix applies here.
fn normalize_ip_argument(raw: &str) -> String {
    let stripped = raw.replace('<', "").replace('>', "");
    stripped
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .map(str::to_string)
        .unwrap_or(stripped)
}

/// Connection test command - checks if the server is reachable externally
pub struct ConnectionTestCommand {
    config: Arc<GeyserConfig>,
}

impl ConnectionTestCommand {
    pub fn new(config: Arc<GeyserConfig>) -> Self {
        Self { config }
    }

    /// Run the async connection test against checker.geysermc.org
    ///
    /// Based on Java: ConnectionTestCommand.execute() async block
    async fn run_connection_test(
        url: &str,
        expected_motd: &str,
        _ip: &str,
        _port: u16,
    ) -> Result<ConnectionTestResult, String> {
        use crate::util::web_utils::WebUtils;

        let mut messages = Vec::new();

        // Check loopback on Windows
        if loopback_util::needs_loopback() {
            messages.push(
                "Loopback is not applied on this computer! You will have issues connecting from the same computer. \
                See here for steps on how to resolve: https://wiki.geysermc.org/geyser/fixing-unable-to-connect-to-world/#using-geyser-on-the-same-computer"
                    .to_string()
            );
        }

        // Fetch the response from the checker API
        let response: CheckerResponse = WebUtils::get_json(url)
            .await
            .map_err(|e| format!("Failed to check connection: {}", e))?;

        if response.success {
            // Check cache info
            let when = if let Some(cache) = &response.cache {
                if cache.from_cache {
                    format!("{} seconds ago", cache.seconds_since)
                } else {
                    "now".to_string()
                }
            } else {
                "now".to_string()
            };

            // Check if MOTD matches
            if let Some(ping) = &response.ping {
                if let Some(pong) = &ping.pong {
                    if pong.motd != expected_motd {
                        messages.push(format!(
                            "The MOTD did not match when we pinged the server (we got '{}'). \
                            Did you supply the correct IP and port of your server?",
                            pong.motd
                        ));
                        return Ok(ConnectionTestResult { messages, success: false });
                    }
                }

                // Check for TCP first (firewall issues)
                if ping.tcp_first {
                    messages.push(
                        "Your server hardware likely has some sort of firewall preventing people from joining easily. \
                        See https://geysermc.link/ovh-firewall for more information."
                            .to_string()
                    );
                    return Ok(ConnectionTestResult { messages, success: false });
                }
            }

            messages.push(format!("Your server is likely online and working as of {}!", when));
            Ok(ConnectionTestResult { messages, success: true })
        } else {
            messages.push("Your server is likely unreachable from outside the network!".to_string());
            if let Some(msg) = response.message {
                if !msg.is_empty() {
                    messages.push(format!("Got the error message: {}", msg));
                }
            }
            Ok(ConnectionTestResult { messages, success: false })
        }
    }

    fn send_links(source: &dyn GeyserCommandSource) {
        source.send_message(
            "If you still face issues, check the setup guide for instructions: \
             https://wiki.geysermc.org/geyser/setup/",
        );
        source.send_message(
            "If that does not work, see https://wiki.geysermc.org/geyser/fixing-unable-to-connect-to-world/, \
             or contact us on Discord: https://discord.gg/geysermc",
        );
    }

    fn validate_ip_and_port(
        &self,
        source: &dyn GeyserCommandSource,
        ip: &str,
        port: u16,
        port_specified: bool,
    ) -> bool {
        // Users often mistakenly test with literal "ip" instead of their actual IP
        if ip == "ip" {
            source.send_message(&format!(
                "{ip} is not a valid IP, and instead a placeholder. Please specify the IP to check.",
            ));
            return false;
        }

        // Issue: checking 0.0.0.0 won't work
        if ip == "0.0.0.0" {
            source.send_message(
                "Please specify the IP that you would connect with. \
                 0.0.0.0 in the config tells Geyser to listen on the server's IPv4.",
            );
            return false;
        }

        // Issue: people testing local ip
        if ip == "localhost"
            || ip == "::1"
            || ip.starts_with("127.")
            || ip.starts_with("10.")
            || ip.starts_with("192.168.")
        {
            source.send_message(
                "This tool checks if connections from other networks are possible, \
                 so you cannot check a local IP.",
            );
            return false;
        }

        // Issue: port out of bounds (already validated by parser, but double check).
        // Java's `port <= 0 || port >= 65535` over an `int`; a `u16` already excludes
        // everything outside the range, leaving the two rejected endpoints themselves.
        if port == 0 || port == u16::MAX {
            source.send_message("The port you specified is invalid! Please specify a valid port.");
            return false;
        }

        let config = &self.config;
        let bedrock_port = config.bedrock.address.port();

        // Issue: do the ports not line up?
        if port != bedrock_port {
            if port_specified {
                source.send_message(&format!(
                    "The port you are testing with ({port}) is not the same as you set in your Geyser configuration ({bedrock_port})",
                ));
                source.send_message(
                    "Re-run the command with the port in the config, or change the `bedrock` `port` in the config.",
                );
            } else {
                source.send_message(&format!(
                    "You did not specify the port to check (add it with \":<port>\"), \
                     and the default port 19132 does not match the port in your Geyser configuration ({bedrock_port})!",
                ));
                source.send_message(
                    "Re-run the command with that port, or change the port in the config under `bedrock` `port`.",
                );
            }
        }

        // Issue: is the `bedrock` `address` in the config different from 0.0.0.0?
        let bedrock_ip = config.bedrock.address.ip();
        if !bedrock_ip.is_unspecified() {
            source.send_message(
                "The address specified in `bedrock` `address` is not \"0.0.0.0\" - \
                 this may cause issues unless this is deliberate and intentional.",
            );
        }

        // Issue: did someone turn on enable-proxy-protocol, and they didn't mean it?
        if config.bedrock.enable_proxy_protocol {
            source.send_message(
                "You have the `use-haproxy-protocol` setting enabled. \
                 Unless you're deliberately using additional software that REQUIRES this setting, \
                 you may not need it enabled.",
            );
        }

        true
    }
}

impl GeyserCommand for ConnectionTestCommand {
    fn name(&self) -> &str {
        "connectiontest"
    }

    fn description(&self) -> &str {
        "geyser.commands.connectiontest.desc"
    }

    fn permission(&self) -> &str {
        "geyser.command.connectiontest"
    }

    fn permission_default(&self) -> Option<TriState> {
        Some(TriState::NotSet)
    }

    fn execute(&self, source: &dyn GeyserCommandSource, args: &[&str]) {
        // Parse arguments: <address> [port]
        if args.is_empty() {
            source.send_message("Usage: /geyser connectiontest <address> [port]");
            return;
        }

        // Replace "<" and ">" symbols if they are present to avoid the common issue,
        // and unwrap a bracketed IPv6 literal. Ported from GeyserMC/Geyser@5f6d017d0 ("Fix:
        // Accept IPv6 addresses in the connection test command", #6628).
        let ip = normalize_ip_argument(args[0]);
        let port_specified = args.len() > 1;
        let default_port = self.config.bedrock.address.port();
        let port: u16 = if port_specified {
            match args[1].parse() {
                Ok(p) if p > 0 && p < 65535 => p,
                _ => {
                    source.send_message("Invalid port number. Please specify a port between 1-65534.");
                    return;
                }
            }
        } else {
            default_port
        };

        // Validate IP and port
        if !self.validate_ip_and_port(source, &ip, port, port_specified) {
            return;
        }

        // Generate random MOTD for verification
        let mut rng = rand::thread_rng();
        let random_bytes: [u8; 2] = rng.gen();
        let random_str: String = random_bytes.iter().map(|b| format!("{:02x}", b)).collect();
        let connection_test_motd = format!("Geyser Connection Test {}", random_str);

        // Set the global MOTD
        if let Ok(mut motd) = CONNECTION_TEST_MOTD.lock() {
            *motd = Some(connection_test_motd.clone());
        }

        source.send_message(&format!(
            "Testing server connection to {ip} with port: {port} now. Please wait...",
        ));

        // URL encode the IP for the API call
        let encoded_ip: String = ip
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_' || c == '~' {
                    c.to_string()
                } else {
                    format!("%{:02X}", c as u8)
                }
            })
            .collect();

        let url = format!(
            "https://checker.geysermc.org/ping?hostname={encoded_ip}&port={port}",
        );

        // Spawn an async task to perform the HTTP check
        // Based on Java: CompletableFuture.runAsync(...)
        let test_motd = connection_test_motd.clone();
        let check_url = url.clone();

        // Spawn the async connection test
        tokio::spawn(async move {
            // Execute the connection test
            match Self::run_connection_test(&check_url, &test_motd, &ip, port).await {
                Ok(result) => {
                    // Clear the test MOTD
                    if let Ok(mut motd) = CONNECTION_TEST_MOTD.lock() {
                        *motd = None;
                    }

                    // Log results to console since we can't send to the original source
                    // In a real implementation, you'd need a way to send messages back
                    for msg in result.messages {
                        tracing::info!("{}", msg);
                    }
                }
                Err(e) => {
                    // Clear the test MOTD
                    if let Ok(mut motd) = CONNECTION_TEST_MOTD.lock() {
                        *motd = None;
                    }
                    tracing::error!("Connection test error: {}", e);
                }
            }
        });

        // Note: In the async model, results will be logged asynchronously
        // The source receives immediate feedback that the test is running
        Self::send_links(source);
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_ip_argument;

    #[test]
    fn test_normalize_ip_argument_unwraps_bracketed_ipv6() {
        assert_eq!(normalize_ip_argument("[2001:db8::1]"), "2001:db8::1");
        assert_eq!(normalize_ip_argument("[::1]"), "::1");
    }

    #[test]
    fn test_normalize_ip_argument_strips_placeholder_brackets() {
        assert_eq!(normalize_ip_argument("<ip>"), "ip");
    }

    #[test]
    fn test_normalize_ip_argument_leaves_plain_addresses_unchanged() {
        assert_eq!(normalize_ip_argument("example.com"), "example.com");
        assert_eq!(normalize_ip_argument("1.2.3.4"), "1.2.3.4");
        // Unbracketed IPv6 (no ambiguity since there are no spaces to split on).
        assert_eq!(normalize_ip_argument("2001:db8::1"), "2001:db8::1");
    }
}
