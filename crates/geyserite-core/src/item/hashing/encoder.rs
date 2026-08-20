//! Structural hash encoder for item data components.
//!
//! Ported from: org/geysermc/geyser/item/hashing/MinecraftHashEncoder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/MinecraftHashEncoder.java
//!
//! Java's javadoc on this class: "Based off the `HashOps` class in vanilla Java 1.21.5".
//! This encodes primitive values, lists and maps into a `crc32c` hash, exactly mirroring
//! Guava's `Hashing.crc32c()` byte-composition rules (see `crc32c` below) so item hashes
//! Geyserite sends to the Java server match what vanilla/Java Geyser would compute for the
//! same value, letting the server validate Geyserite's predicted item stacks.
//!
//! Only the subset of tag kinds actually exercised by the components currently modeled in
//! `crate::inventory::item_stack::ItemComponents` is wired up in `data_component_hashers.rs`;
//! this module itself is a complete, general-purpose port of the Java encoder (numbers,
//! strings, bools, maps, lists, empty/unit) so it does not need any further changes as more
//! components get typed representations.

// Tag bytes - must match MinecraftHashEncoder.java exactly (see TAG_* constants there).
const TAG_EMPTY: u8 = 1;
const TAG_MAP_START: u8 = 2;
const TAG_MAP_END: u8 = 3;
const TAG_LIST_START: u8 = 4;
const TAG_LIST_END: u8 = 5;
const TAG_BYTE: u8 = 6;
const TAG_SHORT: u8 = 7;
const TAG_INT: u8 = 8;
const TAG_LONG: u8 = 9;
const TAG_FLOAT: u8 = 10;
const TAG_DOUBLE: u8 = 11;
const TAG_STRING: u8 = 12;
const TAG_BOOLEAN: u8 = 13;

/// CRC-32C (Castagnoli), reflected, init/xorout 0xFFFFFFFF - matches Guava's
/// `Hashing.crc32c()`, which `MinecraftHashEncoder` uses as its `HashFunction`.
///
/// Verified against real Java-generated hashes from `DataComponentHashers.testHashing()`
/// (see the unit tests in this module and in `data_component_hashers.rs`) rather than
/// against a written spec, per this project's "never implement from web specs" rule.
fn crc32c(data: &[u8]) -> i32 {
    const POLY: u32 = 0x82F6_3B78; // reversed (LSB-first) CRC-32C polynomial
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (POLY & mask);
        }
    }
    (crc ^ 0xFFFF_FFFF) as i32
}

/// `HashCode.asBytes()` for a 4-byte (crc32c) `HashCode`: `HashCode.fromInt` stores bytes
/// little-endian, so embedding a nested hash into a parent buffer is just its LE bytes.
fn hash_bytes(hash: i32) -> [u8; 4] {
    hash.to_le_bytes()
}

/// `MinecraftHashEncoder#empty()`
pub fn hash_empty() -> i32 {
    crc32c(&[TAG_EMPTY])
}

/// `MinecraftHashEncoder#emptyMap()` - also what `MinecraftHasher.unit()` hashes to,
/// i.e. what "Unit" (marker/no-data) components like `UNBREAKABLE` hash to.
pub fn hash_empty_map() -> i32 {
    crc32c(&[TAG_MAP_START, TAG_MAP_END])
}

/// `MinecraftHashEncoder#bool(boolean)`
pub fn hash_bool(value: bool) -> i32 {
    crc32c(&[TAG_BOOLEAN, value as u8])
}

/// `MinecraftHashEncoder#number(Number)` for a Java `int` (`MinecraftHasher.INT`).
pub fn hash_i32(value: i32) -> i32 {
    let mut buf = Vec::with_capacity(5);
    buf.push(TAG_INT);
    buf.extend_from_slice(&value.to_le_bytes());
    crc32c(&buf)
}

/// `MinecraftHashEncoder#number(Number)` for a Java `byte`.
pub fn hash_i8(value: i8) -> i32 {
    crc32c(&[TAG_BYTE, value as u8])
}

/// `MinecraftHashEncoder#number(Number)` for a Java `short`.
pub fn hash_i16(value: i16) -> i32 {
    let mut buf = Vec::with_capacity(3);
    buf.push(TAG_SHORT);
    buf.extend_from_slice(&value.to_le_bytes());
    crc32c(&buf)
}

/// `MinecraftHashEncoder#number(Number)` for a Java `long`.
pub fn hash_i64(value: i64) -> i32 {
    let mut buf = Vec::with_capacity(9);
    buf.push(TAG_LONG);
    buf.extend_from_slice(&value.to_le_bytes());
    crc32c(&buf)
}

/// `MinecraftHashEncoder#number(Number)` for a Java `float`.
pub fn hash_f32(value: f32) -> i32 {
    let mut buf = Vec::with_capacity(5);
    buf.push(TAG_FLOAT);
    buf.extend_from_slice(&value.to_bits().to_le_bytes());
    crc32c(&buf)
}

/// `MinecraftHashEncoder#number(Number)` for a Java `double` (also the fallback for any
/// other `Number` subtype, matching the Java method's final `return` branch).
pub fn hash_f64(value: f64) -> i32 {
    let mut buf = Vec::with_capacity(9);
    buf.push(TAG_DOUBLE);
    buf.extend_from_slice(&value.to_bits().to_le_bytes());
    crc32c(&buf)
}

