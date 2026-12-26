//! The anvil
//!
//! Ported from: org/geysermc/geyser/translator/inventory/AnvilInventoryTranslator.java
//! Ported from: org/geysermc/geyser/inventory/AnvilContainer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/AnvilInventoryTranslator.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{ContainerType, ItemStackRequest, ItemStackRequestAction};
use geyserite_protocol_java::data::{DataComponentType, DataComponents};

use super::base::Outcome;
use super::block::{named_slots, BlockTranslator};
use crate::geyser::Geyser;
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType::{self, AnvilMaterial, AnvilResult};
use crate::inventory::{GeyserItemStack, Inventory, InventoryHolder};
use crate::session::GeyserSession;
use crate::registry::ItemMapping;
use crate::translator::item::item_name::{custom_name, hover_name, java_custom_name, java_name};
use crate::translator::text::{convert_component_to_plain_text, convert_to_plain_text, is_java_blank};

pub fn translator() -> BlockTranslator {
    let block = BlockInventoryHolder::new(
        "minecraft:anvil[facing=north]",
        ContainerType::Anvil,
        &["minecraft:anvil", "minecraft:chipped_anvil", "minecraft:damaged_anvil"],
    );
    let slots = named_slots([(ContainerSlotType::AnvilInput, 1), (AnvilMaterial, 2), (AnvilResult, 50)]);
    BlockTranslator {
        output: Some(2),
        update_property,
        special_request,
        ..BlockTranslator::new(block, Updater::Anvil, slots)
    }
}

fn update_property(session: &GeyserSession, holder: &InventoryHolder, key: i32, value: i32) {
    // The only property sent by Java is key 0 which is the level cost
    if key != 0 {
        return;
    }
    {
        let inventory = holder.inventory();
        inventory.set_anvil_java_level_cost(value);
        inventory.set_anvil_use_java_level_cost(true);
    }
    holder.translator().update_slot(session, holder, 1);
}

/// Renames the item if the client took it before the name could be filtered
fn special_request(
    session: &GeyserSession,
    holder: &Arc<InventoryHolder>,
    request: &ItemStackRequest,
) -> Option<Outcome> {
    if let Some(ItemStackRequestAction::CraftRecipeOptional { filtered_string_index, .. }) =
        request.actions.first()
    {
        let name = request.filter_strings.get(*filtered_string_index as usize);
        if let Some(name) = name {
            if holder.inventory().anvil_rename_text().as_ref() != Some(name) {
                rename(session, holder, name);
            }
        }
    }
    None
}

/// Tells Java the new name of the item, and returns the one that the client should show.
///
/// Ported from: `AnvilContainer.checkForRename`
pub fn rename(session: &GeyserSession, holder: &InventoryHolder, name: &str) -> String {
    let input = {
        let inventory = holder.inventory();
        inventory.set_anvil_rename_text(Some(name.to_string()));
        inventory.set_anvil_use_java_level_cost(false);
        AnvilInput::new(session, &inventory)
    };
    if input.is_name_unchanged(name) {
        // Not renaming: the custom name (a written book's title included), or an empty string
        // without one. Both leave the item as it is, so its formatting is restored
        session.send_rename_item(input.plain_custom_name());
        input.shown_name
    } else {
        // Strip out formatting unless legacy codes are allowed. Java Edition sends a packet every
        // time an item is renamed even slightly in the GUI, which works out for us.
        let plain = input.plain_rename(name);
        session.send_rename_item(plain.clone());
        plain
    }
}

/// The item that gets renamed, with all that is needed to compare its name
pub(crate) struct AnvilInput {
    components: Option<DataComponents>,
    /// The name as it is shown on Bedrock, empty if the client names the item itself
    pub(crate) shown_name: String,
    /// The name as it is shown on Java
    hover_name: Option<String>,
    block_legacy_codes: bool,
    locale: String,
}

impl AnvilInput {
    pub(crate) fn new(session: &GeyserSession, inventory: &Inventory) -> Self {
        let block_legacy_codes = Geyser::current_config().gameplay.block_legacy_codes;
        Self::of(session, inventory.get_item(0), block_legacy_codes)
    }

