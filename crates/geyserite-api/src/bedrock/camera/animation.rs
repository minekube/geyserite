//! A camera flight along a path, which the client plays on its own
//!
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraAnimation.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraProgressKeyFrame.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraRotationKeyFrame.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraSplineType.java
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraAnimation.java
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraProgressKeyFrame.java
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraRotationKeyFrame.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraAnimation.java

use super::preset::FreePreset;
use super::{finite, finite3, in_range, not_negative, CameraEaseType, CameraError};
use crate::Vector3f;

/// How an animation moves through its points
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraSplineType {
    /// A smooth curve through every point
    CatmullRom,
    /// Straight lines from point to point
    Linear,
}

impl CameraSplineType {
    /// With fewer points the client ignores the path (1.26.70)
    fn min_points(self) -> usize {
        match self {
            Self::CatmullRom => 4,
            Self::Linear => 3,
        }
    }
}

/// How far along the path the camera is at a point in time
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CameraProgressKeyFrame {
    progress: f32,
    time_seconds: f32,
    ease_type: CameraEaseType,
}

impl CameraProgressKeyFrame {
    /// From 0 at the first point to 1 at the last. The time counts from the start of the animation.
    pub fn new(progress: f32, time_seconds: f32) -> Result<Self, CameraError> {
        Ok(Self {
            progress: in_range(progress, 0.0, 1.0, "progress")?,
            time_seconds: not_negative(time_seconds, "key frame time")?,
            ease_type: CameraEaseType::Linear,
        })
    }

    pub fn with_ease(self, ease_type: CameraEaseType) -> Self {
        Self { ease_type, ..self }
    }

    pub fn progress(&self) -> f32 {
        self.progress
    }

    pub fn time_seconds(&self) -> f32 {
        self.time_seconds
    }

    pub fn ease_type(&self) -> CameraEaseType {
        self.ease_type
    }
}

/// Where the camera looks at a point in time
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CameraRotationKeyFrame {
    pitch: f32,
    yaw: f32,
    roll: f32,
    time_seconds: f32,
    ease_type: CameraEaseType,
}

impl CameraRotationKeyFrame {
    /// Pitch and yaw are as on Java. A pitch past 90 or -90 turns the camera over. The time counts
    /// from the start of the animation.
    pub fn new(pitch: f32, yaw: f32, roll: f32, time_seconds: f32) -> Result<Self, CameraError> {
        Ok(Self {
            pitch: finite(pitch, "pitch")?,
            yaw: finite(yaw, "yaw")?,
            roll: finite(roll, "roll")?,
            time_seconds: not_negative(time_seconds, "key frame time")?,
            ease_type: CameraEaseType::Linear,
        })
    }

    pub fn with_ease(self, ease_type: CameraEaseType) -> Self {
        Self { ease_type, ..self }
    }

    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    pub fn roll(&self) -> f32 {
        self.roll
    }

    pub fn time_seconds(&self) -> f32 {
        self.time_seconds
    }

    pub fn ease_type(&self) -> CameraEaseType {
        self.ease_type
    }
}

/// A camera flight along a path of points. Unlike a camera set, it can also roll the camera.
///
/// Rotations change as plain numbers, so a yaw from 350 to 10 turns the long way round. Use 370
/// instead. The roll ends with the animation.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraAnimation {
    preset: FreePreset,
    spline_type: CameraSplineType,
    duration_seconds: f32,
    points: Vec<Vector3f>,
    progress: Vec<CameraProgressKeyFrame>,
    rotation: Vec<CameraRotationKeyFrame>,
}

impl CameraAnimation {
    /// The duration has to be above zero
    pub fn builder(
        preset: FreePreset,
        spline_type: CameraSplineType,
        duration_seconds: f32,
    ) -> Result<CameraAnimationBuilder, CameraError> {
        if !duration_seconds.is_finite() || duration_seconds <= 0.0 {
            return Err(CameraError::Duration(duration_seconds));
        }
        Ok(CameraAnimationBuilder(Self {
            preset,
            spline_type,
            duration_seconds,
            points: Vec::new(),
            progress: Vec::new(),
            rotation: Vec::new(),
        }))
    }

    pub fn preset(&self) -> &FreePreset {
        &self.preset
    }

    pub fn spline_type(&self) -> CameraSplineType {
        self.spline_type
    }

    pub fn duration_seconds(&self) -> f32 {
        self.duration_seconds
    }

    pub fn points(&self) -> &[Vector3f] {
        &self.points
    }

    /// By time, from zero seconds to the duration
    pub fn progress_key_frames(&self) -> &[CameraProgressKeyFrame] {
        &self.progress
    }

    /// By time, from zero seconds to the duration
    pub fn rotation_key_frames(&self) -> &[CameraRotationKeyFrame] {
        &self.rotation
    }

    /// Where the camera is when the animation ends: the end of the path that the last progress is
    /// nearer to
    pub fn resting_point(&self) -> Vector3f {
        let progress = self.progress[self.progress.len() - 1].progress;
        self.points[if progress < 0.5 { 0 } else { self.points.len() - 1 }]
    }

