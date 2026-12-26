//! Starts and reloads Geyser with Floodgate keys that can and cannot be read. It is on its own
//! because there is only one Geyser in a process.

use std::path::PathBuf;
use std::sync::Arc;

use geyserite_core::config::{ConfigLoader, GeyserConfig};
use geyserite_core::network::health;
use geyserite_core::{Geyser, GeyserBootstrap};

struct Folder(PathBuf);

impl GeyserBootstrap for Folder {
    fn config_folder(&self) -> PathBuf {
        self.0.clone()
    }

    fn load_config(&self) -> anyhow::Result<GeyserConfig> {
        Ok(ConfigLoader::new(self.0.join("config.yml")).load()?)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn players_can_join_whatever_is_wrong_with_the_key() {
    // Nothing is downloaded
    for proxy in ["HTTPS_PROXY", "HTTP_PROXY"] {
        std::env::set_var(proxy, "http://127.0.0.1:9");
    }
    let folder = tempfile::tempdir().unwrap();
    let log = folder.path().join("test.log");
    let writer = Arc::new(std::fs::File::create(&log).unwrap());
    tracing_subscriber::fmt().with_ansi(false).with_writer(writer).init();
    let bad_keys = || std::fs::read_to_string(&log).unwrap().matches("Error while reading Floodgate key file").count();

    let key = folder.path().join("key.pem");
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    std::fs::write(
        folder.path().join("config.yml"),
        format!(
            "bedrock: {{ address: 127.0.0.1, port: {port}, signaling: {{ stun-discovery: false }} }}\n\
             java: {{ address: 127.0.0.1, port: 9, auth-type: floodgate }}\n\
             notify-on-new-bedrock-update: false\n\
             advanced: {{ bedrock: {{ validate-bedrock-login: false }} }}\nconfig-version: 12\n"
        ),
    )
    .unwrap();
    let bootstrap = Folder(folder.path().to_owned());
    let config = bootstrap.load_config().unwrap();
    let geyser = Geyser::load(Box::new(bootstrap), config);

    // There is none
    geyser.start().await.unwrap();
    assert!(geyser.is_started() && geyser.floodgate_cipher().is_none());
    assert_eq!(bad_keys(), 1);
    health::check(folder.path()).unwrap();

    std::fs::write(&key, [7; 16]).unwrap();
    geyser.reload().await.unwrap();
    let good = geyser.floodgate_cipher().unwrap();
    assert_eq!(bad_keys(), 1);

    // Who was online can come back, with the key from before
    std::fs::write(&key, "broken").unwrap();
    geyser.reload().await.unwrap();
    assert!(geyser.is_started() && !geyser.is_shutting_down());
    assert!(Arc::ptr_eq(&good, &geyser.floodgate_cipher().unwrap()));
    assert_eq!(bad_keys(), 2);
    health::check(folder.path()).unwrap();

    geyser.shutdown().await;
    assert!(health::check(folder.path()).is_err());
}
