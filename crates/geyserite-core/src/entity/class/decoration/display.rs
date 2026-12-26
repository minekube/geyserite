//! Ported from: org/geysermc/geyser/entity/type/DisplayBaseEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::{Cx, EntityClass, Field, Root};
use crate::entity::{riding, Vec3f};

/// How the text turns to the camera
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Billboard {
    #[default]
    Fixed,
    Vertical,
    Horizontal,
    Center,
}

impl Billboard {
    pub fn from_id(id: i8) -> Self {
        match id {
            1 => Self::Vertical,
            2 => Self::Horizontal,
            3 => Self::Center,
            _ => Self::Fixed,
        }
    }
}

/// How the server wants it to be shown
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transformation {
    pub translation: Vec3f,
    pub scale: Vec3f,
    pub left_rotation: vek::Quaternion<f32>,
    pub right_rotation: vek::Quaternion<f32>,
    pub billboard: Billboard,
    /// A multiplier of 64 blocks
    pub view_distance: f32,
}

impl Default for Transformation {
    fn default() -> Self {
        Self {
            translation: Vec3f::zero(),
            scale: Vec3f::new(1.0, 1.0, 1.0),
            left_rotation: vek::Quaternion::identity(),
            right_rotation: vek::Quaternion::identity(),
            billboard: Billboard::Fixed,
            view_distance: 1.0,
        }
    }
}

#[derive(Default)]
pub struct DisplayBaseEntity {
    parent: Root,
    transformation: Field<Transformation>,
    is_dirty: Field<bool>,
}

impl EntityClass for DisplayBaseEntity {
    inherit!();
}

impl DisplayBaseEntity {
    pub fn transformation(&self) -> Transformation {
        self.transformation.get()
    }

    /// What the client sees has changed, and is sent with the next metadata update.
    pub fn mark_dirty(&self) {
        self.is_dirty.set(true);
    }

    /// Returns whether something has changed since the last time.
    pub fn take_dirty(&self) -> bool {
        self.is_dirty.replace(false)
    }

    fn change(&self, change: impl FnOnce(&mut Transformation)) {
        let has_changed = self.transformation.with(|it| {
            let before = *it;
            change(it);
            *it != before
        });
        if has_changed {
            self.mark_dirty();
        }
    }

    pub fn set_translation(&self, cx: Cx, translation: Vec3f) {
        if self.transformation().translation == translation {
            return;
        }
        self.change(|it| it.translation = translation);
        if cx.base().vehicle().is_some() {
            riding::update_own_seat(cx.session, cx.entity);
        } else {
            cx.put_vector(entity_data_id::SEAT_OFFSET, translation);
            let base = cx.base();
            cx.class().move_absolute_raw(cx, base.position(), cx.rotation(), base.is_on_ground(), true);
        }
    }

    pub fn set_scale(&self, _cx: Cx, scale: Vec3f) {
        self.change(|it| it.scale = scale);
    }

    pub fn set_left_rotation(&self, _cx: Cx, rotation: vek::Quaternion<f32>) {
        self.change(|it| it.left_rotation = rotation);
    }

    pub fn set_right_rotation(&self, _cx: Cx, rotation: vek::Quaternion<f32>) {
        self.change(|it| it.right_rotation = rotation);
    }

    pub fn set_billboard(&self, _cx: Cx, billboard: i8) {
        self.change(|it| it.billboard = Billboard::from_id(billboard));
    }

    pub fn set_view_distance(&self, _cx: Cx, distance: f32) {
        self.change(|it| it.view_distance = distance);
    }
}
