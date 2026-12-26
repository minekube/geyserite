//! The custom biomes that a client knows
//!
//! Ported from: org/geysermc/geyser/session/cache/CustomBiomeCache.java

use std::collections::HashMap;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    BiomeDefinitionData, BiomeDefinitionListPacket, BiomeDefinitions, IndexedBiomeDefinition,
};
use bytes::Bytes;
use geyserite_api::biome::custom::CustomBiomeDefinition;
use geyserite_api::Identifier;
use indexmap::IndexMap;
use parking_lot::Mutex;

use crate::level::JavaBiome;
use crate::registry::java::{JavaRegistries, JavaRegistry};
use crate::registry::{vanilla_biomes, Registries};
use crate::session::GeyserSession;
use crate::translator::item::item_translator::write_packet;
use crate::util::written_packets::WrittenPackets;

/// The client only takes ids from here to `LAST_ID`
const FIRST_ID: u16 = 30000;
/// The one after it marks a vanilla biome
const LAST_ID: u16 = u16::MAX - 1;

#[derive(Default)]
pub struct CustomBiomeCache(Mutex<State>);

#[derive(Default)]
struct State {
    /// By the identifier for Bedrock. Once sent, a definition keeps its id for the whole session,
    /// since loaded chunks may still use it.
    definitions: IndexMap<Identifier, BiomeDefinitionData>,
    /// By the id of the Java biome
    bedrock_ids: Arc<HashMap<i32, i32>>,
}

impl CustomBiomeCache {
    /// The ids of the custom biomes by those of the Java biomes that they are shown for
    pub fn bedrock_ids(&self) -> Arc<HashMap<i32, i32>> {
        self.0.lock().bedrock_ids.clone()
    }

    /// Tells the client all biomes. Most players have no custom ones, and share the packet.
    pub fn packet(&self, codec: i32) -> Option<Bytes> {
        static VANILLA: WrittenPackets = WrittenPackets::new();

        let write = |biomes| write_packet(&BiomeDefinitionListPacket::with_biomes(biomes), codec);
        let state = self.0.lock();
        if state.definitions.is_empty() {
            drop(state);
            return VANILLA.get(codec, || write(vanilla_biomes().clone()).into_iter().collect()).first().cloned();
        }
        let biomes = state.with_vanilla();
        drop(state);
        write(biomes)
    }

    /// The server is about to send new registries. What the client didn't get yet was made for the
    /// old ones, and a form can spawn the client before the new ones are there.
    pub fn start_configuration(&self, is_spawned: bool) {
        if !is_spawned {
            *self.0.lock() = State::default();
        }
    }

    /// Finds the custom biomes for the registries that the server has just sent. A client that is
    /// in the game already gets the new ones right away.
    pub fn reconcile(&self, session: &GeyserSession) {
        self.reconcile_with(session, Registries::custom_biomes());
    }

    fn reconcile_with(&self, session: &GeyserSession, custom_biomes: &IndexMap<Identifier, CustomBiomeDefinition>) {
        let registries = session.java_registries();
        let biomes = registries.registry(JavaRegistries::BIOME);
        let has_new = self.update(custom_biomes, &biomes);
        if has_new && session.sent_spawn_packet() {
            // With the earlier ones, so that those keep their ids
            let codec = session.upstream().read().codec_version();
            if let Some(biomes) = self.packet(codec) {
                session.send_written_packet(biomes);
            }
        }
    }

    /// Whether there are definitions that the client doesn't know
    pub(crate) fn update(
        &self,
        custom_biomes: &IndexMap<Identifier, CustomBiomeDefinition>,
        biomes: &JavaRegistry<JavaBiome>,
    ) -> bool {
        let mut state = self.0.lock();
        let known = state.definitions.len();
        let mut bedrock_ids = HashMap::new();
        let mut skipped = Vec::new();
        for (java_id, key, biome) in biomes.entries() {
            let custom_biome = Identifier::parse(key).ok().and_then(|key| custom_biomes.get(&key));
            let Some(custom_biome) = custom_biome else { continue };
            match state.id_for(custom_biome, biome) {
                Some(id) => {
                    bedrock_ids.insert(java_id, i32::from(id));
                }
                None => skipped.push(key),
            }
        }
        state.bedrock_ids = Arc::new(bedrock_ids);
        if !skipped.is_empty() {
            tracing::debug!(
                "Some custom biomes look like vanilla ones, as they ran out of ids or have climate the client \
                 can't take: {skipped:?}"
            );
        }
        state.definitions.len() > known
    }
}