/// `MinecraftHashEncoder#string(String)`.
///
/// Java's `Hasher.putUnencodedChars` writes each UTF-16 code unit as 2 raw
/// little-endian bytes (NOT UTF-8) - `String.length()` (UTF-16 code unit count) is
/// what gets hashed as the length prefix, so we must mirror `encode_utf16()` here,
/// not `.len()`/UTF-8 bytes.
pub fn hash_string(value: &str) -> i32 {
    let units: Vec<u16> = value.encode_utf16().collect();
    let mut buf = Vec::with_capacity(1 + 4 + units.len() * 2);
    buf.push(TAG_STRING);
    buf.extend_from_slice(&(units.len() as i32).to_le_bytes());
    for unit in units {
        buf.extend_from_slice(&unit.to_le_bytes());
    }
    crc32c(&buf)
}

/// `MinecraftHashEncoder#list(List<HashCode>)`.
pub fn hash_list(hashes: &[i32]) -> i32 {
    let mut buf = Vec::with_capacity(2 + hashes.len() * 4);
    buf.push(TAG_LIST_START);
    for hash in hashes {
        buf.extend_from_slice(&hash_bytes(*hash));
    }
    buf.push(TAG_LIST_END);
    crc32c(&buf)
}

/// `MinecraftHashEncoder#map(Map<HashCode, HashCode>)`.
///
/// Entries are sorted by `HASH_COMPARATOR` (`HashCode::padToLong`, i.e. the hash's raw
/// 4 bytes zero-extended to an unsigned 64-bit value - NOT sign-extended), by key then by
/// value, before being concatenated - map hashing must be deterministic regardless of the
/// caller's iteration order, exactly like Java's `HashMap` + `.sorted(MAP_ENTRY_ORDER)`.
pub fn hash_map(entries: &[(i32, i32)]) -> i32 {
    let mut sorted: Vec<(i32, i32)> = entries.to_vec();
    sorted.sort_by_key(|&(k, v)| (k as u32 as u64, v as u32 as u64));

    let mut buf = Vec::with_capacity(2 + sorted.len() * 8);
    buf.push(TAG_MAP_START);
    for (k, v) in sorted {
        buf.extend_from_slice(&hash_bytes(k));
        buf.extend_from_slice(&hash_bytes(v));
    }
    buf.push(TAG_MAP_END);
    crc32c(&buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Ground-truth values captured verbatim from
    // `DataComponentHashers.testHashing()` (upstream Geyser), which the Java source
    // documents as "Hashed values generated by vanilla Java". These are not web-spec
    // values - they are real outputs of the exact algorithm we're porting.

    #[test]
    fn int_matches_java_max_stack_size() {
        // testHash(session, DataComponentTypes.MAX_STACK_SIZE, 64, 733160003);
        assert_eq!(hash_i32(64), 733160003);
    }

    #[test]
    fn int_matches_java_max_damage() {
        // testHash(session, DataComponentTypes.MAX_DAMAGE, 13, -801733367);
        assert_eq!(hash_i32(13), -801733367);
    }

    #[test]
    fn int_matches_java_damage() {
        // testHash(session, DataComponentTypes.DAMAGE, 459, 1211405277);
        assert_eq!(hash_i32(459), 1211405277);
    }

    #[test]
    fn empty_map_matches_java_unbreakable_unit() {
        // testHash(session, DataComponentTypes.UNBREAKABLE, Unit.INSTANCE, -982207288);
        assert_eq!(hash_empty_map(), -982207288);
    }

    #[test]
    fn bool_matches_java_enchantment_glint_override() {
        // testHash(session, DataComponentTypes.ENCHANTMENT_GLINT_OVERRIDE, true, -1019818302);
        // testHash(session, DataComponentTypes.ENCHANTMENT_GLINT_OVERRIDE, false, 828198337);
        assert_eq!(hash_bool(true), -1019818302);
        assert_eq!(hash_bool(false), 828198337);
    }

    #[test]
    fn string_matches_java_item_model_key() {
        // testHash(session, DataComponentTypes.ITEM_MODEL, MinecraftKey.key("testing"), -689946239);
        // ITEM_MODEL uses MinecraftHasher.KEY = STRING.cast(Key::asString); MinecraftKey.key("testing")
        // resolves to the namespaced key "minecraft:testing".
        assert_eq!(hash_string("minecraft:testing"), -689946239);
    }

    #[test]
    fn int_enum_matches_java_rarity() {
        // testHash(session, DataComponentTypes.RARITY, Rarity.COMMON.ordinal(), 75150990);
        // testHash(session, DataComponentTypes.RARITY, Rarity.RARE.ordinal(), -1420566726);
        // testHash(session, DataComponentTypes.RARITY, Rarity.EPIC.ordinal(), -292715907);
        // RARITY = fromIdEnum(...) = STRING.cast(name) - hashes the lowercase enum name.
        assert_eq!(hash_string("common"), 75150990);
        assert_eq!(hash_string("rare"), -1420566726);
        assert_eq!(hash_string("epic"), -292715907);
    }

    #[test]
    fn tooltip_display_default_equals_empty_map() {
        // testHash(session, DataComponentTypes.TOOLTIP_DISPLAY, new TooltipDisplay(false, List.of()), -982207288);
        // TOOLTIP_DISPLAY is a mapBuilder where every field is at its default (hide_tooltip=false,
        // hidden_components=[]), so `optional`/`optionalList` omit both keys and it degenerates to
        // an empty map - same hash as UNBREAKABLE's Unit. This is a real cross-check on hash_map's
        // sorted, empty-input behavior, since MapHasher.build() with zero accepted entries just
        // calls encoder.map(Map.of()) which is byte-identical to encoder.emptyMap().
        assert_eq!(hash_map(&[]), -982207288);
        assert_eq!(hash_map(&[]), hash_empty_map());
    }
}
