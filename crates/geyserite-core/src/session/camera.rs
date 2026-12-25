//! What a player sees: the camera, the fog and the parts of the HUD
//!
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraData.java
//! Ported from: org/geysermc/geyser/impl/camera/CameraDefinitions.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/impl/camera/GeyserCameraData.java

use std::collections::HashSet;

use bedrock_protocol_rs::packet::{
    CameraAudioListener, CameraEase, CameraEaseData, CameraFadeColor, CameraFadeInstruction, CameraFadeTimeData,
    CameraInstructionPacket, CameraPreset, CameraSetInstruction, CameraShakeAction, CameraShakePacket,
    CameraShakeType, HudElement, HudVisibility, PlayerFogPacket, SetHudPacket,
};
use bedrock_protocol_rs::types::{Vector2f, Vector3f};
use geyserite_api::{
    CameraData, CameraEaseType, CameraError, CameraFade, CameraPerspective, CameraPosition, CameraShake, GuiElement,
};
use uuid::Uuid;

use crate::input::InputLocksFlag;
use crate::session::GeyserSession;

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
    perspective: Option<CameraPerspective>,
    /// In the order they were added
    fog: Vec<String>,
    lock_owners: HashSet<Uuid>,
    hidden_elements: HashSet<GuiElement>,
}

/// The cameras that the client knows. A camera is sent as its place in this list.
pub fn camera_presets() -> Vec<CameraPreset> {
    let vanilla = [
        CameraPerspective::FirstPerson,
        CameraPerspective::Free,
        CameraPerspective::ThirdPerson,
        CameraPerspective::ThirdPersonFront,
    ];
    let vanilla = vanilla
        .map(|perspective| CameraPreset { identifier: perspective.id().to_string(), ..Default::default() });
    let free = [
        ("geyser:free_audio", CameraAudioListener::Player, false),
        ("geyser:free_effects", CameraAudioListener::Camera, true),
        ("geyser:free_audio_effects", CameraAudioListener::Player, true),
    ];
    let free = free.map(|(identifier, listener, play_effect)| CameraPreset {
        identifier: identifier.to_string(),
        parent_preset: CameraPerspective::Free.id().to_string(),
        listener: Some(listener),
        play_effect: Some(play_effect),
        ..Default::default()
    });
    vanilla.into_iter().chain(free).collect()
}

