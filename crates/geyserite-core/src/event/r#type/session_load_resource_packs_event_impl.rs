//! Per-session resource-pack negotiation event.
//!
//! Ported from: org/geysermc/geyser/event/type/SessionLoadResourcePacksEventImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/type/SessionLoadResourcePacksEventImpl.java

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{ResourcePackEntry, ResourcePackStackEntry};
use geyserite_api::connection::GeyserConnection;
use geyserite_api::event::bedrock::SessionLoadResourcePacksEvent;
use geyserite_api::event::Event;
use geyserite_api::pack::option::{PriorityOption, ResourcePackOption};
use geyserite_api::pack::{ResourcePack, ResourcePackException, ResourcePackExceptionCause, ResourcePackOptionType};
use indexmap::IndexMap;
use uuid::Uuid;

use crate::pack::{GeyserResourcePack, OptionHolder, ResourcePackHolder};
use crate::registry::Registries;
use crate::session::lifecycle::SessionConnection;
use crate::session::GeyserSession;
use crate::util::geyser_integrated_pack_util::{is_replaced_by, INTEGRATED_PACK_UUID};

/// A mutable session-specific view of the globally registered resource packs.
///
/// Default pack options remain on `ResourcePackHolder`; options registered by event listeners
/// are held separately and take precedence only for this connection, as in Java Geyser.
pub struct SessionLoadResourcePacksEventImpl {
    /// The connection as extensions see it, `None` in tests
    connection: Option<SessionConnection>,
    session: Option<Arc<GeyserSession>>,
    /// In the order they were registered in
    packs: IndexMap<Uuid, ResourcePackHolder>,
    session_pack_option_overrides: HashMap<Uuid, OptionHolder>,
}

impl SessionLoadResourcePacksEventImpl {
    pub fn new(session: Arc<GeyserSession>) -> Self {
        Self {
            connection: Some(SessionConnection::new(session.clone())),
            session: Some(session),
            packs: sorted(Registries::resource_packs().get().clone()),
            session_pack_option_overrides: HashMap::new(),
        }
    }

    pub fn packs(&self) -> &IndexMap<Uuid, ResourcePackHolder> {
        &self.packs
    }

    #[cfg(test)]
    pub(crate) fn from_packs_for_test(packs: HashMap<Uuid, ResourcePackHolder>) -> Self {
        Self {
            connection: None,
            session: None,
            packs: sorted(packs),
            session_pack_option_overrides: HashMap::new(),
        }
    }

    pub fn ordered_packs(&self) -> Vec<ResourcePackStackEntry> {
        let mut holders: Vec<_> = self.packs.values().collect();
        // Those of the same priority stay in the order they were registered in
        holders.sort_by_key(|holder| {
            Reverse(self.value(holder.uuid(), ResourcePackOptionType::Priority, PriorityOption::NORMAL))
        });
        holders.into_iter().map(|holder| ResourcePackStackEntry {
            pack_id: holder.uuid().to_string(),
            version: holder.version().to_string(),
            sub_pack_name: self.value(holder.uuid(), ResourcePackOptionType::Subpack, String::new()),
        }).collect()
    }

    pub fn info_packet_entries(&self) -> Vec<ResourcePackEntry> {
        let from_url = self.packs.values().filter(|holder| holder.codec().is_url_codec()).count();
        if from_url > 0 && from_url < self.packs.len() {
            tracing::warn!("Mixing pack codecs will result in all UrlPackCodec delivered packs to fall back to non-cdn delivery!");
        }
        self.packs.values().map(|holder| ResourcePackEntry {
            pack_id: holder.uuid(),
            pack_version: holder.version().to_string(),
            pack_size: holder.codec().size(),
            content_key: holder.pack().content_key().to_string(),
            sub_pack_name: self.value(holder.uuid(), ResourcePackOptionType::Subpack, String::new()),
            content_id: holder.uuid().to_string(),
            scripting: false,
            raytracing_capable: false,
            addon_pack: false,
            cdn_url: holder.codec().url().unwrap_or_default().to_string(),
        }).collect()
    }