    pub fn last_rotation(&self) -> CameraRotationKeyFrame {
        self.rotation[self.rotation.len() - 1]
    }
}

/// Key frames of each kind have to be added by time. Two at the same time make a cut.
#[derive(Debug, Clone)]
pub struct CameraAnimationBuilder(CameraAnimation);

impl CameraAnimationBuilder {
    /// Adds a point to the end of the path
    pub fn point(mut self, point: Vector3f) -> Result<Self, CameraError> {
        self.0.points.push(finite3(point, "point")?);
        Ok(self)
    }

    /// Without any, the camera goes from the first point to the last over the whole duration
    pub fn progress(mut self, key_frame: CameraProgressKeyFrame) -> Result<Self, CameraError> {
        self.check_time(key_frame.time_seconds, self.0.progress.last().map(|last| last.time_seconds))?;
        self.0.progress.push(key_frame);
        Ok(self)
    }

    /// An animation needs at least one
    pub fn rotation(mut self, key_frame: CameraRotationKeyFrame) -> Result<Self, CameraError> {
        self.check_time(key_frame.time_seconds, self.0.rotation.last().map(|last| last.time_seconds))?;
        self.0.rotation.push(key_frame);
        Ok(self)
    }

    /// The client cuts the animation at its end and doesn't sort the key frames (1.26.70)
    fn check_time(&self, time: f32, previous: Option<f32>) -> Result<(), CameraError> {
        in_range(time, 0.0, self.0.duration_seconds, "key frame time")?;
        match previous {
            Some(previous) if time < previous => Err(CameraError::KeyFrameOrder { time, previous }),
            _ => Ok(()),
        }
    }

