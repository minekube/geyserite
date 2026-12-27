//! Ported from: org/geysermc/geyser/extension/GeyserExtensionManager.java
//! Ported from: org/geysermc/geyser/api/extension/ExtensionLoader.java
//! Ported from: org/geysermc/geyser/api/extension/ExtensionManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/extension/GeyserExtensionManager.java

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use geyserite_api::EventRegistrar;
use parking_lot::RwLock;

use super::load_order::load_order;
use super::{Extension, ExtensionDescription};
use crate::event::GeyserEventBus;
use crate::text::GeyserLocale;

pub struct GeyserExtensionManager {
    /// Where users put extensions for Java
    folder: PathBuf,
    extensions: RwLock<Vec<Arc<dyn Extension>>>,
}

impl GeyserExtensionManager {
    pub fn new(config_folder: &Path) -> Self {
        Self { folder: config_folder.join("extensions"), extensions: RwLock::default() }
    }

    /// Adds an extension. Only the ones that are there when Geyser starts are enabled.
    pub fn register(&self, extension: Arc<dyn Extension>) {
        let mut extensions = self.extensions.write();
        let description = extension.description();
        if extensions.iter().any(|known| known.description().id() == description.id()) {
            let duplicate = GeyserLocale::get_locale_string_log_args(
                "geyser.extensions.load.duplicate",
                &[description.name(), description.version()],
            );
            tracing::warn!("{duplicate}");
            return;
        }
        extensions.push(extension);
    }

    pub fn extensions(&self) -> Vec<Arc<dyn Extension>> {
        self.extensions.read().clone()
    }

    /// Enables what was added. An extension that fails is left out.
    pub(crate) fn init(&self, events: &GeyserEventBus) {
        tracing::info!("{}", GeyserLocale::get_locale_string_log("geyser.extensions.load.loading"));
        for name in java_extensions(&self.folder) {
            tracing::warn!("Cannot load extension {name}, as it is written for Java. Geyserite only runs extensions written for it.");
        }

        // An extension that is enabled may ask for the others, so the refused ones have to be gone
        let extensions = load_order(self.extensions());
        *self.extensions.write() = extensions.clone();
        let enabled: Vec<_> = extensions
            .into_iter()
            .filter(|extension| {
                let name = extension.description().name();
                let events = events.owned_by(extension.description().id());
                match extension.enable(&events) {
                    Ok(()) => {
                        tracing::info!(
                            "{}",
                            GeyserLocale::get_locale_string_log_args("geyser.extensions.enable.success", &[name])
                        );
                        true
                    }
                    Err(error) => {
                        events.unregister_all();
                        let failed =
                            GeyserLocale::get_locale_string_log_args("geyser.extensions.enable.failed", &[name]);
                        tracing::error!("{failed} {error:#}");
                        false
                    }
                }
            })
            .collect();
        let count = enabled.len().to_string();
        *self.extensions.write() = enabled;
        tracing::info!("{}", GeyserLocale::get_locale_string_log_args("geyser.extensions.load.done", &[&count]));
    }

    pub(crate) fn disable_extensions(&self, events: &GeyserEventBus) {
        for extension in self.extensions() {
            events.owned_by(extension.description().id()).unregister_all();
            extension.disable();
            let name = extension.description().name();
            tracing::info!(
                "{}",
                GeyserLocale::get_locale_string_log_args("geyser.extensions.disable.success", &[name])
            );
        }
    }
}

/// The names of the extensions for Java in a folder, which is created if there is none.
fn java_extensions(folder: &Path) -> Vec<String> {
    if let Err(error) = fs::create_dir_all(folder) {
        // Such as a read-only config folder in a container
        tracing::debug!("Cannot create the extensions folder: {error}");
    }
    let Ok(files) = fs::read_dir(folder) else { return Vec::new() };
    let mut names: Vec<String> = files
        .filter_map(|file| Some(file.ok()?.path()))
        .filter(|file| file.extension().is_some_and(|extension| extension == "jar"))
        .map(|file| {
            read_description(&file)
                .map(|description| format!("{} v{}", description.name(), description.version()))
                .unwrap_or_else(|| file.file_name().unwrap_or_default().to_string_lossy().into_owned())
        })
        .collect();
    names.sort();
    names
}

