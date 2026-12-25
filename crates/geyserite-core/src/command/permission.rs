//! Who may use which command, from permissions.yml and the extensions.
//!
//! Ported from: org/geysermc/geyser/command/standalone/StandaloneCloudCommandManager.java
//! Ported from: org/geysermc/geyser/command/standalone/PermissionConfiguration.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/standalone/StandaloneCloudCommandManager.java

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use geyserite_api::{CommandSource, PermissionChecker, TriState};
use parking_lot::RwLock;
use serde::Deserialize;

use crate::resources;

const FILE: &str = "permissions.yml";

pub(super) struct PermissionManager {
    checkers: Vec<Arc<dyn PermissionChecker>>,
    defaults: RwLock<Defaults>,
}

#[derive(Default)]
struct Defaults {
    allowed: HashSet<String>,
    denied: HashSet<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct PermissionConfiguration {
    default_permissions: Option<HashSet<String>>,
    default_denied_permissions: Option<HashSet<String>>,
}

impl PermissionManager {
    /// Reads permissions.yml, which is created if there is none.
    pub(super) fn load(config_folder: &Path, checkers: Vec<Arc<dyn PermissionChecker>>) -> Self {
        let defaults = read(&config_folder.join(FILE)).unwrap_or_else(|error| {
            tracing::error!("Failed to load permissions.yml - proceeding without it: {error}");
            PermissionConfiguration::default()
        });
        Self {
            checkers,
            defaults: RwLock::new(Defaults {
                allowed: defaults.default_permissions.unwrap_or_default(),
                denied: defaults.default_denied_permissions.unwrap_or_default(),
            }),
        }
    }

    /// Sets who has a permission by default. The last one to do so decides.
    pub(super) fn register(&self, permission: &str, default: TriState) {
        let Some(allowed) = default.to_bool() else { return };
        if permission.trim().is_empty() {
            return;
        }
        tracing::debug!("Registering permission {permission} with permission default {default:?}");
        let mut defaults = self.defaults.write();
        let Defaults { allowed: all, denied } = &mut *defaults;
        let (add, remove) = if allowed { (all, denied) } else { (denied, all) };
        remove.remove(permission);
        add.insert(permission.to_owned());
    }

    pub(super) fn has_permission(&self, source: &dyn CommandSource, permission: &str) -> bool {
        if source.is_console() || permission.trim().is_empty() {
            return true;
        }
        if let Some(result) =
            self.checkers.iter().find_map(|checker| checker.has_permission(source, permission).to_bool())
        {
            return result;
        }
        let defaults = self.defaults.read();
        !defaults.denied.contains(permission) && defaults.allowed.contains(permission)
    }
}

fn read(file: &Path) -> anyhow::Result<PermissionConfiguration> {
    if !file.exists() {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(file, resources::text(FILE))?;
    }
    // A file with nothing but comments has no value at all
    Ok(serde_yaml::from_str::<Option<_>>(&fs::read_to_string(file)?)?.unwrap_or_default())
}
