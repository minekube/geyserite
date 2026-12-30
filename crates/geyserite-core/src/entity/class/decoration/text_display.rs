//! Text that floats in the world. Bedrock has it for scripts, and it belongs to an armor stand
//! that nobody sees.
//!
//! Ported from: org/geysermc/geyser/entity/type/TextDisplayEntity.java

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};

use bedrock_protocol_rs::packet::{DebugDrawerPacket, DebugShape, DebugShapeKind, DebugText};
use bedrock_protocol_rs::types::{entity_data_id, trig_math, Vector3f};
use serde_json::Value;
use vek::{Quaternion, Vec3};

use super::super::{Cx, EntityClass, Field, Rotation};
use super::display::{Billboard, DisplayBaseEntity, Transformation};
use super::name_tag::NameTag;
use crate::entity::Vec3f;
use crate::origin::Shift;
use crate::translator::text::{color_to_rgb, convert_message, convert_no_color_message, parse_component, wrap_lines};
use crate::translator::text_budget::TextBudget;
use crate::util::extract_all_colors;
use crate::util::math::java_radians;
use crate::util::nbt_map::Compound;

/// Shows the id and the position of a text display instead of its text
static DEBUG: LazyLock<bool> = LazyLock::new(|| crate::config::is_on("GEYSER_DEBUG_TEXT_DISPLAYS", false));

/// How far below the text the custom name is, in blocks
const NAME_OFFSET: f32 = 0.1414;

// A line has 10 pixels of the font on both, but these are larger on Bedrock
const JAVA_LINE_HEIGHT: f32 = 0.25;
const BEDROCK_LINE_HEIGHT: f32 = 0.266_071_43;
const BEDROCK_SCALE_FACTOR: f32 = JAVA_LINE_HEIGHT / BEDROCK_LINE_HEIGHT;
/// The position is the bottom of the background on Java. On Bedrock it is in the first line, 10% of
/// its height below the top.
const BEDROCK_ANCHOR_OFFSET: f32 = JAVA_LINE_HEIGHT * 0.1;
/// How far Bedrock moves the text up for every line after the first, in blocks
const BEDROCK_EXTRA_LINE_OFFSET: f32 = 0.125;
const MIN_SCALE: f64 = 1.0e-4;

const WHITE: u32 = 0xFFFFFF;
/// ARGB
const DEFAULT_BACKGROUND: u32 = 0x4000_0000;
const SEE_THROUGH: i8 = 0x02;
const HAS_DEFAULT_BACKGROUND: i8 = 0x04;

/// How long the text can be. Pictures are made of it: one with 128x128 pixels has about 300 KiB.
const MAX_TEXT_SIZE: usize = 512 * 1024;
/// How long the texts of all displays of a session can be together. Like the limit above, it's ours.
const MAX_SESSION_SIZE: usize = 8 * 1024 * 1024;

/// What the text of a display counts for the limit of its session
struct TextSize {
    size: usize,
    session_size: Arc<AtomicUsize>,
}

impl TextSize {
    fn new(size: usize, session_size: Arc<AtomicUsize>) -> Self {
        session_size.fetch_add(size, Ordering::Relaxed);
        Self { size, session_size }
    }
}

impl Drop for TextSize {
    fn drop(&mut self) {
        self.session_size.fetch_sub(self.size, Ordering::Relaxed);
    }
}

#[derive(Clone)]
struct Text {
    /// What the server sent, until everything of the packet is known
    component: Option<String>,
    /// Its lines are only wrapped when it is sent
    text: Box<str>,
    /// The color of the whole text, if it has only one
    color: Option<u32>,
    /// In pixels
    line_width: i32,
    background: u32,
    opacity: i8,
    has_default_background: bool,
    is_see_through: bool,
}

impl Default for Text {
    fn default() -> Self {
        Self {
            component: None,
            text: Box::default(),
            color: None,
            line_width: 200,
            background: DEFAULT_BACKGROUND,
            opacity: -1,
            has_default_background: false,
            is_see_through: false,
        }
    }
}

