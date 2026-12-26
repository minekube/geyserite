//! Finds out which player heads are custom blocks for Bedrock
//!
//! Ported from: org/geysermc/geyser/registry/populator/CustomSkullRegistryPopulator.java

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use geyserite_api::event::lifecycle::{GeyserDefineCustomSkullsEvent, SkullTextureType};
use geyserite_api::EventBus;
use uuid::Uuid;

use crate::config::GeyserCustomSkullConfiguration;
use crate::geyser::Geyser;
use crate::pack::skull_resource_pack_manager::cache_skull_skin;
use crate::privacy::runtime_detail;
use crate::registry::custom_types::CustomSkull;
use crate::registry::mappings::mappings_config_reader::MappingsConfigReader;
use crate::registry::mappings::MappingsType;
use crate::registry::BlockRegistries;
use crate::skin::provider::{request_textures_from_username, request_textures_from_uuid};
use crate::skin::Textures;

const MIGRATED_FILE: &str = "migrated-custom-skulls.json";

/// Has to be done before the blocks and the resource packs are loaded.
///
/// Ported from: `CustomSkullRegistryPopulator.populate`
pub async fn populate(geyser: &Geyser) {
    if !geyser.config().gameplay.enable_custom_content {
        return;
    }
    let folder = geyser.config_folder();
    let mappings = folder.join("custom_mappings");
    migrate_legacy_config(&folder.join("custom-skulls.yml"), &mappings);

    let mut event = GeyserDefineCustomSkullsEvent::default();
    register_mappings(&mut event, &mappings);
    geyser.event_bus().fire(&mut event);

    let mut skulls = HashMap::new();
    for skin_hash in skin_hashes(&event).await {
        match define_skull(&skin_hash, folder).await {
            Ok(skull) => _ = skulls.insert(skin_hash, Arc::new(skull)),
            Err(error) => tracing::error!(
                "The skull texture {skin_hash} will not be added as a custom block: {error}"
            ),
        }
    }
    if !skulls.is_empty() {
        tracing::info!("Registered {} custom skulls as custom blocks.", skulls.len());
    }
    BlockRegistries::custom_skulls().set_data(skulls);
}

fn register_mappings(event: &mut GeyserDefineCustomSkullsEvent, folder: &Path) {
    MappingsConfigReader::load_custom_mappings_from_directory(
        &MappingsType::skulls(),
        folder,
        &mut |texture_type, textures| {
            for texture in textures {
                if !event.register(texture.clone(), texture_type) {
                    tracing::warn!(
                        "Not adding the {texture_type:?} {} of a skull twice!",
                        runtime_detail(&texture)
                    );
                }
            }
            Ok(())
        },
    );
}

/// The skins of everything that was registered. Names and UUIDs have to be looked up for it.
async fn skin_hashes(event: &GeyserDefineCustomSkullsEvent) -> Vec<String> {
    let mut hashes: Vec<_> =
        event.textures(SkullTextureType::SkinHash).map(str::to_string).collect();
    let mut profiles = Vec::new();
    for username in event.textures(SkullTextureType::Username) {
        profiles.push((username, request_textures_from_username(username).await));
    }
    for text in event.textures(SkullTextureType::Uuid) {
        let textures = match text.parse::<Uuid>() {
            Ok(uuid) => request_textures_from_uuid(uuid).await,
            Err(_) => None,
        };
        profiles.push((text, textures));
    }
    for profile in event.textures(SkullTextureType::Profile) {
        profiles.push((profile, Some(profile.to_string())));
    }
    for (texture, profile) in profiles {
        let hash = profile.ok_or("its textures can't be requested".to_string());
        match hash.and_then(|profile| skin_hash(&profile)) {
            Ok(hash) => hashes.push(hash),
            Err(error) => tracing::warn!(
                "The skull {} will not be added as a custom block: {error}",
                runtime_detail(texture)
            ),
        }
    }
    hashes
}

/// Ported from: `CustomSkullRegistryPopulator.loadHashFromJson`
fn skin_hash(profile: &str) -> Result<String, String> {
    let textures = Textures::parse_from_mappings(profile)?.only_from_mojang()?;
    Ok(textures.skin.ok_or("the profile contains no skin")?.hash().to_string())
}

async fn define_skull(skin_hash: &str, folder: &Path) -> Result<CustomSkull, String> {
    if skin_hash.is_empty() || !skin_hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("the hash of a skin only consists of 0-9 and a-f".to_string());
    }
    cache_skull_skin(folder, skin_hash).await?;
    CustomSkull::new(skin_hash)
}

