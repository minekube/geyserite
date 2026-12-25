//! What a player sees: the camera, the fog and the parts of the HUD
//!
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/impl/camera/GeyserCameraData.java

use std::collections::HashSet;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    CameraEase, CameraFadeColor, CameraFadeInstruction, CameraFadeTimeData, CameraShakeAction, CameraShakePacket,
    CameraShakeType, HudElement, HudVisibility, PlayerFogPacket, SetHudPacket,
};
use bedrock_protocol_rs::types::{Vector2f, Vector3f};
use geyserite_api::{
    AnimationFinished, CameraAnimation, CameraControlScheme, CameraData, CameraEaseType, CameraError, CameraFade,
    CameraPerspective, CameraPosition, CameraPreset, CameraSet, CameraShake, GeyserEntity, GuiElement,
    Identifier,
};
use uuid::Uuid;

use crate::input::InputLocksFlag;
use crate::session::GeyserSession;

mod presets;
mod view;

pub(crate) use presets::SPECTATOR;
use view::Bindings;

/// Spectators don't have these on Java Edition
const SPECTATOR_HIDDEN_ELEMENTS: [GuiElement; 8] = [
    GuiElement::AIR_BUBBLES_BAR,
    GuiElement::ARMOR,
    GuiElement::HEALTH,
    GuiElement::FOOD_BAR,
    GuiElement::PROGRESS_BAR,
    GuiElement::TOOL_TIPS,
    GuiElement::PAPER_DOLL,
    GuiElement::VEHICLE_HEALTH,
];

const HUD_ELEMENTS: [HudElement; 13] = [
    HudElement::PaperDoll,
    HudElement::Armor,
    HudElement::ToolTips,
    HudElement::TouchControls,
    HudElement::Crosshair,
    HudElement::Hotbar,
    HudElement::Health,
    HudElement::ProgressBar,
    HudElement::FoodBar,
    HudElement::AirBubblesBar,
    HudElement::VehicleHealth,
    HudElement::EffectsBar,
    HudElement::ItemTextPopup,
];

/// What the server or an extension changed for the player
#[derive(Default)]
pub(crate) struct GeyserCameraData {
    view: view::ViewState,
    /// In the order they were added
    fog: Vec<String>,
    lock_owners: HashSet<Uuid>,
    hidden_elements: HashSet<GuiElement>,
}

fn fade_instruction(fade: &CameraFade) -> CameraFadeInstruction {
    let [r, g, b] = fade.color().map(|color| f32::from(color) / 255.0);
    CameraFadeInstruction {
        color: Some(CameraFadeColor { r, g, b }),
        time_data: Some(CameraFadeTimeData {
            fade_in_time: fade.fade_in_seconds(),
            wait_time: fade.fade_hold_seconds(),
            fade_out_time: fade.fade_out_seconds(),
        }),
    }
}

fn to_vector(position: geyserite_api::Vector3f) -> Vector3f {
    Vector3f::new(position.x, position.y, position.z)
}

fn to_vector2(vector: geyserite_api::Vector2f) -> Vector2f {
    Vector2f::new(vector.x, vector.y)
}

fn hud_packet(elements: &[GuiElement], visibility: HudVisibility) -> SetHudPacket {
    SetHudPacket { elements: elements.iter().map(|element| HUD_ELEMENTS[element.id() as usize]).collect(), visibility }
}

impl CameraData for GeyserSession {
    fn send_camera_fade(&self, fade: &CameraFade) {
        self.camera_view().send_fade(fade);
    }

    fn send_camera_position(&self, position: &CameraPosition) -> Result<(), CameraError> {
        let mut view = self.camera_view();
        // Movements only work with the free preset
        let set = view.free_set(position.player_position_for_audio(), position.render_player_effects());
        let mut set = set.with_position(position.position())?;
        if let Some(ease_type) = position.ease_type() {
            set = set.with_ease(ease_type, position.ease_seconds())?;
        }
        set = match position.facing_position() {
            Some(facing) => set.with_facing(facing)?,
            None => set.with_rotation(position.rotation_x() as f32, position.rotation_y() as f32)?,
        };
        if let Some(fade) = position.camera_fade() {
            set = set.with_fade(fade);
        }
        view.set_camera(set.into(), Bindings::default())
    }

    fn clear_camera_instructions(&self) {
        self.camera_view().clear();
    }

    fn force_camera_perspective(&self, perspective: CameraPerspective) -> Result<(), CameraError> {
        self.camera_view().force_perspective(perspective)
    }

