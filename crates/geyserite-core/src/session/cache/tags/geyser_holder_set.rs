//! A set of registry entries: a tag, or a list of ids and entries that are written into the list
//!
//! Ported from: org/geysermc/geyser/session/cache/tags/GeyserHolderSet.java

use geyserite_protocol_java::data::component::Holder;
use geyserite_protocol_java::data::NbtComponentSerializer;
use nbtx::Value;

use super::Tag;
use crate::registry::java::reader::Context;
use crate::registry::java::{JavaRegistryKey, JavaRegistryProvider};
use crate::util::minecraft_key::with_namespace;

#[derive(Debug, Clone, PartialEq)]
pub struct GeyserHolderSet<T: 'static> {
    registry: JavaRegistryKey<T>,
    entries: Entries<T>,
}

#[derive(Debug, Clone, PartialEq)]
enum Entries<T: 'static> {
    Tag(Tag<T>),
    Holders(Vec<Holder<T>>),
}

impl<T> GeyserHolderSet<T> {
    pub fn empty(registry: JavaRegistryKey<T>) -> Self {
        Self::of(registry, Vec::new())
    }

    pub fn of(registry: JavaRegistryKey<T>, holders: Vec<Holder<T>>) -> Self {
        Self { registry, entries: Entries::Holders(holders) }
    }

    pub fn of_tag(tag: Tag<T>) -> Self {
        Self { registry: tag.registry, entries: Entries::Tag(tag) }
    }

    pub fn is_empty(&self) -> bool {
        matches!(&self.entries, Entries::Holders(holders) if holders.is_empty())
    }

    /// Reads a set from NBT. Fails if it has a key that isn't in the registry or a broken entry.
    ///
    /// Ported from: `GeyserHolderSet.readHolderSet`
    pub fn read(
        registries: &JavaRegistryProvider,
        registry: JavaRegistryKey<T>,
        set: Option<&Value>,
    ) -> Result<Self, String> {
        let id = |key: &str| {
            let id = registries.registry(registry).id(key);
            id.map(Holder::RegistryId).ok_or_else(|| format!("{key} is not in {}", registry.name))
        };
        let elements = match set {
            None => return Ok(Self::empty(registry)),
            Some(Value::String(key)) => {
                return Ok(match key.strip_prefix('#') {
                    Some(tag) => {
                        Self::of_tag(Tag { registry, key: with_namespace(tag).into_owned().into() })
                    }
                    None if key.is_empty() => Self::empty(registry),
                    None => Self::of(registry, vec![id(key)?]),
                });
            }
            Some(Value::List(elements)) => elements.as_slice(),
            Some(element) => std::slice::from_ref(element),
        };
        let mut holders = Vec::with_capacity(elements.len());
        // A list can have both keys and entries
        for element in elements.iter().map(NbtComponentSerializer::unwrap_list_element) {
            holders.push(match (element, registry.inline_reader()) {
                (Value::String(key), _) => id(key)?,
                (data, Some(read)) => Holder::Custom(read(&Context { registries, key: None, data: Some(data) })?),
                (_, None) => {
                    tracing::warn!("Entries of {} have to be in the registry", registry.name);
                    return Ok(Self::empty(registry));
                }
            });
        }
        Ok(Self::of(registry, holders))
    }

    /// The ids of the set, without the entries that aren't in the registry
    ///
    /// Ported from: `GeyserHolderSet.resolveHolders`
    pub fn ids<'a>(&'a self, registries: &'a JavaRegistryProvider) -> impl Iterator<Item = i32> + 'a {
        let (tag, holders) = match &self.entries {
            Entries::Tag(tag) => (registries.raw_tag(tag), [].as_slice()),
            Entries::Holders(holders) => ([].as_slice(), holders.as_slice()),
        };
        tag.iter().copied().chain(holders.iter().filter_map(Holder::id))
    }

