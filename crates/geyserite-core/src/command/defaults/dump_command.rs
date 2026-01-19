//! Dump command for debugging
//!
//! Ported from: org/geysermc/geyser/command/defaults/DumpCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/DumpCommand.java
//!
//! Generates diagnostic dumps of Geyser's state for debugging purposes.
//! Can output to file (offline) or upload to dump.geysermc.org.

use std::path::PathBuf;

use crate::command::{GeyserCommand, GeyserCommandSource};
use crate::dump::DumpInfo;
use crate::geyser::Geyser;
use crate::text::{GeyserLocale, DARK_AQUA, RED};

/// URL for uploading dumps
const DUMP_URL: &str = "https://dump.geysermc.org/";

/// Command to generate debugging dumps
pub struct DumpCommand {
    name: String,
    description: String,
    permission: String,
}

impl DumpCommand {
    /// Creates a new dump command
    pub fn new(name: impl Into<String>, description: impl Into<String>, permission: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            permission: permission.into(),
        }
    }

    /// Collect dump information
    ///
    /// Based on Java: new DumpInfo(geyser, addLog)
    fn collect_dump_info(add_logs: bool) -> DumpInfo {
        // Create a new dump info with current state
        let mut info = DumpInfo::default();

        // Collect user platforms from active sessions
        if let Some(geyser) = Geyser::try_instance() {
            let sessions = geyser.session_manager().all_sessions();
            for session in &sessions {
                let device_os = session.client_data()
                    .map(|d| format!("{:?}", d.device_os))
                    .unwrap_or_else(|| "unknown".to_string());
                *info.user_platforms.entry(device_os).or_insert(0) += 1;
            }
        }

        // Add logs if requested
        if add_logs {
            // Java Geyser uploads logs to api.mclo.gs and includes the URL in the dump.
            // This requires reading the log file and uploading it, which we skip for now.
            // Logs are still viewable in the console output when running Geyserite.
            tracing::debug!("Log collection: logs are available in console output");
        }

        info
    }

    /// Write dump to file
    fn write_dump_to_file(dump_data: &str) -> Result<PathBuf, String> {
        use std::fs::File;
        use std::io::Write;

        let config_folder = if let Some(_geyser) = Geyser::try_instance() {
            // In the future, could use geyser.config() to get config folder
            // For now, use current directory
            PathBuf::from(".")
        } else {
            PathBuf::from(".")
        };

        let dump_path = config_folder.join("dump.json");

        let mut file = File::create(&dump_path)
            .map_err(|e| format!("Failed to create dump file: {}", e))?;

        file.write_all(dump_data.as_bytes())
            .map_err(|e| format!("Failed to write dump file: {}", e))?;

        Ok(dump_path)
    }

    /// Upload dump to dump.geysermc.org
    async fn upload_dump(dump_data: &str) -> Result<String, String> {
        use crate::util::web_utils::WebUtils;

        // Post to the dump service
        let url = format!("{}documents", DUMP_URL);
        let response = WebUtils::post(&url, dump_data)
            .await
            .map_err(|e| format!("Failed to upload dump: {}", e))?;

        // Parse response to get the key
        #[derive(serde::Deserialize)]
        struct DumpResponse {
            key: Option<String>,
            message: Option<String>,
        }

        let resp: DumpResponse = serde_json::from_str(&response)
            .map_err(|e| format!("Failed to parse dump response: {} (got: {})", e, response))?;

        if let Some(key) = resp.key {
            Ok(format!("{}{}", DUMP_URL, key))
        } else {
            Err(resp.message.unwrap_or_else(|| "Unknown error".to_string()))
        }
    }
}

impl GeyserCommand for DumpCommand {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn permission(&self) -> &str {
        &self.permission
    }

    fn aliases(&self) -> &[&str] {
        &[]
    }

    /// Executes the dump command
    ///
    /// Arguments:
    /// - `full`: Show sensitive information (not implemented - always masked)
    /// - `offline`: Write to file instead of uploading
    /// - `logs`: Include log files in dump (logs are available in console output)
    fn execute(&self, source: &dyn GeyserCommandSource, args: &[&str]) {
        // Parse arguments
        let mut show_sensitive = false;
        let mut offline_dump = false;
        let mut add_logs = false;

        for arg in args {
            match *arg {
                "full" => show_sensitive = true,
                "offline" => offline_dump = true,
                "logs" => add_logs = true,
                other => {
                    source.send_message(&format!(
                        "Invalid geyser dump option {}! Fallback to no arguments.",
                        other
                    ));
                }
            }
        }

        // Note: show_sensitive affects AsteriskSerializer in Java
        // In Rust, we don't have that infrastructure yet, so sensitive data
        // is always masked in the config serialization
        let _ = show_sensitive;

        // Notify user we're collecting data
        let locale = source.locale();
        source.send_message(&GeyserLocale::get_player_locale_string(
            "geyser.commands.dump.collecting",
            &locale,
            &[],
        ));

        // Collect dump info
        let dump_info = Self::collect_dump_info(add_logs);

        // Serialize to JSON
        let dump_data = match serde_json::to_string_pretty(&dump_info) {
            Ok(data) => data,
            Err(e) => {
                source.send_message(&format!(
                    "{}{}",
                    RED,
                    GeyserLocale::get_player_locale_string(
                        "geyser.commands.dump.collect_error",
                        &locale,
                        &[],
                    )
                ));
                tracing::error!("Failed to serialize dump: {}", e);
                return;
            }
        };

        if offline_dump {
            // Write to file
            source.send_message(&GeyserLocale::get_player_locale_string(
                "geyser.commands.dump.writing",
                &locale,
                &[],
            ));

            match Self::write_dump_to_file(&dump_data) {
                Ok(path) => {
                    source.send_message(&format!(
                        "{} {}{}",
                        GeyserLocale::get_player_locale_string(
                            "geyser.commands.dump.message",
                            &locale,
                            &[],
                        ),
                        DARK_AQUA,
                        path.display()
                    ));
                }
                Err(e) => {
                    source.send_message(&format!(
                        "{}{}",
                        RED,
                        GeyserLocale::get_player_locale_string(
                            "geyser.commands.dump.write_error",
                            &locale,
                            &[],
                        )
                    ));
                    tracing::error!("Failed to write dump file: {}", e);
                }
            }
        } else {
            // Upload to dump.geysermc.org
            source.send_message(&GeyserLocale::get_player_locale_string(
                "geyser.commands.dump.uploading",
                &locale,
                &[],
            ));

            // Spawn async upload task
            let is_console = source.is_console();
            let source_name = source.name();

            tokio::spawn(async move {
                match Self::upload_dump(&dump_data).await {
                    Ok(url) => {
                        // Log the result since we can't send back to source directly
                        tracing::info!(
                            "{} {}",
                            GeyserLocale::get_locale_string_log("geyser.commands.dump.message"),
                            url
                        );
                        if !is_console {
                            tracing::info!(
                                "{}",
                                GeyserLocale::get_locale_string_log_args(
                                    "geyser.commands.dump.created",
                                    &[&source_name, &url],
                                )
                            );
                        }
                    }
                    Err(e) => {
                        tracing::error!(
                            "{}: {}",
                            GeyserLocale::get_locale_string_log("geyser.commands.dump.upload_error_short"),
                            e
                        );
                    }
                }
            });
        }
    }
}
