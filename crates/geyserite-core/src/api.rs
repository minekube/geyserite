//! What extensions can ask Geyser itself
//!
//! Ported from: org/geysermc/geyser/GeyserImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/c1372cfba/core/src/main/java/org/geysermc/geyser/GeyserImpl.java

use std::path::PathBuf;
use std::sync::Arc;

use geyserite_api::{
    BedrockListener, CommandSource, GeyserApi, GeyserConnection, MinecraftVersion, PlatformType, RemoteServer,
};
use uuid::Uuid;

use crate::geyser::Geyser;
use crate::network::protocol::{java_minecraft_version, java_protocol_version, SUPPORTED_PROTOCOLS};
use crate::session::SessionConnection;

impl GeyserApi for Geyser {
    fn connection_by_uuid(&self, uuid: Uuid) -> Option<Arc<dyn GeyserConnection>> {
        self.session_manager().get_session(&uuid).map(SessionConnection::shared)
    }

    fn connection_by_xuid(&self, xuid: &str) -> Option<Arc<dyn GeyserConnection>> {
        self.session_manager().session_by_xuid(xuid).map(SessionConnection::shared)
    }

    fn online_connections(&self) -> Vec<Arc<dyn GeyserConnection>> {
        self.session_manager().all_sessions().into_iter().map(SessionConnection::shared).collect()
    }

    fn online_connections_count(&self) -> usize {
        self.session_manager().size()
    }

    fn default_remote_server(&self) -> RemoteServer {
        self.config().remote.clone()
    }

    fn bedrock_listener(&self) -> BedrockListener {
        self.config().bedrock.clone()
    }

    fn config_directory(&self) -> PathBuf {
        self.config_folder().to_owned()
    }

    fn pack_directory(&self) -> PathBuf {
        self.config_folder().join("packs")
    }

    fn platform_type(&self) -> PlatformType {
        PlatformType::Standalone
    }

    fn supported_java_version(&self) -> MinecraftVersion {
        MinecraftVersion::new(java_protocol_version(), java_minecraft_version())
    }

    fn supported_bedrock_versions(&self) -> Vec<MinecraftVersion> {
        let versions = SUPPORTED_PROTOCOLS.iter().flat_map(|protocol| {
            protocol.minecraft_versions.iter().map(|version| MinecraftVersion::new(protocol.protocol, *version))
        });
        versions.collect()
    }

    fn console_command_source(&self) -> Arc<dyn CommandSource> {
        crate::command::console()
    }
}