    pub fn value<T: Clone + std::any::Any>(
        &self,
        uuid: Uuid,
        option_type: ResourcePackOptionType,
        default_value: T,
    ) -> T {
        self.packs.get(&uuid).map_or(default_value.clone(), |holder| {
            OptionHolder::value_or_fallback(
                option_type,
                self.session_pack_option_overrides.get(&uuid),
                holder.option_holder(),
                default_value,
            )
        })
    }

    pub fn integrated_pack_registered(&self) -> bool {
        self.packs.contains_key(&INTEGRATED_PACK_UUID)
    }

    fn register_geyser_pack(
        &mut self,
        pack: GeyserResourcePack,
        options: Vec<Box<dyn ResourcePackOption>>,
    ) -> Result<(), ResourcePackException> {
        if is_replaced_by(&pack)? {
            self.unregister(INTEGRATED_PACK_UUID);
        }
        let uuid = pack.uuid();
        if self.packs.contains_key(&uuid) {
            return Err(ResourcePackException::from_cause(ResourcePackExceptionCause::Duplicate));
        }
        self.register_options_for_pack(&pack, options)?;
        self.packs.insert(uuid, ResourcePackHolder::of(pack));
        Ok(())
    }

    fn register_options_for_pack(
        &mut self,
        pack: &GeyserResourcePack,
        options: Vec<Box<dyn ResourcePackOption>>,
    ) -> Result<(), ResourcePackException> {
        self.session_pack_option_overrides.entry(pack.uuid()).or_default().validate_and_add(pack, options)
    }
}

/// The registry has no order. Every player gets its packs in the same one.
fn sorted(packs: HashMap<Uuid, ResourcePackHolder>) -> IndexMap<Uuid, ResourcePackHolder> {
    let mut packs: IndexMap<_, _> = packs.into_iter().collect();
    packs.sort_unstable_keys();
    packs
}

fn not_found() -> ResourcePackException {
    ResourcePackException::from_cause(ResourcePackExceptionCause::PackNotFound)
}

impl Event for SessionLoadResourcePacksEventImpl {}

impl SessionLoadResourcePacksEvent for SessionLoadResourcePacksEventImpl {
    fn connection(&self) -> &dyn GeyserConnection {
        self.connection
            .as_ref()
            .expect("connection is required outside unit tests")
    }

    fn resource_packs(&self) -> Vec<&dyn ResourcePack> {
        self.packs.values().map(|holder| holder.pack() as &dyn ResourcePack).collect()
    }

    fn register(
        &mut self,
        pack: Box<dyn ResourcePack>,
        options: Vec<Box<dyn ResourcePackOption>>,
    ) -> Result<(), ResourcePackException> {
        let pack = pack.as_any().downcast_ref::<GeyserResourcePack>().cloned().ok_or_else(|| {
            ResourcePackException::from_cause(ResourcePackExceptionCause::UnknownImplementation)
        })?;
        self.register_geyser_pack(pack, options)
    }

    fn register_options(
        &mut self,
        uuid: Uuid,
        options: Vec<Box<dyn ResourcePackOption>>,
    ) -> Result<(), ResourcePackException> {
        let pack = self.packs.get(&uuid).map(ResourcePackHolder::pack).cloned().ok_or_else(not_found)?;
        self.register_options_for_pack(&pack, options)
    }

    fn options(&self, uuid: Uuid) -> Result<Vec<&dyn ResourcePackOption>, ResourcePackException> {
        let defaults = self.packs.get(&uuid).ok_or_else(not_found)?.option_holder();
        Ok(match self.session_pack_option_overrides.get(&uuid) {
            Some(options) => options.values_with_defaults(defaults),
            None => defaults.values(),
        })
    }

    fn option(
        &self,
        uuid: Uuid,
        option_type: ResourcePackOptionType,
    ) -> Result<Option<&dyn ResourcePackOption>, ResourcePackException> {
        let defaults = self.packs.get(&uuid).ok_or_else(not_found)?.option_holder();
        Ok(OptionHolder::option_by_type(option_type, self.session_pack_option_overrides.get(&uuid), defaults))
    }