#[derive(Default)]
pub struct TextDisplayEntity {
    parent: DisplayBaseEntity,
    text: Field<Text>,
    text_size: Field<Option<TextSize>>,
    /// The custom name, which Java shows in addition to the text
    name_tag: NameTag,
    is_invisible: Field<bool>,
    is_spawned: Field<bool>,
    /// Whether the player looks through its eyes
    is_hidden: Field<bool>,
}

impl EntityClass for TextDisplayEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Nobody can see or touch the armor stand
        cx.put_nbt(entity_data_id::HITBOX, Compound::new());
        cx.put_float(entity_data_id::SCALE, 0.0);
    }

    fn spawn(&self, cx: Cx) {
        self.parent.spawn(cx);
        self.is_spawned.set(true);
        self.send_text(cx);
    }

    fn despawn(&self, cx: Cx) {
        self.is_spawned.set(false);
        self.name_tag.remove(cx);
        self.parent.despawn(cx);
        remove_text(cx);
    }

    fn set_invisible(&self, cx: Cx, invisible: bool) {
        self.is_invisible.set(invisible);
        self.update_name_tag(cx);
    }

    fn set_custom_name(&self, cx: Cx, name: Option<String>) {
        self.parent.set_custom_name(cx, name);
        self.update_name_tag(cx);
    }

    fn set_custom_name_visible(&self, cx: Cx, visible: bool) {
        self.parent.set_custom_name_visible(cx, visible);
        self.update_name_tag(cx);
    }

    fn set_vehicle(&self, cx: Cx, vehicle: Option<u64>) {
        self.parent.set_vehicle(cx, vehicle);
        self.parent.mark_dirty();
    }

    fn send_spectate_invisible(&self, cx: Cx, hidden: bool) {
        self.parent.send_spectate_invisible(cx, hidden);
        if self.is_hidden.replace(hidden) == hidden || !self.is_spawned.get() {
            return;
        }
        if hidden {
            remove_text(cx);
        } else {
            self.send_text(cx);
        }
    }

    fn shift(&self, cx: Cx, by: Shift) {
        self.parent.shift(cx, by);
        self.name_tag.shift(cx, by);
    }

    fn show_again(&self, cx: Cx) {
        self.parent.show_again(cx);
        self.name_tag.show_again(cx);
    }

    fn move_relative_raw(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        let previous = cx.rotation();
        self.parent.move_relative_raw(cx, delta, rotation, on_ground);
        self.name_tag.move_relative(cx, delta, rotation, on_ground);
        self.turn(cx, previous, rotation);
    }

    fn move_absolute_raw(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        let previous = cx.rotation();
        self.parent.move_absolute_raw(cx, position, rotation, on_ground, teleported);
        self.name_tag.move_absolute(cx, position.down(NAME_OFFSET), rotation, on_ground, teleported);
        self.turn(cx, previous, rotation);
    }

    fn update_bedrock_metadata(&self, cx: Cx) {
        self.parent.update_bedrock_metadata(cx);
        self.name_tag.update(cx);
        self.convert_text(cx);
        // The server mostly changes several things at once
        if self.parent.take_dirty() {
            self.send_text(cx);
        }
    }
}

impl TextDisplayEntity {
    pub fn mark_dirty(&self) {
        self.parent.mark_dirty();
    }

    /// Java also sends the text again if nothing is different, which looks the same.
    fn change<T: PartialEq>(&self, field: impl FnOnce(&mut Text) -> &mut T, value: T) {
        let has_changed = self.text.with(|text| {
            let field = field(text);
            let has_changed = *field != value;
            *field = value;
            has_changed
        });
        if has_changed {
            self.parent.mark_dirty();
        }
    }

    pub fn set_text(&self, _cx: Cx, component: String) {
        self.text.with(|it| it.component = Some(component));
    }

