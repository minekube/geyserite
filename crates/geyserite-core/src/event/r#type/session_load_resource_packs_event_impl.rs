//! Per-session resource-pack negotiation event.
//!
//! Ported from: org/geysermc/geyser/event/type/SessionLoadResourcePacksEventImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/type/SessionLoadResourcePacksEventImpl.java

use std::collections::HashMap;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{ResourcePackEntry, ResourcePackStackEntry};
use geyserite_api::connection::GeyserConnection;
use geyserite_api::event::bedrock::SessionLoadResourcePacksEvent;
use geyserite_api::event::Event;
use geyserite_api::pack::option::{PriorityOption, ResourcePackOption};
use geyserite_api::pack::{ResourcePack, ResourcePackException, ResourcePackExceptionCause, ResourcePackOptionType};
use uuid::Uuid;

use crate::pack::{GeyserResourcePack, OptionHolder, ResourcePackHolder};
use crate::registry::Registries;
use crate::session::GeyserSession;

/// A mutable session-specific view of the globally registered resource packs.
///
/// Default pack options remain on `ResourcePackHolder`; options registered by event listeners
/// are held separately and take precedence only for this connection, as in Java Geyser.
pub struct SessionLoadResourcePacksEventImpl {
    session: Option<Arc<GeyserSession>>,
    packs: HashMap<Uuid, ResourcePackHolder>,
    session_pack_option_overrides: HashMap<Uuid, OptionHolder>,
    raw_session_options: HashMap<Uuid, Vec<Box<dyn ResourcePackOption>>>,
}

impl SessionLoadResourcePacksEventImpl {
    pub fn new(session: Arc<GeyserSession>) -> Self {
        Self {
            session: Some(session),
            packs: Registries::resource_packs().get().clone(),
            session_pack_option_overrides: HashMap::new(),
            raw_session_options: HashMap::new(),
        }
    }

    pub fn packs(&self) -> &HashMap<Uuid, ResourcePackHolder> {
        &self.packs
    }

    #[cfg(test)]
    fn from_packs_for_test(packs: HashMap<Uuid, ResourcePackHolder>) -> Self {
        Self {
            session: None,
            packs,
            session_pack_option_overrides: HashMap::new(),
            raw_session_options: HashMap::new(),
        }
    }

    pub fn ordered_packs(&self) -> Vec<ResourcePackStackEntry> {
        let mut holders: Vec<_> = self.packs.values().collect();
        holders.sort_by(|left, right| {
            self.value(left.uuid(), ResourcePackOptionType::Priority, PriorityOption::NORMAL)
                .cmp(&self.value(right.uuid(), ResourcePackOptionType::Priority, PriorityOption::NORMAL))
                .reverse()
                .then_with(|| left.uuid().cmp(&right.uuid()))
        });
        holders.into_iter().map(|holder| ResourcePackStackEntry {
            pack_id: holder.uuid().to_string(),
            version: holder.version().to_string(),
            sub_pack_name: self.value(holder.uuid(), ResourcePackOptionType::Subpack, String::new()),
        }).collect()
    }

    pub fn info_packet_entries(&self) -> Vec<ResourcePackEntry> {
        let mut holders: Vec<_> = self.packs.values().collect();
        holders.sort_by_key(|holder| holder.uuid());
        holders.into_iter().map(|holder| ResourcePackEntry {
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
        self.packs.contains_key(&crate::util::INTEGRATED_PACK_UUID)
    }

    fn register_geyser_pack(
        &mut self,
        pack: GeyserResourcePack,
        options: Vec<Box<dyn ResourcePackOption>>,
    ) -> Result<(), ResourcePackException> {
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
        if options.is_empty() {
            return Ok(());
        }
        let uuid = pack.uuid();
        let option_refs: Vec<&dyn ResourcePackOption> = options.iter().map(|option| option.as_ref()).collect();
        self.session_pack_option_overrides
            .entry(uuid)
            .or_default()
            .validate_and_add(pack, &option_refs)?;
        self.raw_session_options.insert(uuid, options);
        Ok(())
    }
}

impl Event for SessionLoadResourcePacksEventImpl {}

impl SessionLoadResourcePacksEvent for SessionLoadResourcePacksEventImpl {
    fn connection(&self) -> &dyn GeyserConnection {
        self.session
            .as_deref()
            .expect("connection is required outside unit tests")
    }

    fn resource_packs(&self) -> Vec<&dyn ResourcePack> {
        self.packs.values().map(|holder| holder.pack() as &dyn ResourcePack).collect()
    }

    #[allow(deprecated)]
    fn register(&mut self, pack: Box<dyn ResourcePack>) -> bool {
        let Some(pack) = pack.as_any().downcast_ref::<GeyserResourcePack>().cloned() else {
            return false;
        };
        self.register_geyser_pack(
            pack,
            vec![Box::new(PriorityOption::new(PriorityOption::NORMAL).expect("normal priority is valid"))],
        ).is_ok()
    }

    fn register_with_options(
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
        let pack = self.packs.get(&uuid).map(ResourcePackHolder::pack).cloned().ok_or_else(|| {
            ResourcePackException::from_cause(ResourcePackExceptionCause::PackNotFound)
        })?;
        self.register_options_for_pack(&pack, options)
    }

    fn options(&self, uuid: Uuid) -> Result<Vec<&dyn ResourcePackOption>, ResourcePackException> {
        if !self.packs.contains_key(&uuid) {
            return Err(ResourcePackException::from_cause(ResourcePackExceptionCause::PackNotFound));
        }
        Ok(self.raw_session_options.get(&uuid).map_or_else(Vec::new, |options| {
            options.iter().map(|option| option.as_ref() as &dyn ResourcePackOption).collect()
        }))
    }

    fn option(
        &self,
        uuid: Uuid,
        option_type: ResourcePackOptionType,
    ) -> Result<Option<&dyn ResourcePackOption>, ResourcePackException> {
        let options = self.options(uuid)?;
        Ok(options.into_iter().find(|option| option.option_type() == option_type))
    }

    fn unregister(&mut self, uuid: Uuid) -> bool {
        self.session_pack_option_overrides.remove(&uuid);
        self.raw_session_options.remove(&uuid);
        self.packs.remove(&uuid).is_some()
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

        event.register_with_options(
            Box::new(second.clone()),
            vec![Box::new(PriorityOption::new(PriorityOption::HIGH).unwrap()), Box::new(SubpackOption::empty())],
        ).unwrap();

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
}
