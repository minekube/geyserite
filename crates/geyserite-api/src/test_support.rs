//! What the tests of this crate use instead of a real player

use std::collections::HashMap;
use std::sync::Arc;

use parking_lot::Mutex;
use uuid::Uuid;

use crate::entity::{EntityData, EntityPropertyUpdate, GeyserEntityDataValue, Vector3f};
use crate::{
    BedrockPlatform, CameraData, CommandSource, EntityPropertyDescriptor, Form, GeyserConnection, GeyserEntity, GeyserEntityDefinition,
    GeyserPlayerEntity, Identifier, InputMode, Network, SkinData, UiProfile,
};

/// A player that nothing can be sent to
pub struct MockConnection;

impl CommandSource for MockConnection {
    fn name(&self) -> String {
        "test_player".to_owned()
    }
    fn send_message(&self, _: &str) {
        unreachable!("these tests send nothing")
    }
    fn is_console(&self) -> bool {
        false
    }
    fn player_uuid(&self) -> Option<Uuid> {
        Some(Uuid::nil())
    }
    fn connection(&self) -> Option<Arc<dyn GeyserConnection>> {
        Some(Arc::new(MockConnection))
    }
    fn locale(&self) -> String {
        "en_us".to_owned()
    }
    fn has_permission(&self, _: &str) -> bool {
        false
    }
}

impl GeyserConnection for MockConnection {
    fn uuid(&self) -> Uuid {
        Uuid::nil()
    }
    fn xuid(&self) -> Option<String> {
        None
    }
    fn bedrock_username(&self) -> String {
        self.name()
    }
    fn java_username(&self) -> Option<String> {
        None
    }
    fn version(&self) -> String {
        String::new()
    }
    fn protocol_version(&self) -> i32 {
        0
    }
    fn platform(&self) -> BedrockPlatform {
        BedrockPlatform::Unknown
    }
    fn language_code(&self) -> String {
        self.locale()
    }
    fn ui_profile(&self) -> UiProfile {
        UiProfile::Classic
    }
    fn input_mode(&self) -> InputMode {
        InputMode::Unknown
    }
    fn is_linked(&self) -> bool {
        false
    }
    fn is_connected(&self) -> bool {
        true
    }
    fn disconnect(&self, _: &str) {
        unreachable!("these tests send nothing")
    }
    fn camera(&self) -> &dyn CameraData {
        unreachable!("these tests send nothing")
    }
    fn entities(&self) -> &dyn EntityData {
        unreachable!("these tests have no world")
    }
    fn network(&self) -> &dyn Network {
        unreachable!("these tests send nothing")
    }
    fn ping(&self) -> i32 {
        0
    }
    fn send_form(&self, _: Form) {
        unreachable!("these tests send nothing")
    }
    fn has_form_open(&self) -> bool {
        false
    }
    fn close_form(&self) {
        unreachable!("these tests send nothing")
    }
    fn open_pause_screen_additions(&self) {
        unreachable!("these tests send nothing")
    }
    fn open_quick_actions(&self) {
        unreachable!("these tests send nothing")
    }
    fn send_command(&self, _: &str) {
        unreachable!("these tests send nothing")
    }
    fn join_address(&self) -> Option<String> {
        None
    }
    fn join_port(&self) -> Option<u16> {
        None
    }
    fn send_skin(&self, _: Uuid, _: &SkinData) -> Result<(), String> {
        unreachable!("these tests send nothing")
    }
    fn player_entity(&self) -> Arc<dyn GeyserPlayerEntity> {
        unreachable!("these tests have no world")
    }
    fn request_offhand_swap(&self) {
        unreachable!("these tests send nothing")
    }
    fn play_fab_id(&self) -> String {
        String::new()
    }
    fn send_toast(&self, _: &str, _: &str) {
        unreachable!("these tests send nothing")
    }
    fn transfer(&self, _: &str, _: u16) -> Result<(), String> {
        unreachable!("these tests send nothing")
    }
}

/// A definition that only has a name
pub struct MockDefinition(Identifier);

impl MockDefinition {
    pub fn shared(identifier: &str) -> Arc<dyn GeyserEntityDefinition> {
        Arc::new(Self(Identifier::parse(identifier).unwrap()))
    }
}

impl GeyserEntityDefinition for MockDefinition {
    fn identifier(&self) -> &Identifier {
        &self.0
    }
    fn properties(&self) -> Arc<[EntityPropertyDescriptor]> {
        Arc::new([])
    }
    fn vanilla(&self) -> bool {
        false
    }
    fn registered(&self) -> bool {
        true
    }
}

/// An entity that keeps what it is told
#[derive(Default)]
pub struct MockEntity {
    pub definition: Option<Arc<dyn GeyserEntityDefinition>>,
    pub overrides: Mutex<HashMap<Identifier, GeyserEntityDataValue>>,
    /// The property updates, and whether they were immediate
    pub batches: Mutex<Vec<(Vec<EntityPropertyUpdate>, bool)>>,
}

impl GeyserEntity for MockEntity {
    fn java_id(&self) -> i32 {
        1
    }
    fn geyser_id(&self) -> u64 {
        2
    }
    fn uuid(&self) -> Option<Uuid> {
        None
    }
    fn definition(&self) -> Arc<dyn GeyserEntityDefinition> {
        self.definition.clone().expect("the test gives no definition")
    }
    fn position(&self) -> Vector3f {
        Vector3f::ZERO
    }
    fn vehicle(&self) -> Option<Arc<dyn GeyserEntity>> {
        None
    }
    fn passengers(&self) -> Vec<Arc<dyn GeyserEntity>> {
        Vec::new()
    }
    fn data_value(&self, data_type: &Identifier) -> Result<Option<GeyserEntityDataValue>, String> {
        self.data_override(data_type)
    }
    fn data_override(&self, data_type: &Identifier) -> Result<Option<GeyserEntityDataValue>, String> {
        Ok(self.overrides.lock().get(data_type).cloned())
    }
    fn set_data_override(&self, data_type: &Identifier, value: Option<GeyserEntityDataValue>) -> Result<(), String> {
        let mut overrides = self.overrides.lock();
        match value {
            Some(value) => overrides.insert(data_type.clone(), value),
            None => overrides.remove(data_type),
        };
        Ok(())
    }
    fn update_properties(&self, updates: Vec<EntityPropertyUpdate>, immediate: bool) -> Result<(), String> {
        self.batches.lock().push((updates, immediate));
        Ok(())
    }
}
