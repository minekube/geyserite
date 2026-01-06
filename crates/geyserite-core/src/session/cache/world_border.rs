//! World border cache
//!
//! Ported from: org/geysermc/geyser/session/cache/WorldBorder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/WorldBorder.java
//!
//! Stores and manages the world border state for a session.
//! Updates boundary calculations when border properties change.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use parking_lot::RwLock;

/// Default world border size (practically infinite)
const DEFAULT_WORLD_BORDER_SIZE: f64 = 5.9999968e7;

/// World border cache
///
/// Stores the current world border state and computes boundaries.
pub struct WorldBorder {
    /// Center X coordinate
    center_x: RwLock<f64>,
    /// Center Z coordinate
    center_z: RwLock<f64>,
    /// Old diameter (before resize)
    old_diameter: RwLock<f64>,
    /// New/target diameter
    new_diameter: RwLock<f64>,
    /// Time in milliseconds to lerp from old to new diameter
    speed: RwLock<i64>,
    /// Warning delay in seconds before shrinking border hits player
    warning_delay: AtomicI32,
    /// Warning distance in blocks from border edge
    warning_blocks: AtomicI32,
    /// Absolute maximum size the border can reach
    absolute_max_size: AtomicI32,
    /// World coordinate scale (for Nether scaling)
    world_coordinate_scale: RwLock<f64>,
    /// Whether the border is currently resizing
    resizing: AtomicBool,
    /// Current diameter during resize animation
    current_diameter: RwLock<f64>,
    /// Time elapsed in resize animation
    last_updated_time: RwLock<i64>,

    // Computed boundaries
    min_x: RwLock<f64>,
    min_z: RwLock<f64>,
    max_x: RwLock<f64>,
    max_z: RwLock<f64>,
    warning_min_x: RwLock<f64>,
    warning_min_z: RwLock<f64>,
    warning_max_x: RwLock<f64>,
    warning_max_z: RwLock<f64>,
}

impl WorldBorder {
    /// Create a new world border with default values
    pub fn new() -> Self {
        let border = Self {
            center_x: RwLock::new(0.0),
            center_z: RwLock::new(0.0),
            old_diameter: RwLock::new(DEFAULT_WORLD_BORDER_SIZE),
            new_diameter: RwLock::new(DEFAULT_WORLD_BORDER_SIZE),
            speed: RwLock::new(0),
            warning_delay: AtomicI32::new(15),
            warning_blocks: AtomicI32::new(5),
            absolute_max_size: AtomicI32::new(29999984),
            world_coordinate_scale: RwLock::new(1.0),
            resizing: AtomicBool::new(false),
            current_diameter: RwLock::new(DEFAULT_WORLD_BORDER_SIZE),
            last_updated_time: RwLock::new(0),
            min_x: RwLock::new(0.0),
            min_z: RwLock::new(0.0),
            max_x: RwLock::new(0.0),
            max_z: RwLock::new(0.0),
            warning_min_x: RwLock::new(0.0),
            warning_min_z: RwLock::new(0.0),
            warning_max_x: RwLock::new(0.0),
            warning_max_z: RwLock::new(0.0),
        };
        border.update_boundaries();
        border
    }

    /// Set the center coordinates
    pub fn set_center(&self, x: f64, z: f64) {
        *self.center_x.write() = x;
        *self.center_z.write() = z;
        self.update_boundaries();
    }

    /// Get the center coordinates
    pub fn center(&self) -> (f64, f64) {
        (*self.center_x.read(), *self.center_z.read())
    }

    /// Set the old diameter (before resize)
    pub fn set_old_diameter(&self, diameter: f64) {
        *self.old_diameter.write() = diameter;
        self.update_boundaries();
    }

    /// Get the old diameter
    pub fn old_diameter(&self) -> f64 {
        *self.old_diameter.read()
    }

    /// Set the new/target diameter
    pub fn set_new_diameter(&self, diameter: f64) {
        *self.new_diameter.write() = diameter;
        self.update_boundaries();
    }

    /// Get the new diameter
    pub fn new_diameter(&self) -> f64 {
        *self.new_diameter.read()
    }

    /// Set the lerp speed (time in milliseconds)
    pub fn set_speed(&self, speed: i64) {
        *self.speed.write() = speed;
    }

    /// Get the lerp speed
    pub fn speed(&self) -> i64 {
        *self.speed.read()
    }

    /// Set the warning delay in seconds
    pub fn set_warning_delay(&self, delay: i32) {
        self.warning_delay.store(delay, Ordering::Release);
    }

    /// Get the warning delay
    pub fn warning_delay(&self) -> i32 {
        self.warning_delay.load(Ordering::Acquire)
    }

