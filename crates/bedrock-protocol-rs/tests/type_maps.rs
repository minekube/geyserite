//! Compares our ids with the `TypeMap`s of Cloudburst, entry by entry
//!
//! `fixtures/type_maps.tsv` has the entries that a group of versions shares on each line: the
//! map, the versions and `NAME=id`. Entity data also has its format: `NAME:FORMAT=id`, and packets
//! who receives them. `tools/java-wire-vectors/TypeMaps.java` writes it, and `CLOUDBURST_TYPE_MAPS`
//! names another file to check instead.

#![expect(clippy::unwrap_used, reason = "it is a test")]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use bedrock_protocol_rs::codec::{codec, codecs};
use bedrock_protocol_rs::packet::{
    sound_events, Ability, ContainerRegistryCleanupPacket, EntityEventType, LevelSoundEventPacket, VersionedPacket,
};
use bedrock_protocol_rs::types::{entity_data_id, EntityFlag, LevelEvent, ParticleType, VarIntRead, Vector3f};
use bytes::{Bytes, BytesMut};

fn file() -> &'static str {
    static FILE: LazyLock<String> = LazyLock::new(|| {
        let path = std::env::var("CLOUDBURST_TYPE_MAPS")
            .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/type_maps.tsv").into());
        std::fs::read_to_string(path).unwrap()
    });
    &FILE
}

/// The entries of a map in every version
fn type_map(map: &str) -> BTreeMap<i32, Vec<(&'static str, i32)>> {
    let mut versions = BTreeMap::<i32, Vec<_>>::new();
    for line in file().lines() {
        let [name, of, entries] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("{line}") };
        if name != map {
            continue;
        }
        for version in of.split(',') {
            versions.entry(version.parse().unwrap()).or_default().extend(entries.split(' ').map(|entry| {
                let (name, id) = entry.rsplit_once('=').unwrap();
                (name, id.parse::<i32>().unwrap())
            }));
        }
    }
    assert!(versions.keys().copied().eq(codecs().map(|it| it.protocol_version)), "{map} has {:?}", versions.keys());
    versions
}

/// `InLove` and `IN_LOVE` are the same name
fn plain(name: impl std::fmt::Debug) -> String {
    format!("{name:?}").replace(['_', '"'], "").to_uppercase()
}

#[test]
fn packets() {
    for (version, entries) in type_map("PACKETS") {
        let codec = codec(version).unwrap();
        let mut ours: Vec<_> = (0..1024)
            .filter_map(|id| codec.definition(id))
            .map(|it| (format!("{}Packet:{}", it.name, plain(it.recipient)), it.id as i32))
            .collect();
        let mut theirs: Vec<_> = entries.iter().map(|&(name, id)| (name.to_owned(), id)).collect();
        ours.sort_unstable();
        theirs.sort_unstable();
        assert_eq!(ours, theirs, "{version}");
    }
}

#[test]
fn container_slots() {
    for (version, entries) in type_map("CONTAINER_SLOT_TYPES") {
        // A list with one container that has no number
        let bytes_of = |id| [1, id as u8, 0];
        let read =
            |id| ContainerRegistryCleanupPacket::deserialize(&mut Bytes::copy_from_slice(&bytes_of(id)), version);
        for &(name, id) in &entries {
            let packet = read(id).unwrap();
            // Some of the names in Java end with what they are
            let slot = plain(packet.containers[0].container);
            assert!(plain(name).starts_with(slot.trim_end_matches("CONTAINER")), "{slot} is {name} in {version}");
            let mut bytes = BytesMut::new();
            packet.serialize(&mut bytes, version).unwrap();
            assert_eq!(bytes[..], bytes_of(id), "{name} in {version}");
        }
        assert!(read(entries.len() as i32).is_err(), "{version}");
    }
}

#[test]
fn particles() {
    for (version, entries) in type_map("PARTICLE_TYPES") {
        for &(name, id) in &entries {
            assert_eq!(ParticleType::value_of(name).unwrap().id(version), Some(id), "{name} in {version}");
        }
        assert_eq!(ParticleType::from_id(version, entries.len() as i32), None, "{version}");
    }
}

#[test]
fn level_events() {
    for (version, entries) in type_map("LEVEL_EVENTS") {
        for (name, id) in entries {
            let event = LevelEvent::value_of(name).unwrap_or_else(|| panic!("{name} is missing"));
            assert_eq!((event.id(), LevelEvent::from_id(id)), (id, Some(event)), "{name} in {version}");
        }
    }
}

