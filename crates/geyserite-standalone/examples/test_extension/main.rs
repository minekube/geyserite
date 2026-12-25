//! Geyser with an extension for trying out the API with a real client.
//!
//! ```sh
//! cargo run --release -p geyserite-standalone --example test_extension -- path/to/config.yml
//! ```
//!
//! Then join and type `/exttest <case>`. The commands complete themselves, and `/exttest help` lists
//! them. Extensions are written in Rust and are a part of the program that starts Geyser: it
//! registers them before the start, and their `enable` subscribes to events.

mod extension;

use std::path::PathBuf;
use std::sync::Arc;

use geyserite_core::config::{ConfigLoader, GeyserConfig};
use geyserite_core::text::GeyserLocale;
use geyserite_core::{Geyser, GeyserBootstrap};

use extension::TestExtension;

struct Bootstrap {
    config: PathBuf,
}

impl GeyserBootstrap for Bootstrap {
    fn config_folder(&self) -> PathBuf {
        self.config.parent().map(PathBuf::from).unwrap_or_default()
    }

    fn load_config(&self) -> anyhow::Result<GeyserConfig> {
        Ok(ConfigLoader::new(&self.config).load()?)
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_max_level(tracing::Level::INFO).init();
    let config = std::env::args_os().nth(1).map_or_else(|| PathBuf::from("config.yml"), PathBuf::from);
    let bootstrap = Bootstrap { config };
    let folder = bootstrap.config_folder();
    GeyserLocale::init(&folder.join("languages"), Some(&folder));

    let config = bootstrap.load_config()?;
    let geyser = Geyser::load(Box::new(bootstrap), config);
    geyser.extension_manager().register(Arc::new(TestExtension::default()));
    geyser.start().await?;
    tokio::signal::ctrl_c().await?;
    geyser.shutdown().await;
    Ok(())
}
