//! Camera data cache
//!
//! Ported from: org/geysermc/geyser/session/GeyserCameraData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserCameraData.java

/// Manages camera state for a Geyser session
pub struct GeyserCameraData {
    camera_locked: bool,
    camera_position: Option<(f32, f32, f32)>,
    camera_rotation: Option<(f32, f32)>,
}

impl GeyserCameraData {
    pub fn new() -> Self {
        Self {
            camera_locked: false,
            camera_position: None,
            camera_rotation: None,
        }
    }

    pub fn is_camera_locked(&self) -> bool {
        self.camera_locked
    }

    pub fn set_camera_locked(&mut self, locked: bool) {
        self.camera_locked = locked;
    }

    pub fn get_camera_position(&self) -> Option<(f32, f32, f32)> {
        self.camera_position
    }

    pub fn set_camera_position(&mut self, x: f32, y: f32, z: f32) {
        self.camera_position = Some((x, y, z));
    }

    pub fn get_camera_rotation(&self) -> Option<(f32, f32)> {
        self.camera_rotation
    }

    pub fn set_camera_rotation(&mut self, yaw: f32, pitch: f32) {
        self.camera_rotation = Some((yaw, pitch));
    }

    pub fn clear_camera(&mut self) {
        self.camera_locked = false;
        self.camera_position = None;
        self.camera_rotation = None;
    }
}

impl Default for GeyserCameraData {
    fn default() -> Self {
        Self::new()
    }
}