    fn convert_text(&self, cx: Cx) {
        let Some(component) = self.text.with(|it| it.component.take()) else { return };
        let locale = cx.session.locale();
        let colors = extract_all_colors(&component);
        // Otherwise the parts without a color would get it too
        let has_one_color = colors.len() == 1 && is_fully_colored(&parse_component(&component), false);
        // What was there before doesn't count anymore
        self.text_size.with(Option::take);
        let session_size = cx.session.text_display_size();
        let room = MAX_SESSION_SIZE.saturating_sub(session_size.load(Ordering::Relaxed)).min(MAX_TEXT_SIZE);
        let (text, color) = TextBudget::for_one(room).run(|| {
            if colors.is_empty() || has_one_color {
                let color = colors.into_iter().next().map(|color| color as u32);
                (convert_no_color_message(&component, &locale), color)
            } else {
                (convert_message(&component, &locale), None)
            }
        });
        self.text_size.with(|it| *it = Some(TextSize::new(text.len(), session_size)));
        self.change(|it| &mut it.text, text.into_boxed_str());
        self.change(|it| &mut it.color, color);
    }

    pub fn set_line_width(&self, _cx: Cx, width: i32) {
        self.change(|it| &mut it.line_width, width);
    }

    pub fn set_background_color(&self, _cx: Cx, argb: i32) {
        self.change(|it| &mut it.background, argb as u32);
    }

    pub fn set_text_opacity(&self, _cx: Cx, opacity: i8) {
        self.change(|it| &mut it.opacity, opacity);
    }

    /// The first flag is the shadow, which Bedrock doesn't have.
    pub fn set_style_flags(&self, _cx: Cx, flags: i8) {
        self.change(|it| &mut it.is_see_through, flags & SEE_THROUGH != 0);
        self.change(|it| &mut it.has_default_background, flags & HAS_DEFAULT_BACKGROUND != 0);
    }

    fn turn(&self, cx: Cx, previous: Rotation, rotation: Rotation) {
        let has_turned = rotation.yaw != previous.yaw || rotation.pitch != previous.pitch;
        if has_turned && follows_rotation(self.parent.transformation().billboard) {
            self.send_text(cx);
        }
    }

    fn send_text(&self, cx: Cx) {
        if !self.is_spawned.get() || self.is_hidden.get() {
            return;
        }
        self.convert_text(cx);
        self.parent.take_dirty();
        let geyser_id = cx.entity.geyser_id();
        let text = self.text.get();
        let wrapped = wrap_lines(&text.text, text.line_width);
        let transformation = self.parent.transformation();
        let mut placement = place(&transformation, cx.rotation(), wrapped.split('\n').count());
        // A server can send rotations that are none, such as only zeros
        if !placement.is_finite() {
            return;
        }
        let mut attached_to = geyser_id;
        if let Some(vehicle) = cx.base().vehicle() {
            attached_to = vehicle;
            cx.session.with_entity(vehicle, |vehicle| {
                let vehicle = Cx::new(cx.session, vehicle);
                placement.position.y += vehicle.class().bounding_box_height(vehicle) - 0.2;
            });
        }

        let shown_text = if *DEBUG {
            let position = cx.entity.bedrock_position();
            format!("ID: {geyser_id}, Pos: {position:?}, Off: {:?}", placement.position)
        } else {
            wrapped
        };
        cx.session.send_packet(&DebugDrawerPacket {
            shapes: vec![DebugShape {
                id: geyser_id,
                position: Some(to_vector(placement.position)),
                scale: Some(placement.scale),
                rotation: Some(to_vector(placement.rotation)),
                maximum_render_distance: Some(transformation.view_distance.max(0.0) * 64.0),
                // Without one Bedrock keeps the color from before
                color: Some(u32::from(text.opacity as u8) << 24 | text.color.unwrap_or(WHITE)),
                dimension: cx.session.bedrock_dimension_type().bedrock_id(),
                attached_to_entity_id: Some(attached_to as i64),
                kind: Some(DebugShapeKind::Text(DebugText {
                    text: shown_text,
                    use_rotation: follows_rotation(transformation.billboard),
                    background_color: Some(if text.has_default_background {
                        DEFAULT_BACKGROUND
                    } else {
                        text.background
                    }),
                    depth_test: !text.is_see_through,
                    ..Default::default()
                })),
                ..Default::default()
            }],
        });
    }

    fn update_name_tag(&self, cx: Cx) {
        let base = cx.base();
        // Other than the text, the name has to be marked as visible
        if base.nametag().trim().is_empty() || self.is_invisible.get() || !base.custom_name_visible() {
            self.name_tag.remove(cx);
        } else {
            self.name_tag.show(cx, base.position().down(NAME_OFFSET), true);
        }
    }
}