    fn unregister(&mut self, uuid: Uuid) -> bool {
        self.session_pack_option_overrides.remove(&uuid);
        self.packs.shift_remove(&uuid).is_some()
    }

    fn allow_vibrant_visuals(&mut self, enabled: bool) {
        if let Some(session) = &self.session {
            session.set_allow_vibrant_visuals(enabled);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use geyserite_api::pack_codec::ReadSeek;
    use geyserite_api::pack::option::{PriorityOption, SubpackOption};
    use geyserite_api::pack::PackCodec;
    use geyserite_api::{EventBus, EventRegistrar};

    use super::*;

    struct TestCodec;

    impl PackCodec for TestCodec {
        fn sha256(&self) -> Vec<u8> { vec![0; 32] }
        fn size(&self) -> u64 { 9 }
        fn serialize(&self) -> std::io::Result<Box<dyn ReadSeek>> {
            Ok(Box::new(Cursor::new(vec![0; 9])))
        }
    }

    fn pack(uuid: &str, version: [i32; 3]) -> GeyserResourcePack {
        let manifest = serde_json::from_str(&format!(
            r#"{{"format_version":2,"header":{{"name":"test","description":"test","uuid":"{uuid}","version":[{},{},{}],"min_engine_version":[1,0,0]}},"modules":[]}}"#,
            version[0], version[1], version[2]
        )).unwrap();
        GeyserResourcePack::new(Arc::new(TestCodec), manifest, String::new())
    }

    #[test]
    fn listeners_mutate_advertised_info_and_stack_order() {
        let first = pack("11111111-1111-1111-1111-111111111111", [1, 0, 0]);
        let first_uuid = first.uuid();
        let second = pack("22222222-2222-2222-2222-222222222222", [2, 0, 0]);
        let mut packs = HashMap::new();
        packs.insert(first_uuid, ResourcePackHolder::of(first));
        let mut event = SessionLoadResourcePacksEventImpl::from_packs_for_test(packs);

        event.register(
            Box::new(second.clone()),
            vec![Box::new(PriorityOption::new(PriorityOption::HIGH).unwrap()), Box::new(SubpackOption::empty())],
        ).unwrap();

        // The options of the session come before those of the pack
        let priority = event.option(second.uuid(), ResourcePackOptionType::Priority).unwrap().unwrap();
        assert_eq!(priority.value_any().downcast_ref(), Some(&PriorityOption::HIGH));
        assert_eq!(event.options(second.uuid()).unwrap().len(), 2);
        assert_eq!(event.options(first_uuid).unwrap().len(), 1);

        let bus = crate::event::GeyserEventBus::new();
        bus.subscribe(move |event: &mut SessionLoadResourcePacksEventImpl| {
            event.unregister(first_uuid);
        });
        bus.fire(&mut event);

        let info = event.info_packet_entries();
        assert_eq!(info.len(), 1);
        assert!(info.iter().any(|entry| entry.pack_id == second.uuid()));
        let stack = event.ordered_packs();
        assert_eq!(stack[0].pack_id, second.uuid().to_string());
        assert_eq!(event.info_packet_entries().len(), 1);
    }

    #[test]
    fn packs_of_the_same_priority_stay_in_the_order_they_were_registered_in() {
        let uuids = ["33333333", "22222222", "11111111"].map(|start| format!("{start}-1111-1111-1111-111111111111"));
        let mut event = SessionLoadResourcePacksEventImpl::from_packs_for_test(HashMap::new());
        for uuid in &uuids {
            event.register(Box::new(pack(uuid, [1, 0, 0])), Vec::new()).unwrap();
        }

        assert_eq!(event.ordered_packs().into_iter().map(|entry| entry.pack_id).collect::<Vec<_>>(), uuids);
        let info: Vec<_> = event.info_packet_entries().into_iter().map(|entry| entry.pack_id.to_string()).collect();
        assert_eq!(info, uuids);
    }
}