    fn forced_camera_perspective(&self) -> Option<CameraPerspective> {
        self.camera_view().forced_perspective()
    }

    fn shake_camera(&self, intensity: f32, duration: f32, shake: CameraShake) {
        let shake_type = match shake {
            CameraShake::Positional => CameraShakeType::Positional,
            CameraShake::Rotational => CameraShakeType::Rotational,
        };
        self.send_packet(&CameraShakePacket { intensity, duration, shake_type, shake_action: CameraShakeAction::Add });
    }

    fn stop_camera_shake(&self) {
        // This stops shakes of every type
        self.send_packet(&CameraShakePacket { shake_action: CameraShakeAction::Stop, ..Default::default() });
    }

    fn send_fog(&self, ids: &[&str]) {
        let fog_stack = {
            let fog = &mut self.camera.lock().fog;
            for id in ids {
                if !fog.iter().any(|known| known == id) {
                    fog.push(id.to_string());
                }
            }
            fog.clone()
        };
        self.send_packet(&PlayerFogPacket { fog_stack });
    }

    fn remove_fog(&self, ids: &[&str]) {
        let fog_stack = {
            let fog = &mut self.camera.lock().fog;
            fog.retain(|known| !ids.is_empty() && !ids.contains(&known.as_str()));
            fog.clone()
        };
        self.send_packet(&PlayerFogPacket { fog_stack });
    }

    fn fog_effects(&self) -> HashSet<String> {
        self.camera.lock().fog.iter().cloned().collect()
    }

    fn lock_camera(&self, lock: bool, owner: Uuid) -> bool {
        let locked = {
            let owners = &mut self.camera.lock().lock_owners;
            if lock {
                owners.insert(owner);
            } else {
                owners.remove(&owner);
            }
            !owners.is_empty()
        };
        self.set_input_lock(InputLocksFlag::Camera, locked);
        self.update_input_locks();
        locked
    }

    fn is_camera_locked(&self) -> bool {
        !self.camera.lock().lock_owners.is_empty()
    }

    fn hide_elements(&self, elements: &[GuiElement]) {
        self.camera.lock().hidden_elements.extend(elements);
        // Players can already be a spectator when they join
        self.queue_post_start_game_packet(&hud_packet(elements, HudVisibility::Hide));
    }

    fn reset_elements(&self, elements: &[GuiElement]) {
        {
            let hidden = &mut self.camera.lock().hidden_elements;
            hidden.retain(|element| !elements.is_empty() && !elements.contains(element));
        }
        let mut packet = hud_packet(elements, HudVisibility::Reset);
        if elements.is_empty() {
            packet.elements = HUD_ELEMENTS.to_vec();
        }
        self.send_packet(&packet);
    }

    fn is_hud_element_hidden(&self, element: GuiElement) -> bool {
        self.camera.lock().hidden_elements.contains(&element)
    }

    fn hidden_elements(&self) -> HashSet<GuiElement> {
        self.camera.lock().hidden_elements.clone()
    }

    fn set_camera(&self, camera: CameraSet) -> Result<(), CameraError> {
        let bindings = Bindings::find(self, camera.look_at(), camera.attached_to())?;
        self.camera_view().set_camera(camera, bindings)
    }

    fn look_at(&self, entity: Option<Arc<dyn GeyserEntity>>) -> Result<(), CameraError> {
        let bindings = Bindings::find(self, entity.as_ref(), None)?;
        self.camera_view().look_at(entity, None, bindings)
    }

    fn look_at_offset(
        &self,
        entity: Arc<dyn GeyserEntity>,
        offset: geyserite_api::Vector3f,
    ) -> Result<(), CameraError> {
        let bindings = Bindings::find(self, Some(&entity), None)?;
        self.camera_view().look_at(Some(entity), Some(offset), bindings)
    }

    fn attach_to(&self, entity: Option<Arc<dyn GeyserEntity>>) -> Result<(), CameraError> {
        let bindings = Bindings::find(self, None, entity.as_ref())?;
        self.camera_view().attach_to(entity, bindings)
    }

    fn set_fov(&self, fov: Option<f32>) -> Result<(), CameraError> {
        self.camera_view().set_fov(fov, None)
    }

    fn ease_fov(&self, fov: f32, ease_type: CameraEaseType, seconds: f32) -> Result<(), CameraError> {
        self.camera_view().set_fov(Some(fov), Some((ease_type, seconds)))
    }

    fn set_control_scheme(&self, scheme: Option<CameraControlScheme>) {
        self.camera_view().set_control_scheme(scheme);
    }