fn remove_text(cx: Cx) {
    let shape = DebugShape { id: cx.entity.geyser_id(), ..Default::default() };
    cx.session.send_packet(&DebugDrawerPacket { shapes: vec![shape] });
}

/// Whether every part of the text has a color
fn is_fully_colored(component: &Value, is_parent_colored: bool) -> bool {
    match component {
        Value::Object(fields) => {
            let color = fields.get("color").and_then(Value::as_str).and_then(color_to_rgb);
            let is_colored = is_parent_colored || color.is_some();
            let is_empty = fields.get("text").and_then(Value::as_str) == Some("");
            let mut children = fields.get("extra").and_then(Value::as_array).into_iter().flatten();
            (is_colored || is_empty) && children.all(|child| is_fully_colored(child, is_colored))
        }
        // The others are children of the first
        Value::Array(parts) => parts.split_first().is_none_or(|(first, others)| {
            let color = first.get("color").and_then(Value::as_str).and_then(color_to_rgb);
            let is_colored = is_parent_colored || color.is_some();
            is_fully_colored(first, is_parent_colored) && others.iter().all(|child| is_fully_colored(child, is_colored))
        }),
        Value::String(text) => is_parent_colored || text.is_empty(),
        _ => is_parent_colored,
    }
}

/// Java turns fixed text by the yaw and the pitch of the entity, and horizontal text by the yaw
/// and the pitch of the camera. Bedrock can't follow the camera on one axis only, so horizontal
/// text stays upright. It turns all other text on both axes.
fn follows_rotation(billboard: Billboard) -> bool {
    matches!(billboard, Billboard::Fixed | Billboard::Horizontal)
}

/// Where the text is on Bedrock, seen from the entity
struct Placement {
    position: Vec3<f32>,
    /// In degrees
    rotation: Vec3<f32>,
    scale: f32,
}

impl Placement {
    fn is_finite(&self) -> bool {
        (self.position + self.rotation).sum().is_finite() && self.scale.is_finite()
    }
}

/// Rows of columns. It calculates in the order of Java, as angles close to 90 degrees depend on the
/// last digits: the same rotation can be told in more than one way there.
#[derive(Clone, Copy)]
struct Matrix([[f32; 3]; 3]);

impl Matrix {
    fn scaling(scale: Vec3<f32>) -> Self {
        Self([[scale.x, 0.0, 0.0], [0.0, scale.y, 0.0], [0.0, 0.0, scale.z]])
    }

    /// Ported from: `Matrix4f.createRotation`
    fn rotation(rotation: Quaternion<f32>) -> Self {
        let Quaternion { x, y, z, w } = rotation;
        let length = f64::from(x * x + y * y + z * z + w * w).sqrt() as f32;
        let (x, y, z, w) = (x / length, y / length, z / length, w / length);
        Self([
            [1.0 - 2.0 * y * y - 2.0 * z * z, 2.0 * x * y - 2.0 * w * z, 2.0 * x * z + 2.0 * w * y],
            [2.0 * x * y + 2.0 * w * z, 1.0 - 2.0 * x * x - 2.0 * z * z, 2.0 * y * z - 2.0 * w * x],
            [2.0 * x * z - 2.0 * w * y, 2.0 * y * z + 2.0 * x * w, 1.0 - 2.0 * x * x - 2.0 * y * y],
        ])
    }

    /// Ported from: `Quaternionf.fromAngleDegAxis`
    fn turned(degrees: f32, axis: Vec3<f32>) -> Self {
        let half = f64::from(java_radians(degrees) / 2.0);
        let axis = axis * trig_math::sin(half);
        Self::rotation(Quaternion::from_xyzw(axis.x, axis.y, axis.z, trig_math::cos(half)))
    }

    fn mul(self, other: Self) -> Self {
        // Java has a fourth row and column of zeros, which turn -0 into 0
        let cell = |row: [f32; 3], column: usize| {
            row[0] * other.0[0][column] + row[1] * other.0[1][column] + row[2] * other.0[2][column] + 0.0
        };
        Self(self.0.map(|row| [cell(row, 0), cell(row, 1), cell(row, 2)]))
    }