    fn of(session: &GeyserSession, item: &GeyserItemStack, block_legacy_codes: bool) -> Self {
        let locale = session.locale();
        let mappings = session.item_mappings();
        let mapping = mappings.get_mapping(item.java_id());
        let patch = item.component_patch();
        let names = mapping.map(|mapping| {
            let components = item.gather_components(mapping.java_identifier, &session.component_cache().read());
            let patch = patch.as_ref();
            (shown_name(patch, &components, &mapping, &locale), hover_name(patch, &components, &mapping))
        });
        let (shown_name, hover_name) = names.unwrap_or_default();
        Self {
            shown_name,
            hover_name: hover_name.map(|name| convert_component_to_plain_text(&name.to_string(), &locale)),
            components: patch,
            block_legacy_codes,
            locale,
        }
    }

    /// The name that Java keeps if nobody renames the item. Empty without one.
    pub(crate) fn plain_custom_name(&self) -> String {
        java_custom_name(self.components.as_ref())
            .map(|name| convert_component_to_plain_text(&name.to_string(), &self.locale))
            .unwrap_or_default()
    }

    /// Whether a name from Bedrock's text field keeps the name of the item, as Java decides it: a
    /// blank name only removes a custom name, any other name renames unless it is the hover name.
    ///
    /// The client fills the field with the name it was sent, codes included, so that exact text is
    /// unchanged too, even when legacy codes aren't stripped.
    ///
    /// Ported from: `AnvilContainer.isNameUnchanged`
    pub(crate) fn is_name_unchanged(&self, name: &str) -> bool {
        if name == self.shown_name {
            return true;
        }
        let plain = self.plain_rename(name);
        if is_java_blank(&plain) {
            let has_custom_name =
                self.components.as_ref().is_some_and(|it| it.contains(DataComponentType::CustomName));
            return !has_custom_name;
        }
        self.hover_name.as_ref() == Some(&plain)
    }

    fn plain_rename(&self, name: &str) -> String {
        let typed = self.typed_name(name);
        if self.block_legacy_codes {
            convert_to_plain_text(typed)
        } else {
            typed.to_string()
        }
    }

    /// The name from Bedrock's text field without the codes in front of the shown name. The field
    /// starts with that name, and its codes aren't the player's, even when legacy codes are allowed.
    ///
    /// Ported from: `AnvilContainer.typedName`
    fn typed_name<'a>(&self, name: &'a str) -> &'a str {
        let mut rest = self.shown_name.chars();
        while let Some(after) = rest.as_str().strip_prefix('§') {
            let mut code = after.chars();
            if code.next().is_none() {
                break;
            }
            rest = code;
        }
        let prefix = &self.shown_name[..self.shown_name.len() - rest.as_str().len()];
        name.strip_prefix(prefix).unwrap_or(name)
    }
}

/// The name exactly as it is shown on Bedrock. Empty if the client names the item itself, or only gets
/// the translated name of an item that it doesn't have.
///
/// Ported from: `AnvilContainer.bedrockInputName`
fn shown_name(
    patch: Option<&DataComponents>,
    components: &DataComponents,
    mapping: &ItemMapping,
    locale: &str,
) -> String {
    let own_name = java_custom_name(patch).or_else(|| java_name(patch?, components, mapping.java_identifier));
    if own_name.is_none() {
        return String::new();
    }
    custom_name(patch, components, mapping, locale).unwrap_or_default()
}

