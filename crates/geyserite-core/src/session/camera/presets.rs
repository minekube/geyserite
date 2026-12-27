//! The camera presets of a session: Geyser's own ones, then those of extensions
//!
//! Ported from: org/geysermc/geyser/impl/camera/CameraDefinitions.java
//! Ported from: org/geysermc/geyser/impl/camera/CameraPresetData.java
//! Ported from: org/geysermc/geyser/impl/camera/CameraPresetRegistry.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/impl/camera/CameraPresetRegistry.java

use std::sync::{Arc, LazyLock};

use bedrock_protocol_rs::packet::{self, CameraAudioListener, ControlScheme};
use bedrock_protocol_rs::types::Vector3f;
use geyserite_api::{
    BoomPreset, CameraControlScheme, CameraError, CameraPreset, CameraPresetData, FreePreset, Identifier, OrbitPreset,
    PerspectivePreset,
};
use indexmap::IndexMap;

use super::{to_vector, to_vector2};

pub(crate) const FIRST_PERSON: i32 = 0;
/// The view of a player who spectates an entity. It has a preset of its own, so that the free
/// presets of extensions keep their position.
pub(crate) const SPECTATOR: i32 = 9;

/// The free camera with what the player should hear and see
pub(super) fn free_preset(audio: bool, effects: bool) -> Identifier {
    let name = match (audio, effects) {
        (false, false) => "minecraft:free",
        (true, false) => "geyser:free_audio",
        (false, true) => "geyser:free_effects",
        (true, true) => "geyser:free_audio_effects",
    };
    identifier(name)
}

fn identifier(name: &str) -> Identifier {
    Identifier::parse(name).expect("a valid identifier")
}

/// Geyser's presets in the order the client gets them
fn built_in() -> [(CameraPreset, packet::CameraPreset); 10] {
    let vanilla = |preset: CameraPreset| {
        let sent = packet::CameraPreset { identifier: preset.identifier().to_string(), ..Default::default() };
        (preset, sent)
    };
    let free = |name: &str, listener, play_effect| {
        let sent = packet::CameraPreset {
            identifier: name.to_owned(),
            parent_preset: FreePreset::free().identifier().to_string(),
            listener,
            play_effect,
            ..Default::default()
        };
        (FreePreset::geyser_free(identifier(name)).into(), sent)
    };
    [
        vanilla(PerspectivePreset::first_person().into()),
        vanilla(FreePreset::free().into()),
        vanilla(PerspectivePreset::third_person().into()),
        vanilla(PerspectivePreset::third_person_front().into()),
        free("geyser:free_audio", Some(CameraAudioListener::Player), Some(false)),
        free("geyser:free_effects", Some(CameraAudioListener::Camera), Some(true)),
        free("geyser:free_audio_effects", Some(CameraAudioListener::Player), Some(true)),
        vanilla(OrbitPreset::follow_orbit().into()),
        vanilla(BoomPreset::fixed_boom().into()),
        free("geysermc:spectator", None, None),
    ]
}

/// A preset the client knows
pub(super) struct PresetEntry {
    /// Its place in the list the client got
    pub id: i32,
    /// The built-in preset it comes from
    pub root: Identifier,
    /// As extensions know it
    pub preset: CameraPreset,
    /// Its values with those of its parents
    pub data: CameraPresetData,
}

impl PresetEntry {
    pub fn identifier(&self) -> &Identifier {
        self.preset.identifier()
    }

    /// Only these have a position and look at entities
    pub fn is_free(&self) -> bool {
        matches!(self.preset, CameraPreset::Free(_))
    }

    /// Only these follow entities
    pub fn follows(&self) -> bool {
        matches!(self.preset, CameraPreset::Orbit(_) | CameraPreset::Boom(_))
    }

    /// The client uses the default one for presets without any
    pub fn control_scheme(&self) -> CameraControlScheme {
        self.data.control_scheme.unwrap_or_default()
    }
}

type Presets = IndexMap<Identifier, Arc<PresetEntry>>;

/// Geyser's presets, which everybody has
static BUILT_IN: LazyLock<Arc<Presets>> = LazyLock::new(|| {
    let entry = |(id, (preset, _)): (usize, (CameraPreset, _))| {
        let root = if preset.is_built_in() { preset.identifier().clone() } else { free_preset(false, false) };
        let entry = PresetEntry { id: id as i32, root, data: preset.data().clone(), preset };
        (entry.identifier().clone(), Arc::new(entry))
    };
    Arc::new(built_in().into_iter().enumerate().map(entry).collect())
});

/// Only copied if an extension adds presets
pub(super) struct PresetRegistry(Arc<Presets>);

impl Default for PresetRegistry {
    fn default() -> Self {
        Self::new(std::iter::empty()).0
    }
}

