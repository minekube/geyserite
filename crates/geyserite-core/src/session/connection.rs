//! A session as extensions see it
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/c1372cfba/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{InputMode as BedrockInputMode, ToastRequestPacket};
use geyserite_api::{
    BedrockPlatform, CameraData, CommandSource, EntityData, Form, GeyserConnection, GeyserPlayerEntity, InputMode,
    Network, UiProfile,
};
use uuid::Uuid;

use super::GeyserSession;
use crate::auth::{DeviceOS, UIProfile};
use crate::entity::class::AvatarEntity;
use crate::entity::EntityApiView;
use crate::skin::manager::send_skin_packet;
use crate::skin::{provider, Avatar, Cape, Skin, SkinData, SkinGeometry};
use crate::telemetry::EndReason;

pub struct SessionConnection {
    session: Arc<GeyserSession>,
}

impl SessionConnection {
    pub fn new(session: Arc<GeyserSession>) -> Self {
        Self { session }
    }

    /// The same, for everything that extensions keep
    pub fn shared(session: Arc<GeyserSession>) -> Arc<dyn GeyserConnection> {
        Arc::new(Self::new(session))
    }

    pub(crate) fn session(&self) -> &GeyserSession {
        &self.session
    }
}

impl CommandSource for SessionConnection {
    fn name(&self) -> String {
        self.session.name()
    }

    fn send_message(&self, message: &str) {
        self.session.send_message(message);
    }

    /// As in Java
    fn is_console(&self) -> bool {
        false
    }

    fn player_uuid(&self) -> Option<Uuid> {
        Some(self.uuid())
    }

    fn connection(&self) -> Option<Arc<dyn GeyserConnection>> {
        Some(Self::shared(self.session.clone()))
    }

    fn locale(&self) -> String {
        self.session.locale()
    }

    fn has_permission(&self, permission: &str) -> bool {
        self.session.has_permission(permission)
    }
}

impl GeyserConnection for SessionConnection {
    fn uuid(&self) -> Uuid {
        self.session.player_entity().base().uuid()
    }

    fn xuid(&self) -> Option<String> {
        self.session.xuid()
    }

    fn bedrock_username(&self) -> String {
        self.session.bedrock_username()
    }

    fn java_username(&self) -> Option<String> {
        self.session.java_username()
    }

    fn version(&self) -> String {
        self.session.client_data().map_or_else(|| "unknown".to_owned(), |data| data.game_version)
    }

    fn protocol_version(&self) -> i32 {
        self.session.protocol_version()
    }

    fn platform(&self) -> BedrockPlatform {
        match self.session.client_data().map(|data| data.device_os).unwrap_or_default() {
            DeviceOS::Unknown => BedrockPlatform::Unknown,
            DeviceOS::Android => BedrockPlatform::Google,
            DeviceOS::iOS => BedrockPlatform::Ios,
            DeviceOS::OSX => BedrockPlatform::Osx,
            DeviceOS::FireOS => BedrockPlatform::Amazon,
            DeviceOS::GearVR => BedrockPlatform::GearVr,
            DeviceOS::Hololens => BedrockPlatform::Hololens,
            DeviceOS::Win10 => BedrockPlatform::Uwp,
            DeviceOS::Win32 => BedrockPlatform::Win32,
            DeviceOS::Dedicated => BedrockPlatform::Dedicated,
            DeviceOS::TVOS => BedrockPlatform::TvOs,
            DeviceOS::PlayStation => BedrockPlatform::Ps4,
            DeviceOS::NintendoSwitch => BedrockPlatform::Nx,
            DeviceOS::Xbox => BedrockPlatform::Xbox,
            DeviceOS::WindowsPhone => BedrockPlatform::WindowsPhone,
            DeviceOS::Linux => BedrockPlatform::Linux,
        }
    }

    fn language_code(&self) -> String {
        self.session.locale()
    }

    fn ui_profile(&self) -> UiProfile {
        match self.session.client_data().map(|data| data.ui_profile).unwrap_or_default() {
            UIProfile::Classic => UiProfile::Classic,
            UIProfile::Pocket => UiProfile::Pocket,
        }
    }

    fn input_mode(&self) -> InputMode {
        match self.session.input_cache().input_mode() {
            BedrockInputMode::Mouse => InputMode::KeyboardMouse,
            BedrockInputMode::Touch => InputMode::Touch,
            BedrockInputMode::Gamepad | BedrockInputMode::GamePadAndMouse => InputMode::Controller,
            BedrockInputMode::Undefined | BedrockInputMode::MotionController | BedrockInputMode::Count => {
                InputMode::Unknown
            }
        }
    }