    /// Whether the entry of the registry is in the set
    pub fn contains(&self, registries: &JavaRegistryProvider, id: i32) -> bool {
        self.ids(registries).any(|it| it == id)
    }

    /// Ported from: `GeyserHolderSet.resolve`
    pub fn resolve<'a>(&'a self, registries: &'a JavaRegistryProvider) -> Vec<&'a T> {
        match &self.entries {
            Entries::Tag(tag) => registries.tag(tag).collect(),
            Entries::Holders(holders) => holders
                .iter()
                .filter_map(|holder| match holder {
                    Holder::RegistryId(id) => registries.registry(self.registry).get(*id),
                    Holder::Custom(entry) => Some(entry),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use geyserite_protocol_java::data::ResourceKey;

    use super::*;
    use crate::registry::java::JavaRegistries;
    use crate::session::cache::registry::JavaRegistryTagCache;
    use crate::util::nbt_map::Compound;

    fn text(text: &str) -> Value {
        Value::String(text.to_string())
    }

    fn compound(entries: &[(&str, Value)]) -> Value {
        Value::Compound(entries.iter().map(|(key, value)| (key.to_string(), value.clone())).collect())
    }

    fn registries() -> JavaRegistryProvider {
        let cache = JavaRegistryTagCache::default();
        let songs = ["13", "cat", "blocks"].map(|key| (key, None));
        cache.set_for_test(&[
            (JavaRegistries::JUKEBOX_SONG.name, &songs),
            (JavaRegistries::PAINTING_VARIANT.name, &[("pond", None)]),
        ]);
        let tags = HashMap::from([(ResourceKey::minecraft("old"), vec![2, 0])]);
        cache.load_tags(HashMap::from([(ResourceKey::parse(JavaRegistries::JUKEBOX_SONG.name), tags)]));
        cache.get()
    }

    #[test]
    fn a_set_is_a_tag_or_a_list_or_one_entry() {
        let registries = registries();
        let read = |set: Option<Value>| {
            let set = GeyserHolderSet::read(&registries, JavaRegistries::JUKEBOX_SONG, set.as_ref()).unwrap();
            let songs: Vec<_> = set.resolve(&registries).iter().map(|song| song.sound_event.clone().unwrap()).collect();
            (set.ids(&registries).collect::<Vec<_>>(), songs)
        };
        let song = |name: &str| format!("minecraft:music_disc.{name}");
        assert_eq!(read(None), (vec![], vec![]));
        assert_eq!(read(Some(text(""))), (vec![], vec![]));
        assert_eq!(read(Some(text("cat"))), (vec![1], vec![song("cat")]));
        assert_eq!(read(Some(text("#old"))), (vec![2, 0], vec![song("blocks"), song("13")]));
        assert_eq!(read(Some(text("#minecraft:unknown"))), (vec![], vec![]));

        let inline = compound(&[("sound_event", text("other:song"))]);
        assert_eq!(read(Some(inline.clone())), (vec![], vec!["other:song".to_string()]));
        // Lists of different types are wrapped in NBT
        let list = Value::List(vec![compound(&[("", text("minecraft:13"))]), inline]);
        assert_eq!(read(Some(list)), (vec![0], vec![song("13"), "other:song".to_string()]));
    }

    #[test]
    fn a_set_only_has_what_its_registry_allows() {
        let registries = registries();
        let read = |set| GeyserHolderSet::read(&registries, JavaRegistries::PAINTING_VARIANT, Some(&set));
        assert!(read(text("unknown")).is_err());
        assert!(read(Value::List(vec![text("pond"), text("unknown")])).is_err());
        assert!(!read(text("pond")).unwrap().is_empty());
        // The value of a painting depends on its key
        assert!(read(Value::List(vec![text("pond"), Value::Compound(Compound::new())])).unwrap().is_empty());
        assert!(read(text("pond")).unwrap().contains(&registries, 0));
        assert!(!read(text("pond")).unwrap().contains(&registries, 1));
    }
}