/// Ported from: `CustomSkullRegistryPopulator.tryMigrateLegacyConfigToMappingsFile`
fn migrate_legacy_config(file: &Path, mappings_folder: &Path) {
    let Ok(content) = std::fs::read_to_string(file) else { return };
    let config = match serde_yaml::from_str::<Option<GeyserCustomSkullConfiguration>>(&content) {
        Ok(config) => config.unwrap_or_default(),
        Err(error) => {
            tracing::error!("Failed to read the legacy custom-skulls.yml file: {error}");
            return;
        }
    };

    if config.is_empty() {
        tracing::info!("Not migrating legacy custom-skulls.yml file because it was empty");
    } else {
        let destination = mappings_folder.join(MIGRATED_FILE);
        if destination.exists() {
            tracing::warn!(
                "Not migrating legacy custom-skulls.yml file because the destination \
                 (\"custom_mappings/{MIGRATED_FILE}\") already exists!"
            );
            return;
        }
        tracing::info!(
            "Migrating legacy custom-skulls.yml file to \"custom_mappings/{MIGRATED_FILE}\"..."
        );
        let mappings = serde_json::json!({
            "format_version": 1,
            "skulls": {
                "username": config.player_usernames,
                "uuid": config.player_uuids,
                "profile": config.player_profiles,
                "skin_hash": config.skin_hashes,
            },
        });
        let written = std::fs::create_dir_all(mappings_folder)
            .and_then(|()| std::fs::write(&destination, format!("{mappings:#}")));
        if let Err(error) = written {
            tracing::error!("Failed to migrate legacy custom-skulls.yml file: {error}");
            return;
        }
    }
    if let Err(error) = std::fs::remove_file(file) {
        tracing::error!("Failed to delete legacy custom-skulls.yml file: {error}");
    }
}

#[cfg(test)]
mod tests {
    use base64::Engine;

    use super::*;
    use crate::skin::web::testing::{answer, textures_property};

    fn mappings_of(folder: &Path) -> GeyserDefineCustomSkullsEvent {
        let mut event = GeyserDefineCustomSkullsEvent::default();
        register_mappings(&mut event, folder);
        event
    }

    #[test]
    fn the_legacy_config_becomes_mappings() {
        let folder = tempfile::tempdir().unwrap();
        let config = folder.path().join("custom-skulls.yml");
        let mappings = folder.path().join("custom_mappings");
        std::fs::write(&config, "player-usernames:\n  - Alex\nplayer-uuids:\nskin-hashes: [ab]\n")
            .unwrap();

        migrate_legacy_config(&config, &mappings);
        assert!(!config.exists());
        let event = mappings_of(&mappings);
        assert_eq!(event.textures(SkullTextureType::Username).collect::<Vec<_>>(), ["Alex"]);
        assert_eq!(event.textures(SkullTextureType::SkinHash).collect::<Vec<_>>(), ["ab"]);
        assert_eq!(event.textures(SkullTextureType::Uuid).count(), 0);

        // What is there already is kept
        std::fs::write(&config, "skin-hashes: [cd]").unwrap();
        migrate_legacy_config(&config, &mappings);
        assert!(config.exists());
        assert_eq!(mappings_of(&mappings).textures(SkullTextureType::SkinHash).count(), 1);
    }

    #[test]
    fn an_empty_legacy_config_is_deleted() {
        let folder = tempfile::tempdir().unwrap();
        let config = folder.path().join("custom-skulls.yml");
        std::fs::write(&config, "# player-usernames:\n#  - Alex\n").unwrap();
        migrate_legacy_config(&config, &folder.path().join("custom_mappings"));
        assert!(!config.exists());
        assert!(!folder.path().join("custom_mappings").exists());
    }

    #[tokio::test]
    async fn every_type_of_texture_becomes_the_hash_of_a_skin() {
        let id = "8b8d8e8f275947c6acb55827de8a72b8";
        answer(
            "https://api.mojang.com/users/profiles/minecraft/SkullOwner",
            format!(r#"{{"name":"SkullOwner","id":"{id}"}}"#),
        );
        answer(
            &format!("https://sessionserver.mojang.com/session/minecraft/profile/{id}"),
            format!(r#"{{"properties":[{{"value":"{}"}}]}}"#, textures_property("ab12")),
        );
        let mut event = GeyserDefineCustomSkullsEvent::default();
        event.register("SkullOwner".to_string(), SkullTextureType::Username);
        event.register("not a uuid".to_string(), SkullTextureType::Uuid);
        event.register(textures_property("cd34"), SkullTextureType::Profile);
        event.register("not base64!".to_string(), SkullTextureType::Profile);
        // The ids of other tools have dashes, which Java refuses in the profile of a player only
        let json = r#"{"profileId":"069a79f4-44e9-4726-a5be-fca90e38aaf5","textures":{"SKIN":{"url":"http://textures.minecraft.net/texture/ab34"}}}"#;
        event.register(base64::engine::general_purpose::STANDARD.encode(json), SkullTextureType::Profile);
        event.register("ef56".to_string(), SkullTextureType::SkinHash);
        assert_eq!(skin_hashes(&event).await, ["ef56", "ab12", "cd34", "ab34"]);
    }

    #[tokio::test]
    async fn only_hashes_are_used_as_file_names() {
        let folder = tempfile::tempdir().unwrap();
        for hash in ["", "../ab", "xyz"] {
            assert!(define_skull(hash, folder.path()).await.is_err());
        }
    }
}
