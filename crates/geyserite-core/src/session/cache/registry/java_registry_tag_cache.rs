//! The registries and tags that a server sent to a session
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/JavaRegistryTagCache.java
//! Ported from: org/geysermc/geyser/session/cache/registry/RegistryCache.java

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use geyserite_protocol_java::data::ResourceKey;
use geyserite_protocol_java::packets::clientbound::RegistryEntry;
use parking_lot::RwLock;

use super::received::{Fingerprint, Received};
use super::tag_cache::{TagCache, Tags};
use super::RegistryDefaults;
use crate::level::bedrock_dimension::bedrock_nether_id;
use crate::registry::java::{JavaRegistries, JavaRegistryProvider, NetworkedRegistries};
use crate::util::interner::{Interned, Interner};

/// All players of a server have the same registries and tags, and most servers have the same ones
static REGISTRIES: LazyLock<Interner<ReadRegistries>> = LazyLock::new(Interner::default);
static TAGS: LazyLock<Interner<TagCache>> = LazyLock::new(Interner::default);

/// The id and the data of an entry
#[cfg(test)]
type TestEntry<'a> = (&'a str, Option<nbtx::Value>);

#[derive(Debug)]
struct ReadRegistries {
    key: RegistriesKey,
    registries: Arc<NetworkedRegistries>,
}

/// What registries were read from. The table only knows them by a short hash, so this is compared: a
/// server must not be able to change the registries of another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct RegistriesKey {
    received: Fingerprint,
    /// The dimensions have the id of the nether for Bedrock, which the config can change
    nether: i32,
}

#[derive(Debug, Default)]
pub struct JavaRegistryTagCache(RwLock<State>);

#[derive(Debug, Default)]
struct State {
    registries: JavaRegistryProvider,
    /// The registries that the server has sent since the configuration started
    received: Received,
    /// Lets others with the same registries find those of this player. It stays until there are new ones, as
    /// most servers send the same again.
    read: Option<Interned<ReadRegistries>>,
}

impl JavaRegistryTagCache {
    /// Everything as it is now. What the server sends later doesn't change it.
    pub fn get(&self) -> JavaRegistryProvider {
        self.0.read().registries.clone()
    }

    /// Forgets all registries when a configuration starts. The tags stay until the server sends
    /// new ones.
    pub fn clear(&self) {
        let mut state = self.0.write();
        let nothing = JavaRegistryProvider::default();
        state.registries = state.registries.with_networked(nothing.networked().clone());
        state.received = Received::default();
    }

    /// Keeps entries until the server has sent all registries
    ///
    /// Ported from: `RegistryCache.load`
    pub fn load_registry_data(&self, registry: String, entries: Vec<RegistryEntry>) {
        if JavaRegistries::NETWORKED.contains(&registry.as_str()) {
            self.0.write().received.add(registry, entries);
        } else {
            tracing::debug!("Ignoring registry of type {registry}");
        }
    }

    pub fn load_tags(&self, tags: HashMap<ResourceKey, Tags>) {
        let tags = TAGS.intern(TagCache::new(tags));
        let mut state = self.0.write();
        state.registries = state.registries.with_tags(tags);
    }

    /// Reads all registries. They can mention each other, so this has to wait for the last one.
    ///
    /// Ported from: `RegistryCache.parseAndBind`
    pub fn freeze(&self) {
        let mut state = self.0.write();
        if state.received.is_empty() {
            return;
        }
        let received = std::mem::take(&mut state.received);
        let key = RegistriesKey { received: received.fingerprint(), nether: bedrock_nether_id() };
        let read = REGISTRIES.find(&key, |known| known.key == key).unwrap_or_else(|| {
            let read = ReadRegistries { key, registries: read(&received) };
            REGISTRIES.share(&key, read, |known, _| known.key == key)
        });
        state.registries = state.registries.with_networked(read.registries.clone());
        state.read = Some(read);
    }

    /// Replaces the registries by those with these entries. An entry without data has the one of
    /// Java.
    #[cfg(test)]
    pub fn set_for_test(&self, registries: &[(&str, &[TestEntry])]) {
        self.clear();
        for (registry, entries) in registries {
            let entry = |(id, data): &TestEntry| RegistryEntry { id: id.to_string(), data: data.clone() };
            self.load_registry_data(registry.to_string(), entries.iter().map(entry).collect());
        }
        self.freeze();
    }
}

