//! Geyserite Standalone - CLI entry point
//!
//! Ported from: org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Result;
use clap::Parser;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

use geyserite_core::{Geyser, GeyserBootstrap};
use geyserite_core::command::CommandRegistry;
use geyserite_core::config::GeyserConfig;

mod allocator;
mod bootstrap;
mod geyser_standalone_logger;
mod profiling;

use bootstrap::StandaloneBootstrap;
use geyser_standalone_logger::GeyserStandaloneLogger;

/// Geyserite - Minecraft Bedrock to Java protocol translator
#[derive(Parser, Debug)]
#[command(name = "geyserite")]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Path to the configuration file
    #[arg(short, long, default_value = "config.yml")]
    config: PathBuf,

    /// Enable debug logging
    #[arg(short, long)]
    debug: bool,

    /// Override bedrock port
    #[arg(long)]
    bedrock_port: Option<u16>,

    /// Override remote server address
    #[arg(long)]
    remote_address: Option<String>,

    /// Override remote server port
    #[arg(long)]
    remote_port: Option<u16>,

    /// Test-only filename for a PII-free downstream lifecycle diagnostic artifact
    #[arg(long, value_name = "FILENAME")]
    downstream_lifecycle_diagnostic: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    if let Some(path) = diagnostic_filename_from_args(&args)? {
        geyserite_core::configure_downstream_lifecycle_diagnostic(path)?;
    }

    // Setup logging - respect RUST_LOG env var, fall back to --debug flag or INFO
    let log_level = if args.debug { Level::DEBUG } else { Level::INFO };
    let subscriber = FmtSubscriber::builder()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(log_level.as_str()))
        )
        .with_target(false)
        .with_thread_ids(false)
        .with_file(false)
        .with_line_number(false)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    // Print banner
    print_banner();

    info!("Starting Geyserite standalone...");
    info!("Config file: {}", args.config.display());

    // Load or create configuration
    let mut config = if args.config.exists() {
        info!("Loading configuration from {}", args.config.display());
        GeyserConfig::load_from_file(&args.config)?
    } else {
        info!("No config file found, using defaults");
        let config = GeyserConfig::default();
        // Save default config for user to edit
        config.save_to_file(&args.config)?;
        info!("Default configuration saved to {}", args.config.display());
        config
    };

    // Log auth_type for debugging
    info!("Auth type loaded: {:?}, requires Xbox auth: {}, validate_bedrock_login: {}",
        config.remote.auth_type,
        config.remote.auth_type.requires_xbox_auth(),
        config.advanced.bedrock.validate_bedrock_login,
    );
    // Apply CLI overrides
    if let Some(port) = args.bedrock_port {
        config.bedrock.address.set_port(port);
        info!("Bedrock port override: {}", port);
    }
    if let Some(addr) = args.remote_address {
        config.remote.address = addr;
        info!("Remote backend address override applied");
    }
    if let Some(port) = args.remote_port {
        config.remote.port = port;
        info!("Remote backend port override applied");
    }
    if args.debug {
        config.debug_mode = true;
    }

    let profiling_port = config.advanced.profiling_port;
    let debug_mode = config.debug_mode;

    // Create and initialize bootstrap
    let mut bootstrap = StandaloneBootstrap::new(config, args.config);

    // Initialize Geyser
    bootstrap.on_geyser_initialize().await?;
    bootstrap.on_geyser_enable().await?;

    // Start Geyser
    Geyser::instance().start().await?;

    info!("Geyserite is now running!");
    info!("Bedrock clients can connect to: {}", Geyser::instance().config().bedrock.address);
    info!("Java backend configured");

    let profiles = bootstrap.config_folder().join("profiles");
    let commands = CommandRegistry::new();
    commands.register(Arc::new(profiling::ProfileCommand::new(profiles.clone())));
    GeyserStandaloneLogger::new(debug_mode).start(commands)?;
    if profiling_port != 0 {
        profiling::serve(profiling_port, profiles).await?;
    }

    allocator::release_freed_memory();

    // Wait for shutdown signal
    tokio::signal::ctrl_c().await?;

    info!("Shutdown signal received");
    bootstrap.on_geyser_disable().await?;
    bootstrap.on_geyser_shutdown().await?;
    Geyser::instance().shutdown().await?;

    info!("Geyserite shutdown complete. Goodbye!");
    Ok(())
}

fn print_banner() {
    println!(r#"
   _____                          _ _
  / ____|                        (_) |
 | |  __  ___ _   _ ___  ___ _ __ _| |_ ___
 | | |_ |/ _ \ | | / __|/ _ \ '__| | __/ _ \
 | |__| |  __/ |_| \__ \  __/ |  | | ||  __/
  \_____|\___|\__, |___/\___|_|  |_|\__\___|
               __/ |
              |___/   Rust Edition v{}
"#, env!("CARGO_PKG_VERSION"));
}

/// Validate the CLI value before configuration so rejected input never initializes the global
/// diagnostic singleton.
fn diagnostic_filename_from_args(args: &Args) -> Result<Option<&Path>> {
    args.downstream_lifecycle_diagnostic
        .as_deref()
        .map(|path| {
            geyserite_core::validate_downstream_lifecycle_diagnostic_filename(path)?;
            Ok(path)
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_explicit_test_only_diagnostic_filename() {
        let args = Args::try_parse_from([
            "geyserite",
            "--downstream-lifecycle-diagnostic",
            "lifecycle.jsonl",
        ])
        .unwrap();
        assert_eq!(
            args.downstream_lifecycle_diagnostic,
            Some(PathBuf::from("lifecycle.jsonl"))
        );
    }

    #[test]
    fn rejects_a_cli_diagnostic_parent_component_before_configuration() {
        let args = Args::try_parse_from([
            "geyserite",
            "--downstream-lifecycle-diagnostic",
            "../lifecycle.jsonl",
        ])
        .unwrap();
        assert!(diagnostic_filename_from_args(&args).is_err());
    }
}
