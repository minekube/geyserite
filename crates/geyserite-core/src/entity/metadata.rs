//! The types of metadata that Java sends for its entities
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/metadata/MetadataTypes.java
//! Ported from: org/geysermc/geyser/translator/entity/EntityMetadataTranslator.java

use geyserite_protocol_java::data::{Particle, ResolvableProfile};
use geyserite_protocol_java::packets::clientbound::{Direction, EntityMetadataValue, PaintingVariantHolder};
use geyserite_protocol_java::packets::ItemStackJava;

use super::{Pose, Vec3f};

/// Reads the value of one type, or returns `None` if it has another one.
pub struct MetadataType<V> {
    pub name: &'static str,
    pub read: fn(&EntityMetadataValue) -> Option<V>,
}

/// Which villager it is, in the ids of Java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VillagerData {
    pub region: i32,
    pub profession: i32,
    pub level: i32,
}

/// The type of a constant is known by its value, so it only names the variant and how to read it.
macro_rules! metadata_types {
    ($($(#[$meta:meta])* $name:ident: $value:ty = $pattern:pat => $read:expr;)*) => {
        $(
            $(#[$meta])*
            pub const $name: MetadataType<$value> = MetadataType {
                name: stringify!($name),
                read: |value| match value {
                    $pattern => $read,
                    _ => None,
                },
            };
        )*
    };
}

use EntityMetadataValue as Value;

metadata_types! {
    BYTE: i8 = Value::Byte(value) => Some(*value);
    INT: i32 = Value::Int(value) => Some(*value);
    LONG: i64 = Value::Long(value) => Some(*value);
    FLOAT: f32 = Value::Float(value) => Some(*value);
    STRING: String = Value::String(value) => Some(value.clone());
    BOOLEAN: bool = Value::Boolean(value) => Some(*value);
    /// The JSON of the component
    COMPONENT: String = Value::Component(value) => Some(value.clone());
    OPTIONAL_COMPONENT: Option<String> = Value::OptionalComponent(value) => Some(value.clone());
    ITEM_STACK: ItemStackJava = Value::ItemStack(value) => Some(value.clone());
    ROTATIONS: Vec3f = Value::Rotations { x, y, z } => Some(Vec3f::new(*x, *y, *z));
    OPTIONAL_BLOCK_POS: Option<(i32, i32, i32)> = Value::OptionalBlockPos(value) => Some(value.map(|position| (position.x, position.y, position.z)));
    DIRECTION: Direction = Value::Direction(value) => Some(*value);
    OPTIONAL_LIVING_ENTITY_REFERENCE: Option<uuid::Uuid> = Value::OptionalUuid(value) => Some(*value);
    /// 0 is no block
    OPTIONAL_BLOCK_STATE: i32 = Value::OptionalBlockState(value) => Some(value.unwrap_or(0));
    OPTIONAL_UNSIGNED_INT: Option<i32> = Value::OptionalUnsignedInt(value) => Some(*value);
    POSE: Pose = Value::Pose(value) => Pose::from_id(*value);
    VILLAGER_DATA: VillagerData = Value::VillagerData { villager_type, profession, level } => Some(VillagerData {
        region: *villager_type,
        profession: *profession,
        level: *level,
    });
    /// The id of a variant in the registry that the server sent for it
    VARIANT: i32 = Value::Variant { variant, .. } => Some(*variant);
    SNIFFER_STATE: i32 = Value::SnifferState(value) => Some(*value);
    ARMADILLO_STATE: i32 = Value::ArmadilloState(value) => Some(*value);
    /// The number of the color on Java
    DYE_COLOR: i32 = Value::DyeColor(value) => Some(*value);
    COPPER_GOLEM_STATE: i32 = Value::CopperGolemState(value) => Some(*value);
    WEATHERING_COPPER_STATE: i32 = Value::WeatheringCopperState(value) => Some(*value);
    PARTICLE: Particle = Value::Particle(value) => Some(value.as_ref().clone());
    PARTICLES: Vec<Particle> = Value::Particles(value) => Some(value.clone());
    PAINTING_VARIANT: PaintingVariantHolder = Value::PaintingVariant(value) => Some(value.as_ref().clone());
    RESOLVABLE_PROFILE: ResolvableProfile = Value::ResolvableProfile(value) => Some(value.as_ref().clone());
    VECTOR3: Vec3f = Value::Vector3 { x, y, z } => Some(Vec3f::new(*x, *y, *z));
    QUATERNION: vek::Quaternion<f32> = Value::Quaternion { x, y, z, w } => Some(vek::Quaternion::from_xyzw(*x, *y, *z, *w));
}
