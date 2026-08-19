//! World border cache
//!
//! Ported from: org/geysermc/geyser/session/cache/WorldBorder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/WorldBorder.java
//!
//! Stores and manages the world border state for a session.
//! Updates boundary calculations when border properties change.
//!
//! Refactored in cb3e60fa3 to use lerp progress/duration instead of old/new diameter + speed.
//! Fixed in 264c4f1a4 to call update() when setting static size.
//! Fixed in c1fb7f789 to properly reset moving world border variables.
//!
//! KNOWN GAP: Java's `WorldBorder.isPassingIntoBorderBoundaries` (push players/
//! vehicles back from the border, used by movement + vehicle translators) and
//! `WorldBorder.correctMovement`/`limitMovement` (per-tick movement clamping fed
//! into collision handling) are not ported. Only boundary computation
//! (`isInsideBorderBoundaries`, `isWithinWarningBoundaries`, `drawWall`-adjacent
//! `is_inside_boundaries`/`is_within_warning`) exists here. This predates the
//! cb3e60fa3 batch (pre-existing gap, not introduced by it) - cb3e60fa3 only
//! renamed `moveAbsoluteRaw` -> `moveAbsolute` in the push-back branch and added
//! a `.down(EntityDefinitions.PLAYER.offset())` fix to the vehicle call site in
//! `BedrockPlayerAuthInputTranslator`, neither of which is applicable until the
//! push-back logic itself is ported.

use parking_lot::RwLock;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

/// Default world border size (practically infinite)
const DEFAULT_WORLD_BORDER_SIZE: f64 = 5.9999968e7;

/// World border cache
///
/// Stores the current world border state and computes boundaries.
///
/// Uses lerp progress tracking for smooth resize animation.
/// `size` is the current diameter, `from`/`to` are the start/end diameters
/// during a resize, and `lerp_progress`/`lerp_duration` track animation progress
/// in ticks.
///
/// Note: worldCoordinateScale was removed in upstream f90c6642e
/// 25w36a (1.21.9 / 1.21.111) changed world borders to be dimension based
/// so the coordinate scale division is no longer needed.
pub struct WorldBorder {
    /// Center X coordinate
    center_x: RwLock<f64>,
    /// Center Z coordinate
    center_z: RwLock<f64>,
    /// Progress through the current movement (in ticks)
    lerp_progress: RwLock<i64>,
    /// Duration of the current movement (in ticks)
    lerp_duration: RwLock<i64>,
    /// Current diameter in blocks
    size: RwLock<f64>,
    /// Target diameter
    to: RwLock<f64>,
    /// Starting diameter of the current resize
    from: RwLock<f64>,
    /// Warning delay in seconds before shrinking border hits player
    warning_delay: AtomicI32,
    /// Warning distance in blocks from border edge
    warning_blocks: AtomicI32,
    /// Absolute maximum size the border can reach
    absolute_max_size: AtomicI32,
    /// Whether the border is currently resizing
    resizing: AtomicBool,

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
            lerp_progress: RwLock::new(0),
            lerp_duration: RwLock::new(0),
            size: RwLock::new(DEFAULT_WORLD_BORDER_SIZE),
            to: RwLock::new(DEFAULT_WORLD_BORDER_SIZE),
            from: RwLock::new(DEFAULT_WORLD_BORDER_SIZE),
            warning_delay: AtomicI32::new(15),
            warning_blocks: AtomicI32::new(5),
            absolute_max_size: AtomicI32::new(29999984),
            resizing: AtomicBool::new(false),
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

    /// Check if the border is resizing
    pub fn is_resizing(&self) -> bool {
        self.resizing.load(Ordering::Acquire)
    }

    /// Update the computed boundaries based on current state
    ///
    /// Note: coordinate scaling was removed in upstream f90c6642e
    /// 25w36a (1.21.9 / 1.21.111) changed world borders to be dimension based
    pub fn update_boundaries(&self) {
        let radius = *self.size.read() / 2.0;

        if self.is_resizing() {
            // Color tracking would go here if needed (shrinking=red, growing=green)
            // Currently we don't send border color to Bedrock
        }

        let absolute_max = self.absolute_max_size.load(Ordering::Acquire) as f64;
        let absolute_min = -absolute_max;

        // World borders are now dimension-based, no coordinate scaling needed
        let center_x = *self.center_x.read();
        let center_z = *self.center_z.read();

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

    /// Tick the world border animation
    ///
    /// Ported from: WorldBorder.tick() (cb3e60fa3, c1fb7f789)
    /// Increments lerp progress each tick and recalculates size.
    pub fn tick(&self) {
        if !self.is_resizing() {
            return;
        }

        let mut progress = self.lerp_progress.write();
        *progress += 1;
        *self.size.write() = self.calculate_size_inner(*progress);

        let duration = *self.lerp_duration.read();
        if *progress >= duration {
            drop(progress);
            self.stop_resize(*self.to.read());
        } else {
            self.resizing.store(true, Ordering::Release);
        }
        self.update_boundaries();
    }

    /// Create a static (non-moving) world border
    ///
    /// Stops any active resize and sets the border to the given size.
    /// Ported from: WorldBorder.createStatic() (c1fb7f789)
    pub fn create_static(&self, size: f64) {
        self.stop_resize(size);
        *self.size.write() = size;
        self.update_boundaries();
    }

    /// Create a moving (lerping) world border
    ///
    /// Starts a resize animation from `from` to `to` over `lerp_duration` ticks.
    /// Ported from: WorldBorder.createMoving() (c1fb7f789)
    pub fn create_moving(&self, from: f64, to: f64, lerp_duration: i64) {
        *self.size.write() = from;
        *self.from.write() = from;
        *self.to.write() = to;
        *self.lerp_duration.write() = lerp_duration;
        *self.lerp_progress.write() = 0;
        self.resizing.store(true, Ordering::Release);
        self.update_boundaries();
    }

    /// Stop the current resize and reset all lerp variables
    ///
    /// Ported from: WorldBorder.stopResize() (c1fb7f789)
    fn stop_resize(&self, new_size: f64) {
        self.resizing.store(false, Ordering::Release);
        *self.lerp_progress.write() = 0;
        *self.lerp_duration.write() = 0;
        *self.from.write() = new_size;
        *self.to.write() = new_size;
    }

    /// Calculate the current size based on lerp progress
    ///
    /// Ported from: WorldBorder.calculateSize() (cb3e60fa3)
    fn calculate_size_inner(&self, progress: i64) -> f64 {
        let duration = *self.lerp_duration.read();
        if duration == 0 {
            return *self.to.read();
        }
        let d0 = (duration - progress) as f64 / duration as f64;
        let to = *self.to.read();
        if d0 < 1.0 {
            to + d0 * (*self.from.read() - to)
        } else {
            to
        }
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