fn read(received: &Received) -> Arc<NetworkedRegistries> {
    let mut networked = NetworkedRegistries::default();
    for (registry, entries) in received.registries() {
        networked.register(registry, entries);
    }
    // An entry can't ask for a tag, it only keeps the name of one
    let registries = JavaRegistryProvider::default().with_networked(Arc::new(networked));
    let defaults = LazyLock::new(RegistryDefaults::read as fn() -> RegistryDefaults);
    for (registry, entries) in received.registries() {
        NetworkedRegistries::bind(&registries, registry, entries, &defaults);
    }
    registries.networked().clone()
}

#[cfg(test)]
mod tests {
    use nbtx::Value;

    use super::*;
    use crate::session::cache::tags::{BannerPatternTag, BlockTag, DialogTag, EnchantmentTag, ItemTag, Tag};
    use crate::util::nbt_map::Compound;

    const WOLF: &str = JavaRegistries::WOLF_VARIANT.name;

    fn entry(id: &str, data: Option<Value>) -> RegistryEntry {
        RegistryEntry { id: id.to_string(), data }
    }

    fn compound(entries: &[(&str, Value)]) -> Value {
        Value::Compound(entries.iter().map(|(key, value)| (key.to_string(), value.clone())).collect())
    }

    #[test]
    fn registries_exist_once_the_last_one_is_there() {
        let cache = JavaRegistryTagCache::default();
        let before = cache.get();
        cache.load_registry_data(WOLF.to_string(), vec![entry("minecraft:woods", None)]);
        cache.load_registry_data("other:registry".to_string(), vec![entry("other:entry", None)]);
        // The rest of the same registry
        cache.load_registry_data(WOLF.to_string(), vec![entry("minecraft:pale", None), entry("other:blue", None)]);
        assert!(cache.get().keys(WOLF).unwrap().is_empty());
        cache.freeze();

        let registries = cache.get();
        let wolves = registries.registry(JavaRegistries::WOLF_VARIANT);
        assert_eq!(wolves.keys().collect::<Vec<_>>(), ["minecraft:woods", "minecraft:pale", "other:blue"]);
        assert_eq!((wolves.get(0), wolves.get(1)), (Some(&8), Some(&0)));
        assert!(registries.keys("other:registry").is_none());
        // Nobody sees a change in what they already have
        assert!(before.keys(WOLF).unwrap().is_empty());

        // Without new registries, the old ones stay
        cache.freeze();
        assert_eq!(cache.get().keys(WOLF).unwrap().len(), 3);
        cache.clear();
        assert!(cache.get().keys(WOLF).unwrap().is_empty());
    }

    #[test]
    fn a_registry_can_name_entries_of_one_that_comes_later() {
        let song = |sound: &str| {
            compound(&[
                ("sound_event", Value::String(sound.to_string())),
                ("description", Value::String("A song".to_string())),
            ])
        };
        let exclusive = |key: &str| {
            compound(&[
                ("description", Value::String("Own".to_string())),
                ("exclusive_set", Value::String(key.to_string())),
            ])
        };
        let cache = JavaRegistryTagCache::default();
        cache.set_for_test(&[
            (
                JavaRegistries::ENCHANTMENT.name,
                &[
                    ("own:first", Some(exclusive("own:second"))),
                    ("own:broken", Some(exclusive("own:none"))),
                    ("own:second", Some(exclusive(""))),
                ],
            ),
            (JavaRegistries::JUKEBOX_SONG.name, &[("own:song", Some(song("own:sound")))]),
        ]);
        let registries = cache.get();
        let enchantments = registries.registry(JavaRegistries::ENCHANTMENT);
        let first = enchantments.get_by_key("own:first").unwrap();
        assert_eq!(first.exclusive_set.ids(&registries).collect::<Vec<_>>(), [2]);
        // Only the broken entry is missing, all others keep their ID
        assert!(enchantments.get(1).is_none());
        assert_eq!((enchantments.key(1), enchantments.id("own:second")), (Some("own:broken"), Some(2)));
        assert_eq!(
            registries.registry(JavaRegistries::JUKEBOX_SONG).get(0).unwrap().sound_event.as_deref(),
            Some("own:sound")
        );
    }

    #[test]
    fn an_entry_without_data_that_java_does_not_know_has_no_value() {
        let cache = JavaRegistryTagCache::default();
        let songs = [("own:song", None), ("cat", None), ("own:empty", Some(Value::Compound(Compound::new())))];
        cache.set_for_test(&[(JavaRegistries::JUKEBOX_SONG.name, &songs)]);
        let registries = cache.get();
        let songs = registries.registry(JavaRegistries::JUKEBOX_SONG);
        assert_eq!(songs.len(), 3);
        assert_eq!(songs.entries().map(|(id, ..)| id).next(), Some(1));
    }