    fn play_animation(&self, animation: &CameraAnimation) -> Result<AnimationFinished, CameraError> {
        self.camera_view().play(animation)
    }

    fn play_registered_animation(&self, animation: &Identifier) -> Result<AnimationFinished, CameraError> {
        self.camera_view().play_registered(animation)
    }

    fn is_animation_playing(&self) -> bool {
        self.camera_view().is_animation_playing()
    }

    fn is_fading(&self) -> bool {
        self.camera_view().is_fading()
    }

    fn current_preset(&self) -> Option<CameraPreset> {
        self.camera_view().current_preset()
    }

    fn current_set(&self) -> Option<CameraSet> {
        self.camera_view().current_set()
    }

    fn attached_entity(&self) -> Option<Arc<dyn GeyserEntity>> {
        self.camera_view().attached_entity()
    }

    fn looking_at(&self) -> Option<Arc<dyn GeyserEntity>> {
        self.camera_view().looking_at()
    }

    fn fov(&self) -> Option<f32> {
        self.camera_view().fov()
    }

    fn control_scheme(&self) -> Option<CameraControlScheme> {
        self.camera_view().control_scheme()
    }
}

impl GeyserSession {
    /// Ported from: `GeyserCameraData.handleGameModeChange`
    pub(crate) fn update_spectator_hud(&self, was_spectator: bool, is_spectator: bool) {
        match (was_spectator, is_spectator) {
            (false, true) => self.hide_elements(&SPECTATOR_HIDDEN_ELEMENTS),
            (true, false) => self.reset_elements(&SPECTATOR_HIDDEN_ELEMENTS),
            _ => {}
        }
    }
}

fn to_ease(ease: CameraEaseType) -> CameraEase {
    match ease {
        CameraEaseType::Linear => CameraEase::Linear,
        CameraEaseType::Spring => CameraEase::Spring,
        CameraEaseType::EaseInSine => CameraEase::EaseInSine,
        CameraEaseType::EaseOutSine => CameraEase::EaseOutSine,
        CameraEaseType::EaseInOutSine => CameraEase::EaseInOutSine,
        CameraEaseType::EaseInQuad => CameraEase::EaseInQuad,
        CameraEaseType::EaseOutQuad => CameraEase::EaseOutQuad,
        CameraEaseType::EaseInOutQuad => CameraEase::EaseInOutQuad,
        CameraEaseType::EaseInCubic => CameraEase::EaseInCubic,
        CameraEaseType::EaseOutCubic => CameraEase::EaseOutCubic,
        CameraEaseType::EaseInOutCubic => CameraEase::EaseInOutCubic,
        CameraEaseType::EaseInQuart => CameraEase::EaseInQuart,
        CameraEaseType::EaseOutQuart => CameraEase::EaseOutQuart,
        CameraEaseType::EaseInOutQuart => CameraEase::EaseInOutQuart,
        CameraEaseType::EaseInQuint => CameraEase::EaseInQuint,
        CameraEaseType::EaseOutQuint => CameraEase::EaseOutQuint,
        CameraEaseType::EaseInOutQuint => CameraEase::EaseInOutQuint,
        CameraEaseType::EaseInExpo => CameraEase::EaseInExpo,
        CameraEaseType::EaseOutExpo => CameraEase::EaseOutExpo,
        CameraEaseType::EaseInOutExpo => CameraEase::EaseInOutExpo,
        CameraEaseType::EaseInCirc => CameraEase::EaseInCirc,
        CameraEaseType::EaseOutCirc => CameraEase::EaseOutCirc,
        CameraEaseType::EaseInOutCirc => CameraEase::EaseInOutCirc,
        CameraEaseType::EaseInBack => CameraEase::EaseInBack,
        CameraEaseType::EaseOutBack => CameraEase::EaseOutBack,
        CameraEaseType::EaseInOutBack => CameraEase::EaseInOutBack,
        CameraEaseType::EaseInElastic => CameraEase::EaseInElastic,
        CameraEaseType::EaseOutElastic => CameraEase::EaseOutElastic,
        CameraEaseType::EaseInOutElastic => CameraEase::EaseInOutElastic,
        CameraEaseType::EaseInBounce => CameraEase::EaseInBounce,
        CameraEaseType::EaseOutBounce => CameraEase::EaseOutBounce,
        CameraEaseType::EaseInOutBounce => CameraEase::EaseInOutBounce,
    }
}

#[cfg(test)]
mod tests;
