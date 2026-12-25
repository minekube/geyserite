//! Lets extensions choose the resource packs that every client gets
//!
//! Ported from: org/geysermc/geyser/event/type/GeyserDefineResourcePacksEventImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/type/GeyserDefineResourcePacksEventImpl.java

use std::collections::HashMap;
use std::path::Path;

use geyserite_api::pack::option::{PriorityOption, ResourcePackOption};
use geyserite_api::pack::{
    ResourcePack, ResourcePackException, ResourcePackExceptionCause, ResourcePackOptionType,
};
use uuid::Uuid;

use crate::pack::{GeyserResourcePack, ResourcePackHolder};
use crate::util::geyser_integrated_pack_util::{self as integrated_pack, INTEGRATED_PACK_UUID};

pub struct GeyserDefineResourcePacksEventImpl {
    packs: HashMap<Uuid, ResourcePackHolder>,
}

impl GeyserDefineResourcePacksEventImpl {
    /// Starts with Geyser's own pack, unless the config turned that off
    pub fn new(config_folder: &Path) -> Self {
        let mut event = Self { packs: HashMap::new() };
        if let Some(pack) = integrated_pack::load(config_folder) {
            event.packs.insert(INTEGRATED_PACK_UUID, ResourcePackHolder::of(pack));
            let low = PriorityOption::new(PriorityOption::LOW).expect("a valid priority");
            event.register_options(INTEGRATED_PACK_UUID, vec![Box::new(low)]).expect("the pack was just added");
        }
        event
    }

    pub fn packs(&self) -> &HashMap<Uuid, ResourcePackHolder> {
        &self.packs
    }

    pub fn into_packs(self) -> HashMap<Uuid, ResourcePackHolder> {
        self.packs
    }

    pub fn resource_packs(&self) -> Vec<&dyn ResourcePack> {
        self.packs.values().map(|holder| holder.pack() as &dyn ResourcePack).collect()
    }

    pub fn register(
        &mut self,
        pack: &GeyserResourcePack,
        options: Vec<Box<dyn ResourcePackOption>>,
    ) -> Result<(), ResourcePackException> {
        if integrated_pack::is_replaced_by(pack)? {
            self.unregister(INTEGRATED_PACK_UUID);
        }
        let uuid = pack.uuid();
        if self.packs.contains_key(&uuid) {
            return Err(ResourcePackException::from_cause(ResourcePackExceptionCause::Duplicate));
        }
        let mut holder = ResourcePackHolder::of(pack.clone());
        holder.option_holder_mut().validate_and_add(pack, options)?;
        self.packs.insert(uuid, holder);
        Ok(())
    }

    pub fn register_options(
        &mut self,
        uuid: Uuid,
        options: Vec<Box<dyn ResourcePackOption>>,
    ) -> Result<(), ResourcePackException> {
        let holder = self.packs.get_mut(&uuid).ok_or_else(not_found)?;
        let pack = holder.pack().clone();
        holder.option_holder_mut().validate_and_add(&pack, options)
    }

    pub fn options(&self, uuid: Uuid) -> Result<Vec<&dyn ResourcePackOption>, ResourcePackException> {
        Ok(self.packs.get(&uuid).ok_or_else(not_found)?.option_holder().values())
    }

    pub fn option(
        &self,
        uuid: Uuid,
        option_type: ResourcePackOptionType,
    ) -> Result<Option<&dyn ResourcePackOption>, ResourcePackException> {
        Ok(self.packs.get(&uuid).ok_or_else(not_found)?.option_holder().get(option_type))
    }

    pub fn unregister(&mut self, uuid: Uuid) {
        self.packs.remove(&uuid);
    }
}

fn not_found() -> ResourcePackException {
    ResourcePackException::from_cause(ResourcePackExceptionCause::PackNotFound)
}

impl geyserite_api::event::Event for GeyserDefineResourcePacksEventImpl {}