fn read_description(jar: &Path) -> Option<ExtensionDescription> {
    let mut yaml = String::new();
    zip::ZipArchive::new(File::open(jar).ok()?).ok()?.by_name("extension.yml").ok()?.read_to_string(&mut yaml).ok()?;
    ExtensionDescription::from_yaml_str(&yaml).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extension::description::ExtensionDescriptionBuilder;
    use crate::extension::Dependency;
    use geyserite_api::{EventBus, GeyserPreInitializeEvent};
    use std::io::Write;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct Test {
        description: ExtensionDescription,
        works: bool,
        disabled: AtomicBool,
    }

    impl Test {
        fn new(id: &str, works: bool) -> Arc<Self> {
            let description = ExtensionDescription::new(id, "1.0.0", id);
            Arc::new(Self { description, works, disabled: AtomicBool::new(false) })
        }
    }

    impl Extension for Test {
        fn description(&self) -> &ExtensionDescription {
            &self.description
        }

        fn enable(&self, events: &GeyserEventBus) -> anyhow::Result<()> {
            events.subscribe(|_: &mut GeyserPreInitializeEvent| ());
            anyhow::ensure!(self.works, "broken");
            Ok(())
        }

        fn disable(&self) {
            self.disabled.store(true, Ordering::Relaxed);
        }
    }

    #[test]
    fn enables_and_disables() {
        let folder = tempfile::tempdir().unwrap();
        let manager = GeyserExtensionManager::new(folder.path());
        let (good, bad) = (Test::new("good", true), Test::new("bad", false));
        manager.register(good.clone());
        manager.register(Test::new("good", true));
        manager.register(bad.clone());
        let events = GeyserEventBus::new();
        manager.init(&events);
        let owners = || -> Vec<String> {
            events.subscribers::<GeyserPreInitializeEvent>().iter().map(|it| it.owner().to_owned()).collect()
        };
        assert_eq!(owners(), ["good"]);

        let ids: Vec<String> =
            manager.extensions().iter().map(|extension| extension.description().id().to_owned()).collect();
        assert_eq!(ids, ["good"]);
        manager.disable_extensions(&events);
        assert!(owners().is_empty());
        assert!(good.disabled.load(Ordering::Relaxed) && !bad.disabled.load(Ordering::Relaxed));
    }

    /// Asks for all extensions when it is enabled
    struct Curious {
        manager: std::sync::Weak<GeyserExtensionManager>,
        description: ExtensionDescription,
        others: RwLock<Vec<String>>,
    }

    impl Extension for Curious {
        fn description(&self) -> &ExtensionDescription {
            &self.description
        }

        fn enable(&self, _: &GeyserEventBus) -> anyhow::Result<()> {
            let extensions = self.manager.upgrade().unwrap().extensions();
            *self.others.write() = extensions.iter().map(|it| it.description().id().to_owned()).collect();
            Ok(())
        }
    }

    #[test]
    fn refused_extensions_are_gone_before_the_first_is_enabled() {
        let folder = tempfile::tempdir().unwrap();
        let manager = Arc::new(GeyserExtensionManager::new(folder.path()));
        let curious = Arc::new(Curious {
            manager: Arc::downgrade(&manager),
            description: ExtensionDescription::new("curious", "1", "curious"),
            others: RwLock::default(),
        });
        let refused = ExtensionDescriptionBuilder::new().id("refused").version("1");
        let description = refused.dependency("missing", Dependency::default()).build().unwrap();
        manager.register(curious.clone());
        manager.register(Arc::new(Test { description, works: true, disabled: AtomicBool::new(false) }));
        manager.init(&GeyserEventBus::new());
        assert_eq!(*curious.others.read(), ["curious"]);
    }

    #[test]
    fn finds_extensions_for_java() {
        let folder = tempfile::tempdir().unwrap();
        let extensions = folder.path().join("extensions");
        assert!(java_extensions(&extensions).is_empty());

        let mut jar = zip::ZipWriter::new(File::create(extensions.join("a.jar")).unwrap());
        jar.start_file("extension.yml", zip::write::SimpleFileOptions::default()).unwrap();
        jar.write_all(b"id: hub\nname: Hub\nmain: org.example.Hub\napi: 2.9.0\nversion: 1.2\n").unwrap();
        jar.finish().unwrap();
        fs::write(extensions.join("broken.jar"), "no archive").unwrap();
        fs::write(extensions.join("notes.txt"), "").unwrap();
        assert_eq!(java_extensions(&extensions), ["Hub v1.2", "broken.jar"]);
    }
}