/// Ported from: org/geysermc/geyser/inventory/AnvilContainerTest.java
#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::ContainerType as JavaContainerType;
    use crate::registry::Registries;
    use geyserite_protocol_java::data::{DataComponentValue, Filterable, WrittenBookContent};
    use geyserite_protocol_java::packets::serverbound::ServerboundRenameItemPacket;

    fn custom_name(name: &str) -> DataComponents {
        let mut components = DataComponents::new();
        components.set_custom_name(name.to_string());
        components
    }

    async fn session() -> GeyserSession {
        Registries::load();
        GeyserSession::for_test().await
    }

    /// The input of an anvil with a stone that has these components
    fn input(session: &GeyserSession, components: DataComponents, block_legacy_codes: bool) -> AnvilInput {
        AnvilInput::of(session, &GeyserItemStack::with_data_components(1, 1, components), block_legacy_codes)
    }

    fn holder(components: DataComponents) -> InventoryHolder {
        let mut inventory = Inventory::new(1, 3, Some(JavaContainerType::Anvil));
        inventory.set_item(0, GeyserItemStack::with_data_components(1, 1, components));
        InventoryHolder::new(inventory, Arc::new(translator()))
    }

    /// The name that the only packet of a rename has
    fn sent_name(session: &GeyserSession) -> String {
        let packets = std::mem::take(&mut *session.sent_java_packets.lock());
        let [(id, body)] = packets.as_slice() else { panic!("one packet per rename") };
        assert_eq!(*id, ServerboundRenameItemPacket::PACKET_ID);
        String::from_utf8(body[1..].to_vec()).unwrap()
    }

    #[tokio::test]
    async fn unchanged_name_keeps_the_name_geyser_sent() {
        let session = session().await;
        let holder = holder(custom_name(r#"{"text":"custom","color":"red"}"#));
        let sent = AnvilInput::new(&session, &holder.inventory()).shown_name;
        assert!(sent.ends_with("§ccustom"), "{sent}");
        assert_eq!(rename(&session, &holder, &sent), sent);
        assert_eq!(sent_name(&session), "custom");
    }

    #[tokio::test]
    async fn added_formatting_is_not_a_rename() {
        let session = session().await;
        let holder = holder(custom_name("custom"));
        let shown = AnvilInput::new(&session, &holder.inventory()).shown_name;
        assert_eq!(rename(&session, &holder, "§lcustom"), shown);
        assert_eq!(sent_name(&session), "custom");
    }

    #[tokio::test]
    async fn changed_text_is_renamed_without_formatting() {
        let session = session().await;
        let holder = holder(custom_name("custom"));
        assert_eq!(rename(&session, &holder, "§lother"), "other");
        assert_eq!(sent_name(&session), "other");
    }

    #[tokio::test]
    async fn no_custom_name_restores_an_empty_name() {
        let session = session().await;
        let holder = holder(DataComponents::new());
        assert_eq!(rename(&session, &holder, ""), "");
        assert_eq!(sent_name(&session), "");
    }

    #[tokio::test]
    async fn legacy_codes_can_be_allowed() {
        let session = session().await;
        let input = input(&session, custom_name(r#"{"text":"custom","color":"red"}"#), false);

        // The name that Geyser sent is not a rename, and its codes are not a part of one
        let sent = input.shown_name.clone();
        assert!(input.is_name_unchanged(&sent));
        assert!(!input.is_name_unchanged(&format!("{sent}2")));
        assert_eq!(input.plain_rename(&format!("{sent}2")), "custom2");

        // But the ones a player adds are
        assert!(!input.is_name_unchanged("§acustom"));
        assert_eq!(input.plain_rename("§acustom"), "§acustom");
    }

    #[tokio::test]
    async fn untouched_item_name_is_not_a_rename() {
        let session = session().await;
        let mut components = DataComponents::new();
        components.put(DataComponentType::ItemName, DataComponentValue::TextComponent("Foo".to_string()));
        let input = input(&session, components, true);
        let sent = input.shown_name.clone();
        assert!(sent.starts_with("§r§f") && sent.ends_with("Foo"), "{sent}");
        assert!(input.is_name_unchanged(&sent));
        assert!(input.is_name_unchanged("Foo"));
    }

    #[tokio::test]
    async fn book_title_is_not_a_rename() {
        let session = session().await;
        let mut components = DataComponents::new();
        let title = Filterable::new("Title".to_string());
        let book = WrittenBookContent { title, ..Default::default() };
        components.put(DataComponentType::WrittenBookContent, DataComponentValue::WrittenBookContent(Box::new(book)));
        let holder = holder(components);
        assert_eq!(rename(&session, &holder, "Title"), "§r§fTitle");
        assert_eq!(sent_name(&session), "Title");
    }

    #[tokio::test]
    async fn blank_name_only_renames_a_custom_name() {
        let session = session().await;
        assert!(input(&session, DataComponents::new(), true).is_name_unchanged(" "));
        assert!(!input(&session, custom_name("custom"), true).is_name_unchanged(" "));
    }
}