impl PresetRegistry {
    /// Adds the presets of extensions to Geyser's, and returns what the client gets. The event made
    /// sure that every parent is there already.
    pub fn new(custom: impl IntoIterator<Item = CameraPreset>) -> (Self, Vec<packet::CameraPreset>) {
        let mut entries = BUILT_IN.clone();
        let mut sent = built_in().map(|(_, packet)| packet).to_vec();
        for preset in custom {
            let parent = preset.parent().expect("custom presets have a parent");
            let parent = &entries[parent.identifier()];
            let entry = PresetEntry {
                id: sent.len() as i32,
                root: parent.root.clone(),
                data: inherit(preset.data(), &parent.data),
                preset,
            };
            sent.push(to_bedrock(&entry));
            Arc::make_mut(&mut entries).insert(entry.identifier().clone(), Arc::new(entry));
        }
        (Self(entries), sent)
    }

    pub fn get(&self, identifier: &Identifier) -> Option<&Arc<PresetEntry>> {
        self.0.get(identifier)
    }

    #[cfg(test)]
    pub fn by_id(&self, id: i32) -> Option<&Arc<PresetEntry>> {
        self.0.values().find(|entry| entry.id == id)
    }

    /// The entry of a preset, which has to be the registered one itself
    pub fn require(&self, preset: &CameraPreset) -> Result<Arc<PresetEntry>, CameraError> {
        let identifier = preset.identifier();
        match self.get(identifier) {
            None => Err(CameraError::UnknownPreset(identifier.clone())),
            Some(entry) if entry.preset != *preset => Err(CameraError::DifferentPreset(identifier.clone())),
            Some(entry) => Ok(entry.clone()),
        }
    }
}

/// Fills in the values of the parent, as the client only looks at the built-in root (1.26.70).
/// The starting rotation stays out, so that a preset only turns the player if it asks to.
fn inherit(data: &CameraPresetData, parent: &CameraPresetData) -> CameraPresetData {
    let mut data = data.clone();
    data.audio_listener = data.audio_listener.or(parent.audio_listener);
    data.player_effects = data.player_effects.or(parent.player_effects);
    data.control_scheme = data.control_scheme.or(parent.control_scheme);
    data.position = data.position.or(parent.position);
    data.rotation = data.rotation.or(parent.rotation);
    data.look_at_rotation_speed = data.look_at_rotation_speed.or(parent.look_at_rotation_speed);
    data.snap_to_look_at_target = data.snap_to_look_at_target.or(parent.snap_to_look_at_target);
    data.horizontal_look_at_limit = data.horizontal_look_at_limit.or(parent.horizontal_look_at_limit);
    data.vertical_look_at_limit = data.vertical_look_at_limit.or(parent.vertical_look_at_limit);
    data.continue_looking_at = data.continue_looking_at.or(parent.continue_looking_at);
    data.view_offset = data.view_offset.or(parent.view_offset);
    data.entity_offset = data.entity_offset.or(parent.entity_offset);
    data.radius = data.radius.or(parent.radius);
    data
}

fn to_bedrock(entry: &PresetEntry) -> packet::CameraPreset {
    let data = &entry.data;
    packet::CameraPreset {
        identifier: data.identifier.to_string(),
        parent_preset: entry.root.to_string(),
        pos: data.position.map(to_vector),
        pitch: data.rotation.map(|rotation| rotation.x),
        yaw: data.rotation.map(|rotation| rotation.y),
        rotation_speed: data.look_at_rotation_speed,
        snap_to_target: data.snap_to_look_at_target,
        horizontal_rotation_limit: data.horizontal_look_at_limit.map(to_vector2),
        vertical_rotation_limit: data.vertical_look_at_limit.map(to_vector2),
        continue_targeting: data.continue_looking_at,
        view_offset: data.view_offset.map(to_vector2),
        // The client reads x the other way round here than in a set (1.26.70)
        entity_offset: data.entity_offset.map(|offset| Vector3f::new(-offset.x, offset.y, offset.z)),
        radius: data.radius,
        listener: data.audio_listener.map(|listener| match listener {
            geyserite_api::CameraAudioListener::Camera => CameraAudioListener::Camera,
            geyserite_api::CameraAudioListener::Player => CameraAudioListener::Player,
        }),
        play_effect: data.player_effects,
        control_scheme: data.control_scheme.map(to_scheme),
        // The client only turns the player if the preset itself asks to
        apply_inherited_starting_rotation: false,
        // A yaw of 0 turns the player to a yaw of 90 on Java (1.26.70)
        starting_rotation: data
            .starting_rotation
            .map(|rotation| to_vector2(geyserite_api::Vector2f::new(rotation.x, rotation.y - 90.0))),
        ..Default::default()
    }
}

