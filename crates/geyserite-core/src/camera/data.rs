//! Camera data API
//!
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraData.java

use std::collections::HashSet;
use uuid::Uuid;

use super::{CameraFade, CameraPerspective, CameraPosition, CameraShake, GuiElement};

/// Camera data interface for controlling client camera behavior
///
/// Ported from: org/geysermc/geyser/api/bedrock/camera/CameraData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraData.java
pub trait CameraData: Send + Sync {
    /// Send a camera fade instruction to the client
    ///
    /// If an existing camera fade is already in progress, the current fade will be prolonged.
    /// To stop a fade early, use `clear_camera_instructions()`.
    fn send_camera_fade(&mut self, fade: CameraFade);

    /// Send a camera position instruction to the client
    ///
    /// If an existing camera movement is already in progress,
    /// the final camera position will be the one of the latest instruction.
    fn send_camera_position(&mut self, position: CameraPosition);

    /// Stop all sent camera instructions (fades, movements, and perspective locks)
    ///
    /// This will not stop any camera shakes/input locks/fog effects.
    fn clear_camera_instructions(&mut self);

    /// Force a camera perspective on the client
    ///
    /// This will prevent the client from changing their camera perspective until unlocked.
    /// Note: You cannot force a client into a free camera perspective with this method.
    fn force_camera_perspective(&mut self, perspective: CameraPerspective);

    /// Get the currently forced camera perspective, if any
    fn forced_camera_perspective(&self) -> Option<CameraPerspective>;

    /// Shake the client's camera
    ///
    /// # Arguments
    /// * `intensity` - The intensity of the shake (max total intensity is 4)
    /// * `duration` - The time in seconds that the shake will occur for
    /// * `shake_type` - The type of shake
    fn shake_camera(&mut self, intensity: f32, duration: f32, shake_type: CameraShake);

    /// Stop all camera shakes of any type
    fn stop_camera_shake(&mut self);

    /// Add fog IDs to the fog cache and send to client
    ///
    /// Fog IDs can be found at: https://wiki.bedrock.dev/documentation/fog-ids.html
    fn send_fog(&mut self, fog_namespaces: &[String]);

    /// Remove fog IDs from the fog cache
    ///
    /// If empty, all fog IDs will be removed.
    fn remove_fog(&mut self, fog_namespaces: &[String]);

    /// Get all currently applied fog effects
    fn fog_effects(&self) -> HashSet<String>;

    /// Lock or unlock the client's camera
    ///
    /// To ensure the camera is only unlocked when all locks are released,
    /// you must supply a UUID when using this method.
    ///
    /// # Arguments
    /// * `lock` - Whether to lock the camera
    /// * `owner` - The owner of the lock, represented with a UUID
    ///
    /// # Returns
    /// Whether the camera is locked after this method call
    fn lock_camera(&mut self, lock: bool, owner: Uuid) -> bool;

    /// Check if the client's camera is locked
    fn is_camera_locked(&self) -> bool;

    /// Hide GUI elements on the client's side
    fn hide_elements(&mut self, elements: &[GuiElement]);

    /// Reset GUI elements on the client's side
    ///
    /// This makes the client decide on its own whether to show or hide the element.
    fn reset_elements(&mut self, elements: Option<&[GuiElement]>);

    /// Check if a GUI element is currently hidden
    fn is_hud_element_hidden(&self, element: GuiElement) -> bool;

    /// Get all currently hidden GUI elements
    fn hidden_elements(&self) -> HashSet<GuiElement>;
}

/// Default implementation holder for camera data
#[derive(Debug, Default)]
pub struct CameraDataHolder {
    /// Currently forced perspective
    forced_perspective: Option<CameraPerspective>,
    /// Active fog effects
    fog_effects: HashSet<String>,
    /// Camera lock owners
    camera_locks: HashSet<Uuid>,
    /// Hidden GUI elements
    hidden_elements: HashSet<GuiElement>,
}

impl CameraDataHolder {
    /// Create a new camera data holder
    pub fn new() -> Self {
        Self::default()
    }

    /// Get the forced perspective
    pub fn forced_perspective(&self) -> Option<CameraPerspective> {
        self.forced_perspective
    }

    /// Set the forced perspective
    pub fn set_forced_perspective(&mut self, perspective: Option<CameraPerspective>) {
        self.forced_perspective = perspective;
    }

    /// Add a fog effect
    pub fn add_fog(&mut self, fog: String) {
        self.fog_effects.insert(fog);
    }

    /// Remove a fog effect
    pub fn remove_fog(&mut self, fog: &str) -> bool {
        self.fog_effects.remove(fog)
    }

    /// Clear all fog effects
    pub fn clear_fog(&mut self) {
        self.fog_effects.clear();
    }

    /// Get fog effects
    pub fn fog_effects(&self) -> &HashSet<String> {
        &self.fog_effects
    }

    /// Add a camera lock
    pub fn add_camera_lock(&mut self, owner: Uuid) {
        self.camera_locks.insert(owner);
    }

    /// Remove a camera lock
    pub fn remove_camera_lock(&mut self, owner: &Uuid) -> bool {
        self.camera_locks.remove(owner)
    }

    /// Check if camera is locked
    pub fn is_camera_locked(&self) -> bool {
        !self.camera_locks.is_empty()
    }

    /// Hide an element
    pub fn hide_element(&mut self, element: GuiElement) {
        self.hidden_elements.insert(element);
    }

    /// Show an element (remove from hidden)
    pub fn show_element(&mut self, element: &GuiElement) -> bool {
        self.hidden_elements.remove(element)
    }

    /// Clear all hidden elements
    pub fn clear_hidden_elements(&mut self) {
        self.hidden_elements.clear();
    }

    /// Check if element is hidden
    pub fn is_element_hidden(&self, element: &GuiElement) -> bool {
        self.hidden_elements.contains(element)
    }

    /// Get hidden elements
    pub fn hidden_elements(&self) -> &HashSet<GuiElement> {
        &self.hidden_elements
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_camera_data_holder() {
        let mut holder = CameraDataHolder::new();

        // Test forced perspective
        assert!(holder.forced_perspective().is_none());
        holder.set_forced_perspective(Some(CameraPerspective::FirstPerson));
        assert_eq!(holder.forced_perspective(), Some(CameraPerspective::FirstPerson));

        // Test fog effects
        holder.add_fog("minecraft:fog_hell".to_string());
        assert!(holder.fog_effects().contains("minecraft:fog_hell"));
        holder.remove_fog("minecraft:fog_hell");
        assert!(!holder.fog_effects().contains("minecraft:fog_hell"));

        // Test camera locks
        let uuid = Uuid::new_v4();
        assert!(!holder.is_camera_locked());
        holder.add_camera_lock(uuid);
        assert!(holder.is_camera_locked());
        holder.remove_camera_lock(&uuid);
        assert!(!holder.is_camera_locked());
    }
}
