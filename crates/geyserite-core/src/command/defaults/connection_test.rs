//! Connection test command - tests if the server is reachable from outside
//!
//! Ported from: org/geysermc/geyser/command/defaults/ConnectionTestCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/ConnectionTestCommand.java

use std::sync::{Arc, Mutex};

use rand::Rng;

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;
use crate::config::GeyserConfig;

/// The MOTD is temporarily changed during the connection test.
/// This allows us to check if we are pinging the correct Geyser instance.
static CONNECTION_TEST_MOTD: Mutex<Option<String>> = Mutex::new(None);

/// Gets the current connection test MOTD, if any
pub fn get_connection_test_motd() -> Option<String> {
    CONNECTION_TEST_MOTD.lock().ok()?.clone()
}

/// Connection test command - checks if the server is reachable externally
pub struct ConnectionTestCommand {
    config: Arc<GeyserConfig>,
}

impl ConnectionTestCommand {
    pub fn new(config: Arc<GeyserConfig>) -> Self {
        Self { config }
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
        // Issue: people commonly checking placeholders
        if ip == "ip" {
            source.send_message(&format!(
                "{} is not a valid IP, and instead a placeholder. Please specify the IP to check.",
                ip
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

        // Issue: port out of bounds (already validated by parser, but double check)
        if port == 0 || port >= 65535 {
            source.send_message("The port you specified is invalid! Please specify a valid port.");
            return false;
        }

        let config = &self.config;
        let bedrock_port = config.bedrock.address.port();

        // Issue: do the ports not line up?
        if port != bedrock_port {
            if port_specified {
                source.send_message(&format!(
                    "The port you are testing with ({}) is not the same as you set in your Geyser configuration ({})",
                    port, bedrock_port
                ));
                source.send_message(
                    "Re-run the command with the port in the config, or change the `bedrock` `port` in the config.",
                );
            } else {
                source.send_message(&format!(
                    "You did not specify the port to check (add it with \":<port>\"), \
                     and the default port 19132 does not match the port in your Geyser configuration ({})!",
                    bedrock_port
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

        // Replace "<" and ">" symbols if they are present to avoid the common issue
        let ip = args[0].replace('<', "").replace('>', "");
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
            "Testing server connection to {} with port: {} now. Please wait...",
            ip, port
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
            "https://checker.geysermc.org/ping?hostname={}&port={}",
            encoded_ip, port
        );

        // TODO: Blocked on async command execution infrastructure
        // The Java version uses CompletableFuture.runAsync() to perform the HTTP request.
        // We need to spawn this as an async task. For now, indicate the URL that would be called.
        source.send_message(&format!("Would check: {}", url));
        source.send_message("Note: Async HTTP not yet implemented for commands.");

        // Clear the test MOTD since we're not actually testing
        if let Ok(mut motd) = CONNECTION_TEST_MOTD.lock() {
            *motd = None;
        }

        Self::send_links(source);
    }
}