    /// Java doesn't know it either and returns false
    fn is_linked(&self) -> bool {
        false
    }

    fn is_connected(&self) -> bool {
        !self.session.is_closed()
    }

    fn disconnect(&self, reason: &str) {
        self.session.telemetry().ends_because(EndReason::Extension);
        self.session.disconnect(reason);
    }

    fn camera(&self) -> &dyn CameraData {
        &*self.session
    }

    fn entities(&self) -> &dyn EntityData {
        &*self.session
    }

    fn network(&self) -> &dyn Network {
        self
    }

    fn ping(&self) -> i32 {
        self.session.ping().try_into().unwrap_or(i32::MAX)
    }

    fn send_form(&self, form: Form) {
        self.session.send_form(form.for_context(|session: &Arc<GeyserSession>| Self::shared(session.clone())));
    }

    fn has_form_open(&self) -> bool {
        self.session.has_form_open()
    }

    fn close_form(&self) {
        self.session.close_form();
    }

    fn open_pause_screen_additions(&self) {
        self.session.open_pause_screen_additions();
    }

    fn open_quick_actions(&self) {
        self.session.open_quick_actions();
    }

    fn send_command(&self, command: &str) {
        self.session.send_command(command);
    }

    fn join_address(&self) -> Option<String> {
        self.session.join_address().map(|address| address.host)
    }

    fn join_port(&self) -> Option<u16> {
        self.session.join_address().map(|address| address.port)
    }

    fn send_skin(&self, player: Uuid, skin: &geyserite_api::SkinData) -> Result<(), String> {
        let geyserite_api::SkinData { skin, cape, geometry } = skin;
        for (name, image) in [("skin", &skin.skin_data), ("cape", &cape.cape_data)] {
            if provider::image_size(image.len()).is_none() {
                return Err(format!("The image of the {name} has {} bytes, which no size of Bedrock has", image.len()));
            }
        }
        if let Some(avatar) = self.find_avatar(player) {
            let shown = SkinData::new(
                Skin::with_failed(skin.texture_url.as_str(), skin.skin_data.as_slice(), skin.failed),
                Cape::with_failed(
                    cape.texture_url.as_str(),
                    cape.cape_id.as_str(),
                    cape.cape_data.as_slice(),
                    cape.failed,
                ),
                SkinGeometry::new(geometry.geometry_name.as_str(), geometry.geometry_data.as_str()),
            );
            send_skin_packet(&self.session, &avatar, &shown);
        }
        Ok(())
    }

    fn player_entity(&self) -> Arc<dyn GeyserPlayerEntity> {
        Arc::new(EntityApiView::own_player(&self.session))
    }

    fn request_offhand_swap(&self) {
        self.session.request_offhand_swap();
    }

    fn play_fab_id(&self) -> String {
        self.session.auth_chain_data().and_then(|data| data.identity.play_fab_id).unwrap_or_default()
    }

    fn send_toast(&self, title: &str, content: &str) {
        self.session.send_packet(&ToastRequestPacket::new(title, content));
    }

    fn transfer(&self, address: &str, port: u16) -> Result<(), String> {
        if address.trim().is_empty() {
            return Err("Server address cannot be blank".to_owned());
        }
        self.session.transfer(address, port);
        Ok(())
    }
}

impl SessionConnection {
    /// A player or mannequin, also if it is only in the tab list
    fn find_avatar(&self, uuid: Uuid) -> Option<Avatar> {
        if uuid == self.session.player_entity().base().uuid() {
            return Some(Avatar::own(&self.session));
        }
        let (entity, listed) = {
            let cache = self.session.entity_cache().read();
            (cache.get_entity_by_uuid(&uuid), cache.get_player(&uuid))
        };
        let entity = entity.filter(|entity| entity.class().is::<AvatarEntity>());
        let Some(entity) = entity else { return listed.map(|player| Avatar::listed(&player)) };
        let geyser_id = entity.geyser_id();
        let player = entity.as_player_arc().map(|player| Avatar::player(&player));
        Some(player.unwrap_or_else(|| Avatar::other(uuid, String::new(), geyser_id, None)))
    }
}

#[cfg(test)]
mod tests;
