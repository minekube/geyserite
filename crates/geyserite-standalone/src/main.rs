//! Geyserite Standalone - CLI entry point
//!
//! Ported from: org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java

use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

use geyserite_core::{Geyser, GeyserBootstrap};
use geyserite_core::config::GeyserConfig;

mod bootstrap;
mod geyser_standalone_logger;

use bootstrap::StandaloneBootstrap;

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
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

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
    // Debug: also log what was in the raw YAML
    let raw_yaml = std::fs::read_to_string(&args.config).unwrap_or_default();
    if let Some(line) = raw_yaml.lines().find(|l| l.contains("auth-type")) {
        info!("Raw config auth-type line: '{}'", line.trim());
    }

    // Apply CLI overrides
    if let Some(port) = args.bedrock_port {
        config.bedrock.address.set_port(port);
        info!("Bedrock port override: {}", port);
    }
    if let Some(addr) = args.remote_address {
        config.remote.address = addr.clone();
        info!("Remote address override: {}", addr);
    }
    if let Some(port) = args.remote_port {
        config.remote.port = port;
        info!("Remote port override: {}", port);
    }
    if args.debug {
        config.debug_mode = true;
    }

    // Create and initialize bootstrap
    let mut bootstrap = StandaloneBootstrap::new(config, args.config);

    // Initialize Geyser
    bootstrap.on_geyser_initialize().await?;
    bootstrap.on_geyser_enable().await?;

    // Start Geyser
    Geyser::instance().start().await?;

    info!("Geyserite is now running!");
    info!("Bedrock clients can connect to: {}", Geyser::instance().config().bedrock.address);
    info!("Proxying to Java server: {}:{}",
        Geyser::instance().config().remote.address,
        Geyser::instance().config().remote.port
    );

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