    /// Set the warning distance in blocks
    pub fn set_warning_blocks(&self, blocks: i32) {
        self.warning_blocks.store(blocks, Ordering::Release);
        self.update_boundaries();
    }

    /// Get the warning distance
    pub fn warning_blocks(&self) -> i32 {
        self.warning_blocks.load(Ordering::Acquire)
    }

    /// Set the absolute max size
    pub fn set_absolute_max_size(&self, size: i32) {
        self.absolute_max_size.store(size, Ordering::Release);
        self.update_boundaries();
    }

    /// Get the absolute max size
    pub fn absolute_max_size(&self) -> i32 {
        self.absolute_max_size.load(Ordering::Acquire)
    }

    /// Set whether the border is resizing
    pub fn set_resizing(&self, resizing: bool) {
        self.resizing.store(resizing, Ordering::Release);
        if !resizing {
            *self.last_updated_time.write() = 0;
        }
    }

    /// Check if the border is resizing
    pub fn is_resizing(&self) -> bool {
        self.resizing.load(Ordering::Acquire)
    }

    /// Set the world coordinate scale (for dimension scaling)
    pub fn set_world_coordinate_scale(&self, scale: f64) {
        let needs_update = *self.world_coordinate_scale.read() != scale;
        *self.world_coordinate_scale.write() = scale;
        if needs_update {
            self.update_boundaries();
        }
    }

    /// Update the computed boundaries based on current state
    pub fn update_boundaries(&self) {
        let radius = if self.is_resizing() {
            *self.current_diameter.read() / 2.0
        } else {
            *self.new_diameter.read() / 2.0
        };

        let absolute_max = self.absolute_max_size.load(Ordering::Acquire) as f64;
        let absolute_min = -absolute_max;
        let scale = *self.world_coordinate_scale.read();

        // Apply coordinate scaling (e.g., Nether is 8x smaller)
        let center_x = *self.center_x.read() / scale;
        let center_z = *self.center_z.read() / scale;

        // Clamp boundaries to absolute limits
        *self.min_x.write() = (center_x - radius).clamp(absolute_min, absolute_max);
        *self.min_z.write() = (center_z - radius).clamp(absolute_min, absolute_max);
        *self.max_x.write() = (center_x + radius).clamp(absolute_min, absolute_max);
        *self.max_z.write() = (center_z + radius).clamp(absolute_min, absolute_max);

        // Update warning boundaries
        let warning = self.warning_blocks.load(Ordering::Acquire) as f64;
        *self.warning_min_x.write() = *self.min_x.read() + warning;
        *self.warning_min_z.write() = *self.min_z.read() + warning;
        *self.warning_max_x.write() = *self.max_x.read() - warning;
        *self.warning_max_z.write() = *self.max_z.read() - warning;
    }

    /// Check if a position is inside the border boundaries
    pub fn is_inside_boundaries(&self, x: f32, z: f32) -> bool {
        let x = x as f64;
        let z = z as f64;
        x > *self.min_x.read()
            && x < *self.max_x.read()
            && z > *self.min_z.read()
            && z < *self.max_z.read()
    }

    /// Check if a position is within the warning boundaries
    pub fn is_within_warning(&self, x: f32, z: f32) -> bool {
        let x = x as f64;
        let z = z as f64;
        x > *self.warning_min_x.read()
            && x < *self.warning_max_x.read()
            && z > *self.warning_min_z.read()
            && z < *self.warning_max_z.read()
    }

    /// Get the current boundaries (min_x, min_z, max_x, max_z)
    pub fn boundaries(&self) -> (f64, f64, f64, f64) {
        (
            *self.min_x.read(),
            *self.min_z.read(),
            *self.max_x.read(),
            *self.max_z.read(),
        )
    }

    /// Update the resize animation (call every tick when resizing)
    ///
    /// Updates the current diameter based on time elapsed.
    pub fn tick_resize(&self) {
        let speed = *self.speed.read();
        let mut last_time = self.last_updated_time.write();

        if *last_time >= speed {
            // Resize complete
            self.resizing.store(false, Ordering::Release);
            *last_time = 0;
        } else if self.is_resizing() {
            // Interpolate current diameter
            let old = *self.old_diameter.read();
            let new = *self.new_diameter.read();
            let progress = *last_time as f64 / speed as f64;
            *self.current_diameter.write() = old + progress * (new - old);
            *last_time += 50; // Assume 50ms per tick
        }
        drop(last_time);
        self.update_boundaries();
    }

    /// Alias for update_boundaries (matches Java API)
    pub fn update(&self) {
        self.update_boundaries();
    }
}

impl Default for WorldBorder {
    fn default() -> Self {
        Self::new()
    }
}