    /// Needs at least 4 points for a curve and 3 for straight lines
    pub fn build(self) -> Result<CameraAnimation, CameraError> {
        let mut animation = self.0;
        let min_points = animation.spline_type.min_points();
        if animation.points.len() < min_points {
            return Err(CameraError::TooFewPoints { needed: min_points, points: animation.points.len() });
        }
        // The client crashes without key frames of both kinds (1.26.70)
        if animation.rotation.is_empty() {
            return Err(CameraError::NoRotation);
        }
        let duration = animation.duration_seconds;
        if animation.progress.is_empty() {
            let end = CameraProgressKeyFrame { progress: 1.0, time_seconds: duration, ..Default::default() };
            animation.progress = vec![CameraProgressKeyFrame::default(), end];
        }
        // The client moves on before the first key frame and holds after the last (1.26.70). Copies
        // of them make the camera hold at both ends.
        let first = animation.progress[0];
        if first.time_seconds > 0.0 {
            animation.progress.insert(0, CameraProgressKeyFrame { time_seconds: 0.0, ..first });
        }
        let last = animation.progress[animation.progress.len() - 1];
        if last.time_seconds < duration {
            animation.progress.push(CameraProgressKeyFrame { time_seconds: duration, ..last });
        }
        let first = animation.rotation[0];
        if first.time_seconds > 0.0 {
            animation.rotation.insert(0, CameraRotationKeyFrame { time_seconds: 0.0, ..first });
        }
        let last = animation.last_rotation();
        if last.time_seconds < duration {
            animation.rotation.push(CameraRotationKeyFrame { time_seconds: duration, ..last });
        }
        Ok(animation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(spline_type: CameraSplineType, duration: f32, points: usize) -> CameraAnimationBuilder {
        let builder = CameraAnimation::builder(FreePreset::free(), spline_type, duration).unwrap();
        (0..points).fold(builder, |builder, x| builder.point(Vector3f::new(x as f32, 64.0, 0.0)).unwrap())
    }

    fn progress(progress: f32, time: f32) -> CameraProgressKeyFrame {
        CameraProgressKeyFrame::new(progress, time).unwrap()
    }

    fn rotation(pitch: f32, yaw: f32, roll: f32, time: f32) -> CameraRotationKeyFrame {
        CameraRotationKeyFrame::new(pitch, yaw, roll, time).unwrap()
    }

    #[test]
    fn progress_covers_the_path_when_none_is_given() {
        let animation =
            path(CameraSplineType::CatmullRom, 4.0, 4).rotation(rotation(10.0, 20.0, 30.0, 0.0)).unwrap().build();
        let animation = animation.unwrap();
        assert_eq!(animation.preset(), &FreePreset::free());
        assert_eq!(animation.progress_key_frames(), [progress(0.0, 0.0), progress(1.0, 4.0)]);
        assert_eq!(
            animation.rotation_key_frames(),
            [rotation(10.0, 20.0, 30.0, 0.0), rotation(10.0, 20.0, 30.0, 4.0)]
        );
    }

    #[test]
    fn key_frames_are_pinned_to_both_ends() {
        let eased = |time| progress(0.5, time).with_ease(CameraEaseType::EaseInOutSine);
        let animation = path(CameraSplineType::Linear, 4.0, 3)
            .progress(eased(1.0))
            .and_then(|path| path.rotation(rotation(0.0, 0.0, 0.0, 1.0)))
            .and_then(|path| path.rotation(rotation(0.0, 90.0, 0.0, 3.0)))
            .and_then(CameraAnimationBuilder::build)
            .unwrap();
        assert_eq!(animation.progress_key_frames(), [eased(0.0), eased(1.0), eased(4.0)]);
        let times: Vec<_> = animation.rotation_key_frames().iter().map(CameraRotationKeyFrame::time_seconds).collect();
        assert_eq!(times, [0.0, 1.0, 3.0, 4.0]);
    }

    #[test]
    fn frames_already_at_the_ends_are_not_copied() {
        let animation = path(CameraSplineType::Linear, 2.0, 3)
            .progress(progress(0.0, 0.0))
            .and_then(|path| path.progress(progress(1.0, 2.0)))
            .and_then(|path| path.rotation(rotation(0.0, 0.0, 0.0, 0.0)))
            .and_then(|path| path.rotation(rotation(0.0, 0.0, 360.0, 2.0)))
            .and_then(CameraAnimationBuilder::build)
            .unwrap();
        assert_eq!((animation.progress_key_frames().len(), animation.rotation_key_frames().len()), (2, 2));
    }

    #[test]
    fn invalid_values_are_rejected_where_they_are_given() {
        for duration in [0.0, f32::NAN] {
            assert!(CameraAnimation::builder(FreePreset::free(), CameraSplineType::Linear, duration).is_err());
        }
        let builder = path(CameraSplineType::Linear, 2.0, 0);
        assert!(builder.clone().point(Vector3f::new(0.0, f32::INFINITY, 0.0)).is_err());
        assert!(builder.clone().progress(progress(1.0, 2.5)).is_err());
        assert!(builder.clone().rotation(rotation(0.0, 0.0, 0.0, 2.5)).is_err());

        let builder = builder.progress(progress(0.5, 1.0)).unwrap();
        assert_eq!(
            builder.clone().progress(progress(0.6, 0.5)).unwrap_err(),
            CameraError::KeyFrameOrder { time: 0.5, previous: 1.0 }
        );
        // The same time is a cut, and a pitch past 90 turns the camera over
        let builder = builder
            .progress(progress(0.6, 1.0))
            .and_then(|path| path.progress(progress(0.7, 1.5)))
            .and_then(|path| path.rotation(rotation(0.0, 0.0, 0.0, 1.0)))
            .and_then(|path| path.rotation(rotation(120.0, 0.0, 0.0, 1.0)))
            .unwrap();
        assert!(builder.rotation(rotation(0.0, 0.0, 0.0, 0.5)).is_err());
    }

    #[test]
    fn key_frames_default_to_the_start_and_check_their_values() {
        assert_eq!(CameraProgressKeyFrame::default(), progress(0.0, 0.0));
        assert_eq!(CameraRotationKeyFrame::default(), rotation(0.0, 0.0, 0.0, 0.0));
        assert_eq!(CameraRotationKeyFrame::default().ease_type(), CameraEaseType::Linear);
        for (progress, time) in [(-0.1, 0.0), (1.1, 0.0), (0.0, -1.0)] {
            assert!(CameraProgressKeyFrame::new(progress, time).is_err());
        }
        for [pitch, yaw, roll, time] in [
            [f32::NAN, 0.0, 0.0, 0.0],
            [0.0, f32::NAN, 0.0, 0.0],
            [0.0, 0.0, f32::INFINITY, 0.0],
            [0.0, 0.0, 0.0, f32::NAN],
        ] {
            assert!(CameraRotationKeyFrame::new(pitch, yaw, roll, time).is_err());
        }
    }

    #[test]
    fn short_paths_and_missing_rotations_are_rejected() {
        let turned = |spline_type, points| {
            path(spline_type, 1.0, points).rotation(CameraRotationKeyFrame::default()).unwrap().build()
        };
        assert_eq!(
            turned(CameraSplineType::CatmullRom, 3).unwrap_err(),
            CameraError::TooFewPoints { needed: 4, points: 3 }
        );
        assert!(turned(CameraSplineType::Linear, 2).is_err());
        assert_eq!(path(CameraSplineType::Linear, 1.0, 3).build().unwrap_err(), CameraError::NoRotation);
    }

    #[test]
    fn the_camera_rests_at_the_end_the_progress_finishes_nearer_to() {
        let turned = || path(CameraSplineType::Linear, 4.0, 3).rotation(CameraRotationKeyFrame::default()).unwrap();
        assert_eq!(turned().build().unwrap().resting_point(), Vector3f::new(2.0, 64.0, 0.0));
        let back = turned().progress(progress(1.0, 0.0)).and_then(|path| path.progress(progress(0.0, 4.0))).unwrap();
        assert_eq!(back.build().unwrap().resting_point(), Vector3f::new(0.0, 64.0, 0.0));
    }
}