impl State {
    fn id_for(&mut self, custom_biome: &CustomBiomeDefinition, biome: &JavaBiome) -> Option<u16> {
        let climate = |known: &BiomeDefinitionData| (known.temperature, known.downfall, known.rain);
        if let Some(known) = self.definitions.get(custom_biome.bedrock_identifier()) {
            // The client keeps the climate that another server had for it
            let is_same = climate(known) == (biome.temperature, biome.downfall, biome.has_precipitation);
            return known.id.filter(|_| is_same);
        }
        let id = u16::try_from(self.definitions.len()).ok()?.checked_add(FIRST_ID)?;
        if id > LAST_ID || !biome.temperature.is_finite() || !biome.downfall.is_finite() {
            return None;
        }
        let tags: Vec<_> = custom_biome.tags().iter().map(|tag| tag.as_str().into()).collect();
        let definition = BiomeDefinitionData {
            id: Some(id),
            temperature: biome.temperature,
            downfall: biome.downfall,
            rain: biome.has_precipitation,
            tags: (!tags.is_empty()).then_some(tags),
            // Java has nothing like the other values
            ..plains().clone()
        };
        self.definitions.insert(custom_biome.bedrock_identifier().clone(), definition);
        Some(id)
    }

    fn with_vanilla(&self) -> BiomeDefinitions {
        let mut biomes = vanilla_biomes().clone();
        biomes.definitions.extend(self.definitions.iter().map(|(identifier, definition)| {
            IndexedBiomeDefinition { name: identifier.to_string().into(), definition: definition.clone() }
        }));
        biomes
    }
}

fn plains() -> &'static BiomeDefinitionData {
    let plains = vanilla_biomes().definitions.iter().find(|biome| biome.name == "minecraft:plains".into());
    &plains.expect("plains is a vanilla biome").definition
}

