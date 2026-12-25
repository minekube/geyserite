//! Bedrock spectator "ride-along" camera support: when a Java server puts a spectating client
//! into spectate-an-entity mode (`ClientboundSetCameraPacket`), locks the Bedrock client's
//! camera to/near that entity and hides the spectator's own player model from other clients'
//! perspective while spectating.
//!
//! Ported from: org/geysermc/geyser/entity/EntitySpectateHelper.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/EntitySpectateHelper.java

use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::packet::{CameraEase, CameraEaseData, CameraInstructionPacket, CameraSetInstruction};
use bedrock_protocol_rs::types::{trig_math, Vector2f, Vector3f};

use crate::entity::{Entity, EntityFlag};
use crate::session::GeyserSession;

/// Runtime ID of the `minecraft:first_person` camera preset.
///
/// Ported from: Java's `EntitySpectateHelper.FIRST_PERSON_PRESET`
/// (`CameraPerspective.FIRST_PERSON.ordinal()`).
const FIRST_PERSON_PRESET: i32 = 0;

/// Runtime ID of the `minecraft:free` camera preset.
///
/// Ported from: Java's `EntitySpectateHelper.FREE_PRESET` (`CameraPerspective.FREE.ordinal()`).
const FREE_PRESET: i32 = 1;

/// Third-person camera distance from the spectated entity, in blocks.
///
/// Ported from: Java's `EntitySpectateHelper.DISTANCE`.
const DISTANCE: f32 = 4.0;

/// Fraction of the entity's bounding-box height used as the first-person eye height when the
/// entity doesn't have a custom eye height override.
///
/// Ported from: Java's `EntitySpectateHelper.EYE_HEIGHT_RATIO`.
const EYE_HEIGHT_RATIO: f32 = 0.85;

/// Which Bedrock camera view is currently applied while spectating an entity. Cycled by
/// pressing jump (see `NetworkHandler::handle_player_auth_input`, which forwards jump input to
/// [`EntitySpectateHelper::cycle_mode`]).
///
/// Ported from: Java's `EntitySpectateHelper.SpectateMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpectateMode {
    /// Camera sits at the target's eye position, looking the way the target looks.
    #[default]
    FirstPerson,
    /// Camera is offset behind the target, looking the way the target looks (classic
    /// third-person).
    ThirdPersonBack,
    /// Camera is offset in front of the target, looking back at it.
    ThirdPersonFront,
}

impl SpectateMode {
    /// Cycle to the next view in `FirstPerson -> ThirdPersonBack -> ThirdPersonFront -> ...`
    /// order, wrapping back to `FirstPerson`.
    ///
    /// Ported from: Java's `SpectateMode.next()`.
    pub fn next(self) -> Self {
        match self {
            SpectateMode::FirstPerson => SpectateMode::ThirdPersonBack,
            SpectateMode::ThirdPersonBack => SpectateMode::ThirdPersonFront,
            SpectateMode::ThirdPersonFront => SpectateMode::FirstPerson,
        }
    }
}

/// Bedrock spectator "ride-along" camera support.
///
/// Ported from: org/geysermc/geyser/entity/EntitySpectateHelper.java
pub struct EntitySpectateHelper;

impl EntitySpectateHelper {
    /// Whether the session is currently spectating an entity.
    ///
    /// Ported from: Java's `EntitySpectateHelper.isSpectating(GeyserSession)`.
    pub fn is_spectating(session: &GeyserSession) -> bool {
        session.spectated_entity().is_some()
    }

    /// Start spectating `target`: hides the spectator's own player model, hides `target`'s
    /// model from the spectator's own first-person view, and points the Bedrock camera at it.
    ///
    /// Ported from: Java's `EntitySpectateHelper.start(GeyserSession, Entity)`.
    pub fn start(session: &GeyserSession, target: Arc<dyn Entity>) {
        let previous = session.spectated_entity();
        session.set_spectated_entity(Some(target.clone()));
        session.set_spectate_mode(SpectateMode::FirstPerson);
        if let Some(previous) = previous {
            if !Arc::ptr_eq(&previous, &target) {
                previous.send_spectate_invisible(session, false);
            }
        }
        set_self_hidden(session, true);
        apply(session, &target, SpectateMode::FirstPerson);
    }