    fn transform(self, vector: Vec3<f32>) -> Vec3<f32> {
        let [x, y, z] = self.0.map(|row| row[0] * vector.x + row[1] * vector.y + row[2] * vector.z + 0.0);
        Vec3::new(x, y, z)
    }

    /// Where an axis points to
    fn column(self, index: usize) -> Vec3<f32> {
        Vec3::new(self.0[0][index], self.0[1][index], self.0[2][index])
    }
}

/// Ported from: `TextDisplayEntity.applyTransformation`
fn place(transformation: &Transformation, rotation: Rotation, lines: usize) -> Placement {
    let local = Matrix::rotation(transformation.left_rotation)
        .mul(Matrix::scaling(transformation.scale.to_vek()))
        .mul(Matrix::rotation(transformation.right_rotation));
    let pitch = if transformation.billboard == Billboard::Fixed { rotation.pitch } else { 0.0 };
    let orientation = Matrix::turned(-rotation.yaw, Vec3::unit_y()).mul(Matrix::turned(pitch, Vec3::unit_x()));
    // The front of the text is at the back of the entity
    let matrix = orientation.mul(local).mul(Matrix::turned(180.0, Vec3::unit_y()));

    let length = |axis: Vec3<f32>| f64::from(axis.x * axis.x + axis.y * axis.y + axis.z * axis.z).sqrt();
    let (right, up) = (matrix.column(0), matrix.column(1));
    let (scale_x, scale_y) = (length(right), length(up));
    // One of them is enough to hide the text. The half turn leaves a rounding error, so it isn't exactly 0.
    let is_hidden = scale_x < MIN_SCALE || scale_y < MIN_SCALE;
    let scale = if is_hidden { 0.0 } else { ((scale_x + scale_y) / 2.0 * f64::from(BEDROCK_SCALE_FACTOR)) as f32 };

    let axis = |axis: Vec3<f32>, scale: f64| axis.map(f64::from) * if scale < MIN_SCALE { 0.0 } else { 1.0 / scale };
    let (right, up) = (axis(right, scale_x), axis(up, scale_y));
    // Only the axes of the text itself count, so it doesn't turn away with a z scale of 0 or less
    let front_y = up.x * right.z - right.x * up.z;
    let front = Vec3::new(right.y * up.z - right.z * up.y, front_y, right.x * up.y - right.y * up.x);
    let rotation = Vec3::new(up.z.atan2(front.z), (-right.z).atan2(right.x.hypot(right.y)), right.y.atan2(right.x));

    // Where the first line is on Java. Bedrock moves it up for the others, no matter how it is turned.
    let mut position = matrix.transform(Vec3::new(0.0, JAVA_LINE_HEIGHT * lines as f32 - BEDROCK_ANCHOR_OFFSET, 0.0));
    position.y -= BEDROCK_EXTRA_LINE_OFFSET * (lines - 1) as f32;
    let mut translation = transformation.translation.to_vek();
    // Java moves it in the direction it looks to, which Bedrock can only do if that isn't the camera
    if follows_rotation(transformation.billboard) {
        translation = orientation.transform(translation);
    }
    Placement { position: position + translation, rotation: rotation.map(|angle| angle.to_degrees() as f32), scale }
}

fn to_vector(vector: Vec3<f32>) -> Vector3f {
    Vector3f::new(vector.x, vector.y, vector.z)
}

