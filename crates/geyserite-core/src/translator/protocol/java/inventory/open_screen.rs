//! Java open screen translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenScreenTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenScreenTranslator.java

use std::sync::{Arc, LazyLock};

use geyserite_protocol_java::data::component_from_json;
pub use geyserite_protocol_java::packets::ClientboundOpenScreenPacket;

use crate::inventory::{ContainerType, InventoryHolder, InventoryHolderRef};
use crate::session::GeyserSession;
use crate::translator::text::convert_message;
use crate::translator::inventory::{old_smithing, InventoryTranslator};
use crate::translator::PacketTranslator;
use crate::util::inventory_utils;

/// Translator for Java open screen packets
pub struct JavaOpenScreenTranslator;

impl PacketTranslator<ClientboundOpenScreenPacket> for JavaOpenScreenTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundOpenScreenPacket) {
        log_open_screen(packet.container_id, packet.container_type, packet.title.len());
        if packet.container_id == 0 {
            return;
        }
        let container_type = ContainerType::from_id(packet.container_type);
        // ViaVersion makes the smithing table of servers before 1.20 an anvil, which doesn't work
        // for Bedrock
        let is_old_smithing_table = session.is_old_smithing_table()
            && container_type == Some(ContainerType::Anvil)
            && is_smithing_title(&packet.title);
        let translator = if is_old_smithing_table {
            Some(OLD_SMITHING_TABLE.clone())
        } else {
            container_type.and_then(|kind| session.inventory_translator_registry().get(kind))
        };
        let current = session.current_inventory();
        if session.has_form_open() {
            session.close_form();
        }

        // No translator exists for this window type. Close all windows and return.
        let Some(translator) = translator else {
            if current.is_some() {
                inventory_utils::close_inventory(session, current.as_ref(), true);
            }
            session.send_container_close(packet.container_id);
            return;
        };

        let title = convert_message(&packet.title, &session.locale());
        let inventory =
            translator.create_inventory(session, title, packet.container_id, container_type);
        // Attempt to re-use existing open inventories, if possible. Pending inventories are also
        // considered, as a Java server can re-request the same inventory.
        let reusable = current.as_ref().and_then(InventoryHolderRef::container).filter(|current| {
            translator.can_reuse_inventory(session, &inventory, &current.inventory())
        });
        let holder = Arc::new(InventoryHolder::new(inventory, translator));
        let new = InventoryHolderRef::Container(holder.clone());
        if let Some(reusable) = reusable {
            holder.inherit_from(reusable);
            session.set_current_inventory(Some(new.clone()));
            // If the current inventory is still pending, it'll be updated once open
            if new.is_displayed(session) {
                new.update_inventory(session);
            }
            return;
        }

        if current.is_some() {
            inventory_utils::close_inventory(session, current.as_ref(), true);
        }
        inventory_utils::open_inventory(session, &new);
    }
}

static OLD_SMITHING_TABLE: LazyLock<Arc<dyn InventoryTranslator>> =
    LazyLock::new(|| Arc::new(old_smithing::translator()));

/// Whether the title is only `{"translate": "container.upgrade"}`
fn is_smithing_title(title: &str) -> bool {
    let title: serde_json::Value = component_from_json(title).unwrap_or_default();
    title.as_object().is_some_and(|title| {
        title.get("translate").is_some_and(|key| key == "container.upgrade")
            && title.keys().all(|key| key == "translate" || key == "type")
    })
}

/// Inventory titles are free-form components and must not be rendered in diagnostics.
pub(crate) fn log_open_screen(container_id: i32, container_type: i32, title_len: usize) {
    tracing::debug!(
        "OpenScreen container_id={container_id} container_type={container_type} title_len={title_len}"
    );
}

impl JavaOpenScreenTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaOpenScreenTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::protocol::bedrock::player_auth_input::tests::standing_player;

    #[tokio::test]
    async fn an_anvil_that_upgrades_is_a_smithing_table() {
        let session = Arc::new(standing_player().await);
        session.set_self_ref(&session);
        let is_smithing_table = |container_type: i32, title: &str| {
            let packet = ClientboundOpenScreenPacket {
                container_id: 1,
                container_type,
                title: title.to_string(),
            };
            JavaOpenScreenTranslator.translate(&session, packet);
            let opened = session.current_inventory().and_then(|holder| holder.container().cloned());
            session.set_current_inventory(None);
            opened.is_some_and(|holder| {
                holder.translator().block_holder().unwrap().default_state().to_string() == "minecraft:smithing_table"
            })
        };
        let (anvil, smithing) = (ContainerType::Anvil as i32, ContainerType::Smithing as i32);
        let title = r#"{"translate":"container.upgrade"}"#;
        // The test session has no translators, except for this one
        assert!(!is_smithing_table(anvil, title));
        session.set_old_smithing_table(true);
        assert!(is_smithing_table(anvil, title));
        assert!(!is_smithing_table(smithing, title));
        assert!(!is_smithing_table(anvil, r#"{"translate":"container.repair"}"#));
        assert!(!is_smithing_table(anvil, r#"{"text":"container.upgrade"}"#));
        assert!(!is_smithing_table(anvil, r#"{"translate":"container.upgrade","color":"red"}"#));
    }
}