    /// Stop spectating (if currently spectating): restores the spectated entity's visibility,
    /// the spectator's own visibility, and hands the Bedrock camera back to the player -
    /// first snapping it to the default first-person preset, then clearing the camera override
    /// entirely a moment later so the client's own F5 perspective toggle works again.
    ///
    /// Ported from: Java's `EntitySpectateHelper.stop(GeyserSession)`.
    pub fn stop(session: &GeyserSession) {
        let target = match session.spectated_entity() {
            Some(target) => target,
            None => return,
        };
        session.set_spectated_entity(None);
        session.set_spectate_mode(SpectateMode::FirstPerson);
        if target.is_valid() {
            target.send_spectate_invisible(session, false);
        }
        set_self_hidden(session, false);

        // Hand the camera back as the default first-person preset, then clear a few ticks later
        // to re-enable F5. Clearing directly gets ignored after a reconnect while a camera set
        // is still in flight, but a set instruction restores the view either way.
        let reset = CameraInstructionPacket {
            set_instruction: Some(CameraSetInstruction {
                preset_id: preset_runtime_id(FIRST_PERSON_PRESET),
                default_preset: Some(true),
                ..Default::default()
            }),
            ..Default::default()
        };
        session.send_packet(&reset);

        session.schedule_packet_delayed(
            Duration::from_millis(150),
            CameraInstructionPacket {
                clear: Some(true),
                ..Default::default()
            },
        );
    }

    /// Cycle to the next camera view (first-person -> third-person back -> third-person front)
    /// while spectating. No-op if not currently spectating.
    ///
    /// Ported from: Java's `EntitySpectateHelper.cycleMode(GeyserSession)`.
    pub fn cycle_mode(session: &GeyserSession) {
        let target = match session.spectated_entity() {
            Some(target) => target,
            None => return,
        };
        let mode = session.spectate_mode().next();
        session.set_spectate_mode(mode);
        apply(session, &target, mode);
    }

    /// Per-tick update: keeps the Bedrock camera tracking the spectated entity's current
    /// position/rotation, or stops spectating if the target despawned.
    ///
    /// Ported from: Java's `EntitySpectateHelper.tick(GeyserSession)`, called from
    /// `GeyserSession#tick()`.
    pub fn tick(session: &GeyserSession) {
        let target = match session.spectated_entity() {
            Some(target) => target,
            None => return,
        };
        if !target.is_valid() {
            Self::stop(session);
            return;
        }
        send_camera(session, &target, session.spectate_mode());
    }
}

/// Applies both halves of a (re)spectate: the target's own per-viewer invisibility (only hidden
/// in first person, where the model would otherwise obstruct the view) and the camera position
/// for the given mode.
///
/// Ported from: Java's `EntitySpectateHelper.apply(GeyserSession, Entity, SpectateMode)`.
fn apply(session: &GeyserSession, target: &Arc<dyn Entity>, mode: SpectateMode) {
    target.send_spectate_invisible(session, mode == SpectateMode::FirstPerson);
    send_camera(session, target, mode);
}

/// Toggles the spectator's own player model's `Invisible` flag (hiding it from other clients'
/// perspective while spectating) and pushes the updated flags to the Bedrock client.
///
/// Ported from: Java's `EntitySpectateHelper.setSelfHidden(GeyserSession, boolean)`.
fn set_self_hidden(session: &GeyserSession, hidden: bool) {
    let self_entity = session.player_entity();
    self_entity.base().set_flag(EntityFlag::Invisible, hidden);
    self_entity.update_bedrock_metadata(session);
}

/// Builds and sends the `CameraInstructionPacket` that locks the Bedrock camera to `entity`'s
/// current position/rotation for the given `mode`.
///
/// Ported from: Java's `EntitySpectateHelper.sendCamera(GeyserSession, Entity, SpectateMode)`.
/// Java computes the final position in `double` precision (`Vector3f.from(double, double,
/// double)` truncates to `float` on construction, since CloudburstMC's `Vector3f` is
/// float-backed and the wire format is `f32` regardless); this port does the same arithmetic
/// directly in `f32`, matching the wire precision the value ends up at either way - see
/// `bedrock_protocol_rs::types::trig_math`'s module doc for the same float/double simplification
/// already established for this port's other trig usage.
fn send_camera(session: &GeyserSession, entity: &Arc<dyn Entity>, mode: SpectateMode) {
    let yaw = entity.base().head_yaw();
    let pitch = entity.base().pitch();
    let (forward_x, forward_y, forward_z) = calculate_view_vector(pitch, yaw);

    let pos = entity.position();
    let eye_y = pos.y + eye_height(entity.as_ref());

    // First-person sits at the eye. Third-person offsets along the view vector (behind, or in
    // front looking back).
    let (distance, rot_pitch, rot_yaw) = match mode {
        SpectateMode::FirstPerson => (0.0_f32, pitch, yaw),
        SpectateMode::ThirdPersonBack => (-DISTANCE, pitch, yaw),
        SpectateMode::ThirdPersonFront => (DISTANCE, -pitch, yaw + 180.0),
    };

    let cx = pos.x + forward_x * distance;
    let cy = eye_y + forward_y * distance;
    let cz = pos.z + forward_z * distance;

    let packet = CameraInstructionPacket {
        set_instruction: Some(CameraSetInstruction {
            preset_id: preset_runtime_id(FREE_PRESET),
            pos: Some(Vector3f::new(cx, cy, cz)),
            rot: Some(Vector2f::new(rot_pitch, rot_yaw)),
            ease: Some(CameraEaseData {
                ease_type: CameraEase::Linear,
                time: 0.15,
            }),
            ..Default::default()
        }),
        ..Default::default()
    };
    session.send_packet(&packet);
}