/// Only the versions before 1001 send ids
#[test]
fn sounds() {
    for (version, entries) in type_map("SOUND_EVENTS").range(..1001) {
        let known: BTreeSet<_> = entries.iter().map(|entry| entry.0).collect();
        for &(name, id) in entries {
            let packet = LevelSoundEventPacket::new(sound_events::value_of(name).unwrap(), Vector3f::default());
            let mut bytes = BytesMut::new();
            packet.serialize(&mut bytes, *version).unwrap();
            let mut bytes = bytes.freeze();
            assert_eq!(bytes.clone().read_unsigned_var_int().unwrap(), id as u32, "{name} in {version}");
            assert_eq!(LevelSoundEventPacket::deserialize(&mut bytes, *version).unwrap().sound, packet.sound);
        }
        for newer in ["ABSORB_BLOCK", "MOUNT"] {
            assert!(!known.contains(newer));
            let packet = LevelSoundEventPacket::new(sound_events::value_of(newer).unwrap(), Vector3f::default());
            assert!(packet.serialize(&mut BytesMut::new(), *version).is_err(), "{newer} in {version}");
        }
    }
}

#[test]
fn abilities() {
    for (version, entries) in type_map("PLAYER_ABILITIES") {
        for (name, id) in entries {
            assert_eq!(plain(Ability::from_id(id.into()).unwrap()), plain(name), "{version}");
        }
    }
}

#[test]
fn entity_events() {
    for (version, entries) in type_map("ENTITY_EVENTS") {
        for (name, id) in entries {
            let event = EntityEventType::from_u8(id as u8);
            assert_eq!((plain(event), event as i32), (plain(name), id), "{version}");
        }
    }
}

#[test]
fn entity_flags() {
    for (version, entries) in type_map("ENTITY_FLAGS") {
        for (name, id) in entries {
            let name = name.trim_start_matches("TODO_NAME_");
            assert_eq!(plain(EntityFlag::from_bit_index(id as u32).unwrap()), plain(name), "{version}");
        }
    }
}

#[test]
fn entity_data() {
    macro_rules! ids {
        ($($name:ident),*) => { [$((stringify!($name), entity_data_id::$name)),*] };
    }
    let ours = ids![
        FLAGS,
        FLAGS_2,
        STRUCTURAL_INTEGRITY,
        HURT_DIRECTION,
        ROW_TIME_LEFT,
        ROW_TIME_RIGHT,
        PLAYER_FLAGS,
        BED_POSITION,
        SEAT_HAS_ROTATION,
        SEAT_ROTATION_OFFSET_DEGREES,
        BOAT_BUBBLE_TIME,
        IS_BUOYANT,
        BUOYANCY_DATA,
        VARIANT,
        COLOR,
        NAME,
        OWNER_EID,
        TARGET_EID,
        AIR_SUPPLY,
        EFFECT_COLOR,
        EFFECT_AMBIENCE,
        DISPLAY_FIREWORK,
        DISPLAY_BLOCK_STATE,
        HORSE_FLAGS,
        WITHER_SKULL_DANGEROUS,
        CUSTOM_DISPLAY,
        AUX_VALUE_DATA,
        UNKNOWN_HORSE_INT_25,
        VISIBLE_MOB_EFFECTS,
        HURT_TICKS,
        CARRY_BLOCK_STATE,
        SCALE,
        LEASH_HOLDER,
        AIR_SUPPLY_MAX,
        MARK_VARIANT,
        WIDTH,
        HEIGHT,
        WITHER_INVULNERABLE_TICKS,
        WITHER_TARGET_A,
        WITHER_TARGET_B,
        WITHER_TARGET_C,
        WITHER_AERIAL_ATTACK,
        SEAT_OFFSET,
        SEAT_LOCK_RIDER_ROTATION,
        SEAT_LOCK_RIDER_ROTATION_DEGREES,
        FUSE_TIME,
        STRENGTH_MAX,
        STRENGTH,
        TRADE_TIER,
        MAX_TRADE_TIER,
        CONTROLLING_RIDER_SEAT_INDEX,
        EVOKER_SPELL_CASTING_COLOR,
        NAMETAG_ALWAYS_SHOW,
        COLOR_2,
        SCORE,
        SITTING_AMOUNT,
        SITTING_AMOUNT_PREVIOUS,
        EATING_COUNTER,
        TRADE_EXPERIENCE,
        INTERACT_TEXT,
        SKIN_ID,
        LOW_TIER_CURED_TRADE_DISCOUNT,
        HIGH_TIER_CURED_TRADE_DISCOUNT,
        NEARBY_CURED_TRADE_DISCOUNT,
        NEARBY_CURED_DISCOUNT_TIME_STAMP,
        HITBOX,
        FREEZING_EFFECT_STRENGTH,
        PLAYER_LAST_DEATH_POS,
        PLAYER_LAST_DEATH_DIMENSION,
        PLAYER_HAS_DIED,
        SEAT_THIRD_PERSON_CAMERA_RADIUS,
        SEAT_CAMERA_RELAX_DISTANCE_SMOOTHING
    ];
    for (version, entries) in type_map("ENTITY_DATA") {
        let theirs: BTreeMap<_, _> =
            entries.iter().map(|(name, id)| (name.split(':').next().unwrap(), *id as u32)).collect();
        for (name, id) in ours {
            // The newest version has all of them, an older one may lack some
            let known = theirs.get(name).or((version < 2259).then_some(&id));
            assert_eq!(known, Some(&id), "{name} in {version}");
        }
    }
}