    #[test]
    fn tags_stay_until_the_server_sends_new_ones() {
        let cache = JavaRegistryTagCache::default();
        let tags = |registry: &str, tag: &str, ids: Vec<i32>| {
            (ResourceKey::parse(registry), HashMap::from([(ResourceKey::parse(tag), ids)]))
        };
        cache.load_tags(HashMap::from([
            tags("block", "climbable", vec![7, 3]),
            // Recipes compare the items with those of a Bedrock tag, so they are sorted
            tags("item", "planks", vec![7, 3]),
            tags("own:registry", "planks", vec![1]),
        ]));
        cache.clear();
        cache.freeze();
        let registries = cache.get();
        assert_eq!(registries.raw_tag(&BlockTag::CLIMBABLE), [7, 3]);
        assert_eq!(registries.raw_tag(&ItemTag::PLANKS), [3, 7]);
        assert!(registries.is(&ItemTag::PLANKS, 7) && !registries.is(&ItemTag::PLANKS, 1));
        assert!(registries.raw_tag(&ItemTag::WOOL).is_empty());
        let climbable: Vec<_> = registries.tag(&BlockTag::CLIMBABLE).map(|block| block.registry_id()).collect();
        assert_eq!(climbable, [7, 3]);

        cache.load_tags(HashMap::new());
        assert!(cache.get().raw_tag(&ItemTag::PLANKS).is_empty());
    }

    /// What a vanilla server sends: `networkCodec.nbt` and `networkTags.nbt` of MCProtocolLib
    ///
    /// Also gives the names of the tags, because some are empty
    fn vanilla() -> (JavaRegistryProvider, Vec<(String, Vec<String>)>) {
        crate::registry::Registries::load();
        let cache = JavaRegistryTagCache::default();
        let defaults = RegistryDefaults::read();
        for registry in JavaRegistries::NETWORKED {
            let entries = defaults.keys(registry).map(|key| entry(key, None)).collect();
            cache.load_registry_data(registry.to_string(), entries);
        }
        cache.freeze();
        let bytes = include_bytes!("../../../../resources/networkTags.nbt");
        let tags = nbtx::from_be_bytes(&mut flate2::read::GzDecoder::new(&bytes[..])).unwrap();
        let Value::Compound(registries) = tags else { panic!("no registries") };
        let tags = registries.into_iter().map(|(registry, tags)| {
            let Value::Compound(tags) = tags else { panic!("no tags in {registry}") };
            let tags = tags.into_iter().map(|(tag, ids)| match ids {
                Value::IntArray(ids) => (ResourceKey::parse(&tag), ids),
                ids => panic!("{tag} is {ids:?}"),
            });
            (ResourceKey::parse(&registry), tags.collect())
        });
        let tags: HashMap<_, Tags> = tags.collect();
        let names = |tags: &Tags| tags.keys().map(ResourceKey::to_string).collect();
        let names = tags.iter().map(|(registry, tags)| (registry.to_string(), names(tags))).collect();
        cache.load_tags(tags);
        (cache.get(), names)
    }

    #[test]
    fn everything_of_a_vanilla_server_can_be_read() {
        let (registries, _) = vanilla();
        macro_rules! check {
            ($($registry:ident)*) => {$(
                let registry = registries.registry(JavaRegistries::$registry);
                assert!(!registry.is_empty(), stringify!($registry));
                assert_eq!(registry.entries().count(), registry.len(), stringify!($registry));
            )*};
        }
        check!(CHAT_TYPE DIMENSION_TYPE BIOME ENCHANTMENT BANNER_PATTERN INSTRUMENT JUKEBOX_SONG PAINTING_VARIANT
            TRIM_MATERIAL TRIM_PATTERN DAMAGE_TYPE DIALOG WORLD_CLOCK DECORATED_POT_PATTERN BLOCK_TRANSFORMER
            CAT_VARIANT FROG_VARIANT WOLF_VARIANT PIG_VARIANT COW_VARIANT CHICKEN_VARIANT ZOMBIE_NAUTILUS_VARIANT);
    }