/// Ported from: `CustomBiomeCacheTest`
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::registry::BiomeIdentifiers;

    /// No vanilla biome has this climate
    const JAVA_BIOME: JavaBiome = JavaBiome {
        bedrock_id: BiomeIdentifiers::UNKNOWN_BIOME,
        temperature: 1.9,
        downfall: 0.15,
        has_precipitation: false,
    };
    const OTHER_CLIMATE: JavaBiome =
        JavaBiome { temperature: 0.2, downfall: 0.9, has_precipitation: true, ..JAVA_BIOME };

    pub(crate) fn custom_biomes(biomes: &[(&str, &str)]) -> IndexMap<Identifier, CustomBiomeDefinition> {
        let id = |identifier: &str| Identifier::parse(identifier).unwrap();
        let definition = |bedrock| CustomBiomeDefinition::new(id(bedrock)).unwrap();
        biomes.iter().map(|(java, bedrock)| (id(java), definition(bedrock))).collect()
    }

    fn all() -> IndexMap<Identifier, CustomBiomeDefinition> {
        custom_biomes(&[("test:java_biome", "test:bedrock_biome"), ("test:java_extra", "test:bedrock_extra")])
    }

    fn registry(biome: JavaBiome, keys: &[&'static str]) -> JavaRegistry<JavaBiome> {
        keys.iter().map(|key| (*key, biome)).collect()
    }

    fn definition(cache: &CustomBiomeCache, name: &str) -> Option<BiomeDefinitionData> {
        let definitions = cache.0.lock().with_vanilla().definitions;
        definitions.into_iter().find(|biome| biome.name == name.into()).map(|biome| biome.definition)
    }

    #[test]
    fn players_without_custom_biomes_share_the_packet() {
        let written = |biomes| write_packet(&BiomeDefinitionListPacket::with_biomes(biomes), 2259);
        let cache = CustomBiomeCache::default();
        let vanilla = cache.packet(2259).unwrap();
        assert_eq!(Some(&vanilla), written(vanilla_biomes().clone()).as_ref());
        assert_eq!(vanilla.as_ptr(), CustomBiomeCache::default().packet(2259).unwrap().as_ptr());

        cache.update(&all(), &registry(JAVA_BIOME, &["test:java_biome"]));
        let custom = cache.packet(2259).unwrap();
        assert_ne!(custom, vanilla);
        assert_eq!(Some(custom), written(cache.0.lock().with_vanilla()));
        assert_eq!(CustomBiomeCache::default().packet(2259), Some(vanilla));
    }

    /// The ids of the first Java biomes
    fn ids<const N: usize>(cache: &CustomBiomeCache) -> [Option<i32>; N] {
        std::array::from_fn(|java_id| cache.bedrock_ids().get(&(java_id as i32)).copied())
    }

    #[test]
    fn a_custom_biome_has_the_climate_of_the_server() {
        let cache = CustomBiomeCache::default();
        let mut custom_biomes = all();
        let tagged = custom_biomes[0].clone().with_tag("cold").unwrap();
        custom_biomes[0] = tagged;
        assert!(cache.update(&custom_biomes, &registry(JAVA_BIOME, &["minecraft:plains", "test:java_biome"])));

        assert_eq!(ids(&cache), [None, Some(30000)]);
        let biome = definition(&cache, "test:bedrock_biome").unwrap();
        let expected = BiomeDefinitionData {
            id: Some(30000),
            temperature: 1.9,
            downfall: 0.15,
            rain: false,
            tags: Some(vec!["cold".into()]),
            ..plains().clone()
        };
        assert_eq!(biome, expected);
        assert_ne!(plains().map_water_color, 0);
        // Not in the registry
        assert_eq!(definition(&cache, "test:bedrock_extra"), None);
    }

    #[test]
    fn a_definition_keeps_its_id_on_other_servers() {
        let cache = CustomBiomeCache::default();
        let one = registry(JAVA_BIOME, &["minecraft:plains", "test:java_biome"]);
        assert!(cache.update(&all(), &one));
        cache.start_configuration(true);
        // There is nothing new to send
        assert!(!cache.update(&all(), &one));
        assert_eq!(ids(&cache), [None, Some(30000)]);

        cache.start_configuration(true);
        let two = registry(JAVA_BIOME, &["test:java_extra", "minecraft:plains", "test:java_biome"]);
        assert!(cache.update(&all(), &two));
        assert_eq!(ids(&cache), [Some(30001), None, Some(30000)]);
        assert_eq!(definition(&cache, "test:bedrock_biome").unwrap().id, Some(30000));
        assert_eq!(definition(&cache, "test:bedrock_extra").unwrap().id, Some(30001));
    }

    #[test]
    fn what_was_not_sent_is_forgotten_with_new_registries() {
        let cache = CustomBiomeCache::default();
        cache.update(&all(), &registry(JAVA_BIOME, &["test:java_biome"]));
        cache.start_configuration(false);
        // A form can spawn the client now
        assert_eq!(definition(&cache, "test:bedrock_biome"), None);
        assert_eq!(ids(&cache), [None]);

        assert!(cache.update(&all(), &registry(OTHER_CLIMATE, &["test:java_biome"])));
        assert_eq!(definition(&cache, "test:bedrock_biome").unwrap().temperature, 0.2);
    }

    #[test]
    fn a_climate_that_the_client_cannot_have_is_skipped() {
        let cache = CustomBiomeCache::default();
        cache.update(&all(), &registry(JAVA_BIOME, &["test:java_biome"]));
        cache.start_configuration(true);
        assert!(!cache.update(&all(), &registry(OTHER_CLIMATE, &["test:java_biome"])));
        assert_eq!(ids(&cache), [None]);

        let cache = CustomBiomeCache::default();
        let no_number = JavaBiome { temperature: f32::NAN, ..JAVA_BIOME };
        assert!(!cache.update(&all(), &registry(no_number, &["test:java_biome"])));
        assert_eq!(ids(&cache), [None]);
    }

    #[test]
    fn ids_end_before_the_one_of_vanilla_biomes() {
        let mut state = State::default();
        let id_for = |state: &mut State, name: &str| {
            let definition = CustomBiomeDefinition::new(Identifier::parse(name).unwrap()).unwrap();
            state.id_for(&definition, &JAVA_BIOME)
        };
        for index in FIRST_ID..LAST_ID {
            let filler = BiomeDefinitionData::default();
            state.definitions.insert(Identifier::parse(&format!("test:{index}")).unwrap(), filler);
        }
        assert_eq!(id_for(&mut state, "test:last"), Some(65534));
        assert_eq!(id_for(&mut state, "test:too_many"), None);
    }

    #[tokio::test]
    async fn a_client_in_the_game_gets_all_definitions_when_there_are_new_ones() {
        let session = GeyserSession::for_test().await;
        let cache = session.custom_biome_cache();
        let configure = |keys: &[&str]| {
            let entries: Vec<_> =
                keys.iter().map(|key| (*key, Some(nbtx::Value::Compound(Default::default())))).collect();
            session.java_registry_cache().set_for_test(&[("minecraft:worldgen/biome", &entries)]);
            cache.reconcile_with(&session, &all());
            session.take_sent::<BiomeDefinitionListPacket>()
        };
        // It gets them when it spawns
        assert!(configure(&["test:java_biome"]).is_empty());
        session.set_sent_spawn_packet(true);
        assert!(configure(&["test:java_biome"]).is_empty());

        let sent = configure(&["test:java_biome", "test:java_extra"]);
        assert_eq!(sent.len(), 1);
        let sent = sent[0].biomes.as_ref().unwrap();
        assert_eq!(sent.definitions.len(), vanilla_biomes().definitions.len() + 2);
        let ids: Vec<_> = sent.definitions.iter().filter_map(|biome| biome.definition.id).collect();
        assert_eq!(ids, [30000, 30001]);
        assert!(configure(&["test:java_extra"]).is_empty());
    }
}