/// Ported from: `TextDisplayEntityTest`
#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::{Entity, JavaEntityType, NetworkEntity, SpawnContext, ENTITY_DEFINITIONS};
    use crate::session::GeyserSession;

    const LINES: usize = 13;
    /// Bedrock moves the text up by this
    const BEDROCK_LIFT: f32 = 0.125 * (LINES - 1) as f32;
    /// Where the first line is with a scale of 1: all lines of Java without the offset of Bedrock
    const FIRST_LINE: f32 = 0.25 * LINES as f32 - 0.025;

    async fn spawn(yaw: f32, pitch: f32, setup: impl FnOnce(Cx, &TextDisplayEntity)) -> DebugShape {
        let session = GeyserSession::for_test().await;
        let context = SpawnContext {
            rotation: Rotation { yaw, pitch, head_yaw: 0.0 },
            ..SpawnContext::new(ENTITY_DEFINITIONS.get(JavaEntityType::TextDisplay).unwrap(), Vec3f::zero())
        };
        let entity = NetworkEntity::new(&session, context);
        let cx = Cx::new(&session, entity.as_ref());
        let display = entity.class().find::<TextDisplayEntity>().unwrap();
        display.set_text(cx, "Shop".into());
        setup(cx, display);
        cx.class().spawn(cx);
        sent(&session)
    }

    fn sent(session: &GeyserSession) -> DebugShape {
        session.take_sent::<DebugDrawerPacket>().pop().expect("the text was sent").shapes.remove(0)
    }

    fn kind(shape: &DebugShape) -> &DebugText {
        match &shape.kind {
            Some(DebugShapeKind::Text(text)) => text,
            kind => panic!("{kind:?}"),
        }
    }

    fn assert_near(actual: Vector3f, expected: [f32; 3]) {
        let actual = [actual.x, actual.y, actual.z];
        let is_near = actual.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-3);
        assert!(is_near, "expected {expected:?}, got {actual:?}");
    }

    /// Also if the text lies flat on the floor
    #[tokio::test]
    async fn the_first_line_is_where_it_is_on_java() {
        for (pitch, up) in [(0.0, [0.0, 1.0, 0.0]), (-90.0, [0.0, 0.0, -1.0])] {
            for scale in [0.6, 2.0] {
                let shape = spawn(0.0, pitch, |cx, display| {
                    display.set_text(cx, vec!["1"; LINES].join("\n"));
                    display.parent.set_scale(cx, Vec3f::new(scale, scale, scale));
                })
                .await;
                let mut position = shape.position.unwrap();
                position.y += BEDROCK_LIFT;
                assert_near(position, up.map(|axis| axis * FIRST_LINE * scale));
            }
        }
    }

    #[tokio::test]
    async fn text_that_faces_the_camera_ignores_the_pitch() {
        for billboard in [Billboard::Vertical, Billboard::Horizontal, Billboard::Center] {
            let setup = |cx: Cx, display: &TextDisplayEntity| display.parent.set_billboard(cx, billboard as i8);
            let upright = spawn(0.0, 0.0, setup).await;
            assert_eq!(upright.position, spawn(0.0, -90.0, setup).await.position);
        }
    }

    /// Nobody can turn by it, and a client must not get what isn't a number
    #[tokio::test]
    async fn a_rotation_of_zeros_is_not_sent() {
        let session = GeyserSession::for_test().await;
        let definition = ENTITY_DEFINITIONS.get(JavaEntityType::TextDisplay).unwrap();
        let entity = NetworkEntity::new(&session, SpawnContext::new(definition, Vec3f::zero()));
        let cx = Cx::new(&session, entity.as_ref());
        cx.class().spawn(cx);
        sent(&session);
        let display = entity.class().find::<TextDisplayEntity>().unwrap();
        display.parent.set_left_rotation(cx, Quaternion::zero());
        cx.update_bedrock_metadata();
        assert!(session.take_sent::<DebugDrawerPacket>().is_empty());
    }

    #[tokio::test]
    async fn text_without_a_color_is_white() {
        let session = GeyserSession::for_test().await;
        let definition = ENTITY_DEFINITIONS.get(JavaEntityType::TextDisplay).unwrap();
        let entity = NetworkEntity::new(&session, SpawnContext::new(definition, Vec3f::zero()));
        let cx = Cx::new(&session, entity.as_ref());
        let display = entity.class().find::<TextDisplayEntity>().unwrap();
        cx.class().spawn(cx);
        let color = |text: &str| {
            display.set_text(cx, text.into());
            cx.update_bedrock_metadata();
            let shape = sent(&session);
            (shape.color.unwrap(), kind(&shape).text.clone())
        };
        assert_eq!(color(r#"{"text":"Red","color":"red"}"#), (0xFFFF_5555, "Red".into()));
        assert_eq!(color("Plain"), (0xFFFF_FFFF, "Plain".into()));
        // The color of a part is not the one of all
        let (all, text) = color(r#"{"text":"Plain","extra":[{"text":"Red","color":"red"}]}"#);
        assert_eq!(all, 0xFFFF_FFFF);
        assert!(text.contains("§cRed"), "{text}");
        assert_eq!(color(r#"["",{"text":"Red","color":"red"}]"#), (0xFFFF_5555, "Red".into()));
    }

    #[tokio::test]
    async fn horizontal_text_keeps_the_yaw_of_the_entity() {
        let shape =
            spawn(90.0, 45.0, |cx, display| display.parent.set_billboard(cx, Billboard::Horizontal as i8)).await;
        assert!(kind(&shape).use_rotation);
        let fixed = spawn(90.0, 0.0, |_, _| {}).await;
        assert_eq!(shape.rotation, fixed.rotation);
    }

    /// Bedrock can't do that for text that faces the camera
    #[tokio::test]
    async fn the_translation_turns_with_the_entity() {
        for (billboard, yaw, pitch, translation, moved) in [
            (Billboard::Fixed, 90.0, 0.0, (1.0, 0.0, 0.0), [0.0, 0.0, 1.0]),
            (Billboard::Fixed, 0.0, -90.0, (0.0, 1.0, 0.0), [0.0, 0.0, -1.0]),
            (Billboard::Fixed, 0.0, 90.0, (0.0, 1.0, 0.0), [0.0, 0.0, 1.0]),
            (Billboard::Horizontal, 90.0, 45.0, (1.0, 0.0, 0.0), [0.0, 0.0, 1.0]),
            (Billboard::Horizontal, 0.0, 45.0, (0.0, 1.0, 0.0), [0.0, 1.0, 0.0]),
            (Billboard::Center, 90.0, 0.0, (1.0, 0.0, 0.0), [1.0, 0.0, 0.0]),
        ] {
            let mut positions = Vec::new();
            for translation in [Vec3f::zero(), translation.into()] {
                let shape = spawn(yaw, pitch, |cx, display| {
                    display.parent.set_billboard(cx, billboard as i8);
                    display.parent.set_translation(cx, translation);
                })
                .await;
                positions.push(shape.position.unwrap());
            }
            let (without, with) = (positions[0], positions[1]);
            assert_near(Vector3f::new(with.x - without.x, with.y - without.y, with.z - without.z), moved);
        }
    }

    #[tokio::test]
    async fn the_depth_does_not_turn_flat_text() {
        let scaled = |x, z| spawn(0.0, 0.0, move |cx, display| display.parent.set_scale(cx, Vec3f::new(x, 1.0, z)));
        let expected = scaled(1.0, 1.0).await.rotation.unwrap();
        for z in [0.0, -1.0] {
            assert_near(scaled(1.0, z).await.rotation.unwrap(), [expected.x, expected.y, expected.z]);
        }
        // Without a width there is nothing to see
        assert_eq!(scaled(0.0, 1.0).await.scale, Some(0.0));
    }

    #[tokio::test]
    async fn the_server_chooses_the_style() {
        let shape = spawn(0.0, 0.0, |cx, display| {
            display.set_background_color(cx, 0x1234_5678);
            display.set_text_opacity(cx, -128);
            display.set_style_flags(cx, 0x01 | SEE_THROUGH);
            display.set_text(cx, "Hello world".into());
            display.set_line_width(cx, 40);
            display.parent.set_view_distance(cx, 0.5);
        })
        .await;
        let text = kind(&shape);
        assert_eq!(
            (text.text.as_str(), text.background_color, text.depth_test),
            ("Hello\nworld", Some(0x1234_5678), false)
        );
        assert_eq!((shape.color, shape.maximum_render_distance), (Some(0x80FF_FFFF), Some(32.0)));

        let default = spawn(0.0, 0.0, |cx, display| {
            display.set_background_color(cx, 0x1234_5678);
            display.set_style_flags(cx, HAS_DEFAULT_BACKGROUND);
        });
        assert_eq!(kind(&default.await).background_color, Some(DEFAULT_BACKGROUND));
    }
}