    #[test]
    fn the_tags_we_ask_for_exist() {
        let (registries, known) = vanilla();
        fn missing<T>(known: &[(String, Vec<String>)], tags: &'static [Tag<T>]) -> Vec<&'static str> {
            let is_known = |tag: &&Tag<T>| {
                let (_, names) = known.iter().find(|(registry, _)| registry == tag.registry.name).unwrap();
                names.iter().any(|name| *name == tag.key)
            };
            tags.iter().filter(|tag| !is_known(tag)).map(|tag| &*tag.key).collect()
        }
        // Geyser has two tags that the vanilla data of MCProtocolLib doesn't have
        let only_geyser = ["minecraft:consumable_does_not_teleport_to", "minecraft:drop_down"];
        let mut blocks = missing(&known, BlockTag::ALL);
        blocks.sort_unstable();
        assert_eq!(blocks, only_geyser);
        assert!(missing(&known, ItemTag::ALL).is_empty());
        assert!(missing(&known, EnchantmentTag::ALL).is_empty());
        assert!(missing(&known, BannerPatternTag::ALL).is_empty());
        assert!(missing(&known, DialogTag::ALL).is_empty());

        let bundle = registries.registry(JavaRegistries::ITEM).id("bundle").unwrap();
        assert!(registries.is(&ItemTag::BUNDLES, bundle));
    }

    #[test]
    fn players_of_the_same_server_share_what_it_sent() {
        let join = |song: &str, tag: Vec<i32>| {
            let cache = JavaRegistryTagCache::default();
            let song = compound(&[
                ("sound_event", Value::String(song.to_string())),
                ("description", Value::String("A song".to_string())),
            ]);
            cache.set_for_test(&[(JavaRegistries::JUKEBOX_SONG.name, &[("own:shared", Some(song))])]);
            cache.load_tags(HashMap::from([(
                ResourceKey::parse("item"),
                HashMap::from([(ResourceKey::parse("planks"), tag)]),
            )]));
            cache
        };
        let (one, same, other) = (join("own:one", vec![9, 8]), join("own:one", vec![8, 9]), join("own:other", vec![9]));
        assert!(Arc::ptr_eq(one.get().networked(), same.get().networked()));
        assert!(std::ptr::eq(one.get().raw_tag(&ItemTag::PLANKS), same.get().raw_tag(&ItemTag::PLANKS)));
        let sound = |cache: &JavaRegistryTagCache| {
            cache.get().registry(JavaRegistries::JUKEBOX_SONG).get(0).unwrap().sound_event.clone()
        };
        assert_eq!((sound(&one).as_deref(), sound(&other).as_deref()), (Some("own:one"), Some("own:other")));

        // What one player gets later is not for the others
        one.load_tags(HashMap::new());
        one.clear();
        assert_eq!(same.get().raw_tag(&ItemTag::PLANKS), [8, 9]);
        assert_eq!(sound(&same).as_deref(), Some("own:one"));
        assert_eq!(other.get().raw_tag(&ItemTag::PLANKS), [9]);
    }

    /// The config can be loaded again with another workaround for the roof of the nether
    #[test]
    fn registries_with_another_nether_are_not_the_same() {
        let nether = [("minecraft:the_nether", None)];
        let entries = || nether.iter().map(|(id, data)| entry(id, data.clone())).collect();
        let mut received = Received::default();
        received.add(JavaRegistries::DIMENSION_TYPE.name.to_string(), entries());
        // Of a player who joined before
        let key = RegistriesKey { received: received.fingerprint(), nether: bedrock_nether_id() + 1 };
        let read = ReadRegistries { key, registries: Arc::default() };
        let earlier = REGISTRIES.share(&key, read, |known, _| known.key == key);

        let cache = JavaRegistryTagCache::default();
        cache.load_registry_data(JavaRegistries::DIMENSION_TYPE.name.to_string(), entries());
        cache.freeze();
        assert!(!Arc::ptr_eq(cache.get().networked(), &earlier.registries));
        let nether = cache.get().registry(JavaRegistries::DIMENSION_TYPE).get(0).unwrap().bedrock_id;
        assert_eq!(nether, bedrock_nether_id());
    }

    #[test]
    fn built_in_registries_are_there_without_a_server() {
        let registries = JavaRegistryProvider::default();
        for registry in JavaRegistries::BUILT_IN {
            assert!(!registries.keys(registry).unwrap().is_empty(), "{registry}");
        }
        let stone = registries.registry(JavaRegistries::BLOCK).id("stone").unwrap();
        assert_eq!(registries.registry(JavaRegistries::BLOCK).get(stone).unwrap().identifier(), "minecraft:stone");
        assert_eq!(registries.registry(JavaRegistries::ITEM).key(0), Some("minecraft:air"));
        assert_eq!(registries.registry(JavaRegistries::ENTITY_TYPE).key(0), Some("minecraft:acacia_boat"));
    }
}