/// The first-person eye height for `entity`: its bounding-box height scaled by
/// [`EYE_HEIGHT_RATIO`].
///
/// Ported from: Java's `EntitySpectateHelper.eyeHeight(Entity)`. Java prefers a custom entity
/// override (`entity.override(GeyserEntityDataTypes.HEIGHT)`) from the Custom Entity API before
/// falling back to `getBoundingBoxHeight()`; that API is Java-internal plugin-API scaffolding
/// this port doesn't mirror (see the entity-architecture-refactor investigation this feature was
/// carved out of), so only the fallback branch applies here.
fn eye_height(entity: &dyn Entity) -> f32 {
    entity.base().bounding_box_height() * EYE_HEIGHT_RATIO
}

/// Resolves a `CameraPerspective` ordinal to its registered camera preset's runtime ID, reusing
/// this port's existing camera-preset registry (`crate::camera::definitions`) rather than
/// assuming the ordinal and runtime ID always match.
fn preset_runtime_id(perspective_ordinal: i32) -> i32 {
    crate::camera::definitions::get_by_id(perspective_ordinal)
        .map(|def| def.runtime_id)
        .unwrap_or(perspective_ordinal)
}

/// Computes the normalized view (forward) vector for the given pitch/yaw, in degrees.
///
/// Ported from: `org.cloudburstmc.math.TrigMath`-backed `MathUtils.calculateViewVector(float,
/// float)`. `TrigMath.sin`/`cos` are a fixed lookup-table approximation in Java
/// (`org/cloudburstmc/math/TrigMath.java`); this port uses `f32::sin`/`cos` via
/// `bedrock_protocol_rs::types::trig_math`, the same simplification already established there
/// for this port's other camera/trig-adjacent code.
fn calculate_view_vector(pitch: f32, yaw: f32) -> (f32, f32, f32) {
    let pitch_rad = pitch * 0.017_453_292_f32;
    let neg_yaw_rad = -yaw * 0.017_453_292_f32;
    let cos_yaw = trig_math::cos_f32(neg_yaw_rad);
    let sin_yaw = trig_math::sin_f32(neg_yaw_rad);
    let cos_pitch = trig_math::cos_f32(pitch_rad);
    let sin_pitch = trig_math::sin_f32(pitch_rad);
    (sin_yaw * cos_pitch, -sin_pitch, cos_yaw * cos_pitch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectate_mode_cycles() {
        assert_eq!(SpectateMode::FirstPerson.next(), SpectateMode::ThirdPersonBack);
        assert_eq!(SpectateMode::ThirdPersonBack.next(), SpectateMode::ThirdPersonFront);
        assert_eq!(SpectateMode::ThirdPersonFront.next(), SpectateMode::FirstPerson);
    }

    #[test]
    fn view_vector_faces_forward_at_zero_rotation() {
        // pitch=0, yaw=0 should look straight down -Z (matches Java's coordinate convention:
        // yaw 0 = south = +Z in Minecraft, but MathUtils.calculateViewVector's yaw is negated,
        // so this asserts the same result Java's formula produces, not a re-derivation).
        let (x, y, z) = calculate_view_vector(0.0, 0.0);
        assert!((x - 0.0).abs() < 1e-6);
        assert!((y - 0.0).abs() < 1e-6);
        assert!((z - 1.0).abs() < 1e-6);
    }

    #[test]
    fn view_vector_pitch_down_has_negative_y() {
        let (_, y, _) = calculate_view_vector(90.0, 0.0);
        assert!(y < -0.99);
    }

    #[test]
    fn preset_runtime_ids_match_camera_perspective_ordinals() {
        assert_eq!(preset_runtime_id(FIRST_PERSON_PRESET), 0);
        assert_eq!(preset_runtime_id(FREE_PRESET), 1);
    }
}