/// The free camera with what the player should hear and see
fn free_preset(audio: bool, effects: bool) -> i32 {
    match (audio, effects) {
        (false, false) => CameraPerspective::Free as i32,
        (true, false) => 4,
        (false, true) => 5,
        (true, true) => 6,
    }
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

fn hud_packet(elements: &[GuiElement], visibility: HudVisibility) -> SetHudPacket {
    SetHudPacket { elements: elements.iter().map(|element| HUD_ELEMENTS[element.id() as usize]).collect(), visibility }
}

impl CameraData for GeyserSession {
    fn send_camera_fade(&self, fade: &CameraFade) {
        self.send_packet(&CameraInstructionPacket {
            fade_instruction: Some(fade_instruction(fade)),
            ..Default::default()
        });
    }

    fn send_camera_position(&self, position: &CameraPosition) {
        // Movements only work with the free preset
        self.camera.lock().perspective = Some(CameraPerspective::Free);
        let preset = free_preset(position.player_position_for_audio(), position.render_player_effects());
        self.send_packet(&CameraInstructionPacket {
            set_instruction: Some(CameraSetInstruction {
                preset_id: preset,
                ease: position
                    .ease_type()
                    .map(|ease| CameraEaseData { ease_type: to_ease(ease), time: position.ease_seconds() }),
                pos: Some(to_vector(position.position())),
                rot: Some(Vector2f::new(position.rotation_x() as f32, position.rotation_y() as f32)),
                facing: position.facing_position().map(to_vector),
                ..Default::default()
            }),
            fade_instruction: position.camera_fade().as_ref().map(fade_instruction),
            ..Default::default()
        });
    }

    fn clear_camera_instructions(&self) {
        self.camera.lock().perspective = None;
        self.send_packet(&CameraInstructionPacket { clear: Some(true), ..Default::default() });
    }

    fn force_camera_perspective(&self, perspective: CameraPerspective) -> Result<(), CameraError> {
        if self.forced_camera_perspective() == Some(perspective) {
            return Ok(());
        }
        if perspective == CameraPerspective::Free {
            return Err(CameraError::StationaryCamera);
        }
        self.camera.lock().perspective = Some(perspective);
        let set = CameraSetInstruction { preset_id: perspective as i32, ..Default::default() };
        self.send_packet(&CameraInstructionPacket { set_instruction: Some(set), ..Default::default() });
        Ok(())
    }

    fn forced_camera_perspective(&self) -> Option<CameraPerspective> {
        self.camera.lock().perspective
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
mod tests {
    use bedrock_protocol_rs::packet::UpdateClientInputLocksPacket;
    use geyserite_protocol_java::packets::common::GameMode;

    use super::*;

    async fn session() -> GeyserSession {
        let session = GeyserSession::for_test().await;
        session.set_sent_spawn_packet(true);
        session
    }

    #[tokio::test]
    async fn spectators_have_less_on_their_hud() {
        let session = GeyserSession::for_test().await;
        let set = |mode: GameMode| {
            session.set_game_mode(mode.id() as u32);
            session.take_sent::<SetHudPacket>()
        };
        // It waits for the start of the game
        assert!(set(GameMode::Spectator).is_empty());
        assert!(session.is_hud_element_hidden(GuiElement::HEALTH));
        session.set_sent_spawn_packet(true);

        let reset = set(GameMode::Survival);
        assert_eq!(reset[0].visibility, HudVisibility::Reset);
        assert_eq!(reset[0].elements.len(), 8);
        assert!(session.hidden_elements().is_empty());
        assert!(set(GameMode::Creative).is_empty());

        let hidden = set(GameMode::Spectator);
        assert_eq!(hidden[0].visibility, HudVisibility::Hide);
        assert!(hidden[0].elements.contains(&HudElement::FoodBar));
        assert!(!hidden[0].elements.contains(&HudElement::Hotbar));
        assert!(set(GameMode::Spectator).is_empty());

        session.reset_elements(&[]);
        assert_eq!(session.take_sent::<SetHudPacket>()[0].elements.len(), HUD_ELEMENTS.len());
        assert!(session.hidden_elements().is_empty());
    }

    #[tokio::test]
    async fn the_camera_moves_and_fades() {
        let session = session().await;
        let fade = CameraFade::new([255, 0, 51], 1.0, 2.0, 3.0).unwrap();
        let position = CameraPosition::new(geyserite_api::Vector3f::new(1.0, 2.0, 3.0))
            .with_rotation(45, 180)
            .and_then(|position| position.with_ease(Some(CameraEaseType::EaseOutBack), 2.0))
            .unwrap()
            .with_player_position_for_audio()
            .with_camera_fade(fade);
        session.send_camera_position(&position);
        let sent = session.take_sent::<CameraInstructionPacket>().remove(0);
        let set = sent.set_instruction.unwrap();
        assert_eq!(camera_presets()[set.preset_id as usize].identifier, "geyser:free_audio");
        assert_eq!(set.ease, Some(CameraEaseData { ease_type: CameraEase::EaseOutBack, time: 2.0 }));
        assert_eq!((set.pos, set.facing), (Some(Vector3f::new(1.0, 2.0, 3.0)), None));
        assert_eq!(set.rot, Some(Vector2f::new(45.0, 180.0)));
        let fade = sent.fade_instruction.unwrap();
        assert_eq!(fade.color, Some(CameraFadeColor { r: 1.0, g: 0.0, b: 0.2 }));
        assert_eq!(fade.time_data.unwrap().wait_time, 2.0);
        assert_eq!(session.forced_camera_perspective(), Some(CameraPerspective::Free));

        session.clear_camera_instructions();
        assert_eq!(session.take_sent::<CameraInstructionPacket>()[0].clear, Some(true));
        assert_eq!(session.forced_camera_perspective(), None);
    }

    #[tokio::test]
    async fn a_perspective_is_forced_once() {
        let session = session().await;
        assert_eq!(session.force_camera_perspective(CameraPerspective::Free), Err(CameraError::StationaryCamera));
        for _ in 0..2 {
            session.force_camera_perspective(CameraPerspective::ThirdPersonFront).unwrap();
        }
        let sent = session.take_sent::<CameraInstructionPacket>();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].set_instruction.as_ref().unwrap().preset_id, 3);
    }

    #[tokio::test]
    async fn fog_adds_up() {
        let session = session().await;
        session.send_fog(&["a", "b"]);
        session.send_fog(&["b", "c"]);
        session.remove_fog(&["a"]);
        session.remove_fog(&[]);
        let sent: Vec<_> = session.take_sent::<PlayerFogPacket>().into_iter().map(|packet| packet.fog_stack).collect();
        assert_eq!(sent, [vec!["a", "b"], vec!["a", "b", "c"], vec!["b", "c"], vec![]]);
        assert!(session.fog_effects().is_empty());
    }

    #[tokio::test]
    async fn the_camera_is_locked_until_nobody_locks_it() {
        let session = session().await;
        let [a, b] = [Uuid::from_u128(1), Uuid::from_u128(2)];
        assert!(session.lock_camera(true, a));
        assert!(session.lock_camera(true, b));
        assert!(session.lock_camera(false, a));
        assert!(!session.lock_camera(false, b));
        assert!(!session.is_camera_locked());
        let sent = session.take_sent::<UpdateClientInputLocksPacket>();
        let locks: Vec<_> = sent.iter().map(|packet| packet.lock_component_data).collect();
        assert_eq!(locks, [InputLocksFlag::Camera.offset(), 0]);
    }

    #[tokio::test]
    async fn the_camera_shakes() {
        let session = session().await;
        session.shake_camera(2.0, 1.5, CameraShake::Rotational);
        session.stop_camera_shake();
        let sent = session.take_sent::<CameraShakePacket>();
        assert_eq!((sent[0].intensity, sent[0].duration), (2.0, 1.5));
        assert_eq!((sent[0].shake_type, sent[0].shake_action), (CameraShakeType::Rotational, CameraShakeAction::Add));
        assert_eq!(sent[1].shake_action, CameraShakeAction::Stop);
    }
}