pub(super) fn to_scheme(scheme: CameraControlScheme) -> ControlScheme {
    match scheme {
        CameraControlScheme::CameraRelative => ControlScheme::CameraRelative,
        CameraControlScheme::CameraRelativeStrafe => ControlScheme::CameraRelativeStrafe,
        CameraControlScheme::PlayerRelative => ControlScheme::PlayerRelative,
        CameraControlScheme::PlayerRelativeStrafe => ControlScheme::PlayerRelativeStrafe,
        CameraControlScheme::LockedPlayerRelativeStrafe => ControlScheme::LockedPlayerRelativeStrafe,
        // Extensions can't make other ones, and a new one here has to be added above
        scheme => unreachable!("{scheme:?} has no Bedrock scheme"),
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::types::Vector2f;
    use geyserite_api::{
        CameraAnimation, CameraAnimationRegisterError, CameraPresetRegisterError, CameraRotationKeyFrame,
        CameraSplineType, SessionDefineCameraPresetsEvent,
    };

    use super::*;
    use crate::session::lifecycle::SessionConnection;
    use crate::session::GeyserSession;

    fn id(path: &str) -> Identifier {
        Identifier::new("test", path).unwrap()
    }

    fn orbit(path: &str) -> OrbitPreset {
        OrbitPreset::new(id(path)).unwrap()
    }

    fn free(path: &str) -> FreePreset {
        FreePreset::new(id(path)).unwrap()
    }

    async fn event() -> SessionDefineCameraPresetsEvent {
        let session = GeyserSession::shared_for_test().await;
        SessionDefineCameraPresetsEvent::new(Box::new(SessionConnection::new(session)))
    }

    #[test]
    fn the_client_knows_geysers_presets_in_a_fixed_order() {
        let (registry, sent) = PresetRegistry::new([]);
        assert_eq!(sent.len(), 10);
        for (index, preset) in sent.iter().enumerate() {
            let entry = registry.get(&identifier(&preset.identifier)).unwrap();
            assert_eq!(entry.id, index as i32);
        }
        assert_eq!(sent[FIRST_PERSON as usize].identifier, "minecraft:first_person");
        let spectator = &sent[SPECTATOR as usize];
        assert_eq!(
            (spectator.identifier.as_str(), spectator.parent_preset.as_str()),
            ("geysermc:spectator", "minecraft:free")
        );
        assert_eq!((sent[4].listener, sent[4].play_effect), (Some(CameraAudioListener::Player), Some(false)));
        assert_eq!((sent[5].listener, sent[5].play_effect), (Some(CameraAudioListener::Camera), Some(true)));
    }

    #[test]
    fn everybody_has_the_same_built_in_presets() {
        let (one, other) = (PresetRegistry::default(), PresetRegistry::new([]).0);
        assert!(Arc::ptr_eq(&one.0, &other.0));
        let (custom, _) = PresetRegistry::new([orbit("orbit").into()]);
        assert_eq!((one.0.len(), custom.0.len()), (10, 11));
        let first_person = identifier("minecraft:first_person");
        assert!(Arc::ptr_eq(one.get(&first_person).unwrap(), custom.get(&first_person).unwrap()));
    }

    #[tokio::test]
    async fn the_event_rejects_duplicates_and_unknown_parents() {
        let mut event = event().await;
        event.register(orbit("orbit")).unwrap();
        event.register(orbit("closer_orbit").with_parent(orbit("orbit"))).unwrap();

        let taken = |identifier| Err(CameraPresetRegisterError::AlreadyRegistered(identifier));
        assert_eq!(event.register(orbit("orbit")), taken(id("orbit")));
        assert_eq!(event.register(free("orbit")), taken(id("orbit")));
        let own = identifier("geyser:free_audio");
        assert_eq!(event.register(FreePreset::new(own.clone()).unwrap()), taken(own.clone()));
        let built_in = FreePreset::free();
        assert_eq!(event.register(built_in.clone()), taken(built_in.identifier().clone()));

        let orphan = |preset, parent| Err(CameraPresetRegisterError::UnknownParent { preset: id(preset), parent });
        assert_eq!(event.register(orbit("orphan").with_parent(orbit("missing"))), orphan("orphan", id("missing")));
        // Geyser's own presets are not for extensions
        let audio = free("audio").with_parent(FreePreset::geyser_free(own.clone()));
        assert_eq!(event.register(audio), orphan("audio", own));
        assert_eq!(event.presets().len(), 2);
    }

    #[tokio::test]
    async fn the_parent_has_to_be_the_registered_preset_itself() {
        let mut event = event().await;
        let parent = |radius| orbit("parent").with_radius(radius).unwrap();
        event.register(parent(4.0)).unwrap();
        assert!(event.register(orbit("child").with_parent(parent(5.0))).is_err());
        // An equal preset that was made again is the same preset
        let twin = orbit("twin").with_parent(parent(4.0));
        event.register(twin.clone()).unwrap();
        // The same values under another parent are another preset
        assert_ne!(twin, orbit("twin").with_parent(parent(5.0)));
    }

    #[tokio::test]
    async fn the_event_only_takes_animations_on_a_registered_preset() {
        fn animation(preset: FreePreset) -> CameraAnimation {
            let builder = CameraAnimation::builder(preset, CameraSplineType::Linear, 2.0).unwrap();
            let point = |x| geyserite_api::Vector3f::new(x, 64.0, 0.0);
            [0.0, 1.0, 2.0]
                .into_iter()
                .try_fold(builder, |builder, x| builder.point(point(x)))
                .and_then(|builder| builder.rotation(CameraRotationKeyFrame::default()))
                .and_then(geyserite_api::CameraAnimationBuilder::build)
                .unwrap()
        }
        let mut event = event().await;
        let still_free = free("still_free").with_parent(free("free"));
        event.register(free("free")).unwrap();
        event.register(still_free.clone()).unwrap();

        event.register_animation(id("flight"), animation(FreePreset::free())).unwrap();
        event.register_animation(id("custom_flight"), animation(still_free)).unwrap();
        assert_eq!(
            event.register_animation(id("flight"), animation(FreePreset::free())),
            Err(CameraAnimationRegisterError::AlreadyRegistered(id("flight")))
        );
        for preset in [free("missing"), free("free").with_rotation(10.0, 0.0).unwrap()] {
            let unknown = CameraAnimationRegisterError::UnknownPreset {
                animation: id("lost"),
                preset: preset.identifier().clone(),
            };
            assert_eq!(event.register_animation(id("lost"), animation(preset)), Err(unknown));
        }
        assert_eq!(event.animations().len(), 2);
    }

    #[test]
    fn a_child_takes_the_values_of_its_parents_but_not_the_starting_rotation() {
        let parent = orbit("parent").with_radius(4.0).unwrap().with_starting_rotation(10.0, 20.0).unwrap();
        let child = orbit("child").with_parent(parent.clone());
        let grandchild = orbit("grandchild").with_parent(child.clone());
        let (registry, sent) = PresetRegistry::new([parent.into(), child.into(), grandchild.into()]);
        assert_eq!(registry.get(&id("grandchild")).unwrap().id, 12);
        assert_eq!(sent[10].starting_rotation, Some(Vector2f::new(10.0, -70.0)));
        for child in &sent[11..] {
            // The client ignores the values of a custom parent (1.26.70)
            assert_eq!(child.parent_preset, "minecraft:follow_orbit");
            assert_eq!((child.radius, child.starting_rotation), (Some(4.0), None));
        }
    }

    #[test]
    fn a_preset_is_sent_with_all_its_values() {
        let vector = geyserite_api::Vector3f::new(2.0, 1.0, 3.0);
        let orbit = orbit("orbit")
            .with_entity_offset(vector)
            .unwrap()
            .with_audio_listener(geyserite_api::CameraAudioListener::Player)
            .with_control_scheme(CameraControlScheme::CameraRelative);
        let free = free("free")
            .with_position(vector)
            .and_then(|preset| preset.with_rotation(10.0, 20.0))
            .and_then(|preset| preset.with_look_at_rotation_speed(5.0))
            .and_then(|preset| preset.with_horizontal_look_at_limit(geyserite_api::Vector2f::new(30.0, 40.0)))
            .and_then(|preset| preset.with_vertical_look_at_limit(geyserite_api::Vector2f::new(50.0, 60.0)))
            .unwrap()
            .with_snap_to_look_at_target(true)
            .with_continue_looking_at(false)
            .with_player_effects(true);
        let (_, sent) = PresetRegistry::new([orbit.into(), free.into()]);
        // The offset goes the way a set means it
        assert_eq!(sent[10].entity_offset, Some(Vector3f::new(-2.0, 1.0, 3.0)));
        assert_eq!(sent[10].listener, Some(CameraAudioListener::Player));
        assert_eq!(sent[10].control_scheme, Some(ControlScheme::CameraRelative));
        let expected = packet::CameraPreset {
            identifier: "test:free".to_owned(),
            parent_preset: "minecraft:free".to_owned(),
            pos: Some(Vector3f::new(2.0, 1.0, 3.0)),
            pitch: Some(10.0),
            yaw: Some(20.0),
            rotation_speed: Some(5.0),
            snap_to_target: Some(true),
            horizontal_rotation_limit: Some(Vector2f::new(30.0, 40.0)),
            vertical_rotation_limit: Some(Vector2f::new(50.0, 60.0)),
            continue_targeting: Some(false),
            play_effect: Some(true),
            ..Default::default()
        };
        assert_eq!(sent[11], expected);
    }
}
